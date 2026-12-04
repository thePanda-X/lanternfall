//! Compiles and checks player code using the real `rustc`.
//!
//! Each run happens on a background thread so the game keeps rendering. Results come
//! back over a channel. Programs are killed after a timeout so an accidental infinite
//! loop can't hang the game.

use crate::i18n::{n_, tr, trf};
use crate::content::{ChallengeDef, CheckMode};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

/// How long a program may run. Checks get longer: the networking ones wait on sockets
/// with their own timeouts, and a slow-but-correct run shouldn't be cut off.
pub fn run_timeout(mode: CheckMode) -> Duration {
    Duration::from_secs(if mode == CheckMode::Test { 15 } else { 5 })
}
const COMPILE_TIMEOUT: Duration = Duration::from_secs(90);
const OUTPUT_CAP: usize = 64 * 1024;

#[derive(Clone, Debug)]
pub struct Diagnostic {
    pub error: bool,
    pub code: Option<String>,
    pub message: String,
    /// 1-based line in the player's code, if the primary span is there.
    pub line: Option<usize>,
    pub col_start: usize,
    pub col_end: usize,
    /// The error points into the hidden test code rather than the player's code.
    pub in_hidden_tests: bool,
    pub rendered: String,
    /// Machine-applicable suggestions from the compiler ("help: consider borrowing here").
    pub fixes: Vec<Fix>,
}

/// One compiler suggestion: a set of text replacements in the player's code.
#[derive(Clone, Debug, PartialEq)]
pub struct Fix {
    pub label: String,
    pub edits: Vec<FixEdit>,
}

/// Replace the text between two positions (1-based lines, 0-based char columns).
#[derive(Clone, Debug, PartialEq)]
pub struct FixEdit {
    pub line_start: usize,
    pub col_start: usize,
    pub line_end: usize,
    pub col_end: usize,
    pub text: String,
}

#[derive(Clone, Debug)]
pub struct TestResult {
    pub name: String,
    pub passed: bool,
    pub message: String,
}

#[derive(Clone, Debug)]
pub enum Outcome {
    ToolchainMissing(String),
    Rejected(String),
    CompileFailed { diags: Vec<Diagnostic> },
    Ran {
        warnings: Vec<Diagnostic>,
        passed: bool,
        timed_out: bool,
        stdout: String,
        stderr: String,
        exit_ok: bool,
        tests: Vec<TestResult>,
        expected: String,
    },
}

#[derive(Clone)]
pub struct Job {
    pub code: String,
    pub mode: CheckMode,
    pub tests: String,
    pub expected_stdout: String,
    /// (pattern, why, code_only)
    pub forbid: Vec<(String, String, bool)>,
    pub build_dir: PathBuf,
}

impl Job {
    pub fn new(def: &ChallengeDef, code: String, build_root: &Path) -> Job {
        Job {
            code,
            mode: def.mode,
            tests: def.tests.clone(),
            expected_stdout: def.expected_stdout.clone(),
            forbid: def.forbid.iter().map(|f| (f.pattern.clone(), f.why.clone(), f.code_only)).collect(),
            build_dir: build_root.join(&def.id),
        }
    }
}

/// Start a job on a background thread.
pub fn spawn(job: Job) -> Receiver<Outcome> {
    let (tx, rx) = channel();
    thread::spawn(move || {
        let _ = tx.send(run(&job));
    });
    rx
}

/// Oldest rustc that compiles the challenges (they use edition 2024).
pub const MIN_RUST: (u32, u32) = (1, 85);

/// What we found when checking the player's Rust install.
#[derive(Clone, Debug)]
pub enum Toolchain {
    /// rustc works and can link programs. `rustfmt` is false if the formatter is missing.
    Ready { version: String, rustfmt: bool },
    /// rustc isn't installed (or isn't on PATH / in ~/.cargo/bin).
    Missing,
    /// rustc is older than MIN_RUST.
    TooOld { version: String },
    /// rustc runs but can't link a program (no C linker / build tools).
    NoLinker { version: String, detail: String },
}

static TOOLS: std::sync::Mutex<Vec<(&'static str, PathBuf)>> = std::sync::Mutex::new(Vec::new());

/// The command for a Rust tool: found on PATH, or in the cargo bin folder (rustup puts it there,
/// and a freshly installed rustup isn't on this process's PATH until the game restarts).
pub fn tool(name: &'static str) -> PathBuf {
    if let Some((_, p)) = TOOLS.lock().unwrap_or_else(|e| e.into_inner()).iter().find(|(n, _)| *n == name) {
        return p.clone();
    }
    let p = find_tool(name).unwrap_or_else(|| PathBuf::from(name));
    TOOLS.lock().unwrap_or_else(|e| e.into_inner()).push((name, p.clone()));
    p
}

fn find_tool(name: &str) -> Option<PathBuf> {
    let works = |p: &Path| Command::new(p).arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success());
    let mut candidates = vec![PathBuf::from(name)];
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if let Some(home) = std::env::var_os("CARGO_HOME") {
        candidates.push(PathBuf::from(home).join("bin").join(&exe));
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if let Some(home) = home {
        candidates.push(PathBuf::from(home).join(".cargo").join("bin").join(&exe));
    }
    candidates.into_iter().find(|c| works(c))
}

fn parse_version(v: &str) -> Option<(u32, u32)> {
    let num = v.split_whitespace().nth(1)?;
    let mut parts = num.split('.');
    Some((parts.next()?.parse().ok()?, parts.next()?.parse().ok()?))
}

/// Check the player's Rust install: rustc present, new enough, able to link; rustfmt present.
/// Runs a tiny compile, so call it off the main thread. `recheck` forgets earlier lookups.
pub fn check_toolchain(recheck: bool) -> Toolchain {
    if recheck {
        TOOLS.lock().unwrap_or_else(|e| e.into_inner()).clear();
    }
    let rustc = tool("rustc");
    let version = match Command::new(&rustc).arg("--version").output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        _ => return Toolchain::Missing,
    };
    if parse_version(&version).is_some_and(|v| v < MIN_RUST) {
        return Toolchain::TooOld { version };
    }
    // Compile and link a hello world: catches a missing linker (e.g. no MSVC build tools).
    let dir = std::env::temp_dir().join(format!("lanternfall-check-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("main.rs"), "fn main() { println!(\"ok\"); }
");
    let exe = format!("hello{}", std::env::consts::EXE_SUFFIX);
    let mut cmd = Command::new(&rustc);
    cmd.current_dir(&dir).args(["--edition", "2024", "-C", "debuginfo=0", "-o", &exe, "main.rs"]);
    let linked = run_with_timeout(&mut cmd, COMPILE_TIMEOUT);
    let _ = std::fs::remove_dir_all(&dir);
    match linked {
        Ok(r) if r.success => {}
        Ok(r) => {
            let detail: String = r.stderr.lines().filter(|l| !l.trim().is_empty()).take(6).collect::<Vec<_>>().join("
");
            crate::log::error(&format!("toolchain check: rustc can't build a program:
{}", r.stderr));
            return Toolchain::NoLinker { version, detail };
        }
        Err(e) => {
            crate::log::error(&format!("toolchain check: couldn't run rustc: {e}"));
            return Toolchain::Missing;
        }
    }
    let rustfmt = Command::new(tool("rustfmt")).arg("--version").output().is_ok_and(|o| o.status.success());
    Toolchain::Ready { version, rustfmt }
}

/// Build the full source file: player code, then hidden tests (test mode).
pub fn assemble(code: &str, mode: CheckMode, tests: &str) -> String {
    let mut src = code.replace("\r\n", "\n");
    if !src.ends_with('\n') {
        src.push('\n');
    }
    if mode == CheckMode::Test {
        src.push_str("\n#[cfg(test)]\nmod hidden_tests {\n    #![allow(unused_imports)]\n    use super::*;\n");
        src.push_str(tests);
        src.push_str("\n}\n");
    }
    src
}

pub fn run(job: &Job) -> Outcome {
    // Cheap content checks first (e.g. "don't just print the literal answer").
    for (pattern, why, code_only) in &job.forbid {
        if strip_source(&job.code, *code_only).contains(pattern.as_str()) {
            return Outcome::Rejected(why.clone());
        }
    }

    if let Err(e) = std::fs::create_dir_all(&job.build_dir) {
        return Outcome::Rejected(trf("Couldn't create build folder: {e}", &[("e", &e)]));
    }
    let player_lines = job.code.lines().count().max(1);
    let src = assemble(&job.code, job.mode, &job.tests);
    let src_path = job.build_dir.join("main.rs");
    if let Err(e) = std::fs::write(&src_path, &src) {
        return Outcome::Rejected(trf("Couldn't write source file: {e}", &[("e", &e)]));
    }
    let exe_name = format!("challenge{}", std::env::consts::EXE_SUFFIX);
    let exe_path = job.build_dir.join(&exe_name);
    let _ = std::fs::remove_file(&exe_path);

    // --- compile ---
    let mut cmd = Command::new(tool("rustc"));
    cmd.current_dir(&job.build_dir)
        .args(["--edition", "2024", "--crate-name", "challenge", "--error-format=json"])
        .args(["-A", "dead_code", "-C", "debuginfo=0", "-o", &exe_name]);
    if job.mode == CheckMode::Test {
        cmd.arg("--test");
    }
    // Unfinished starter code (`todo!()`) leaves parameters unused: don't nag about that yet.
    if job.code.contains("todo!(") {
        cmd.args(["-A", "unused_variables"]);
    }
    cmd.arg("main.rs");
    let compiled = match run_with_timeout(&mut cmd, COMPILE_TIMEOUT) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Outcome::ToolchainMissing(e.to_string());
        }
        Err(e) => {
            crate::log::error(&format!("couldn't start rustc: {e}"));
            return Outcome::Rejected(trf("Couldn't start rustc: {e}", &[("e", &e)]));
        }
    };
    let diags = parse_diagnostics(&compiled.stderr, player_lines);
    if !compiled.success || !exe_path.exists() {
        let mut diags = diags;
        if !diags.iter().any(|d| d.error) {
            // Something went wrong that wasn't a normal diagnostic (e.g. linker).
            diags.push(Diagnostic {
                error: true,
                code: None,
                message: "rustc failed".into(),
                line: None,
                col_start: 0,
                col_end: 0,
                in_hidden_tests: false,
                rendered: compiled.stderr.clone(),
                fixes: vec![],
            });
        }
        return Outcome::CompileFailed { diags };
    }
    let warnings: Vec<Diagnostic> = diags.into_iter().filter(|d| !d.error).collect();

    // --- run ---
    let mut cmd = Command::new(&exe_path);
    cmd.current_dir(&job.build_dir);
    if job.mode == CheckMode::Test {
        cmd.args(["--test-threads=1", "--color", "never"]);
    }
    let ran = match run_with_timeout(&mut cmd, run_timeout(job.mode)) {
        Ok(r) => r,
        Err(e) => return Outcome::Rejected(trf("Couldn't start your program: {e}", &[("e", &e)])),
    };

    let (passed, tests) = match job.mode {
        CheckMode::Stdout => {
            let ok = !ran.timed_out && ran.success && normalize(&ran.stdout) == normalize(&job.expected_stdout);
            (ok, vec![])
        }
        CheckMode::Test => {
            let tests = parse_test_output(&ran.stdout, player_lines);
            let ok = !ran.timed_out && ran.success && !tests.is_empty() && tests.iter().all(|t| t.passed);
            (ok, tests)
        }
    };

    Outcome::Ran {
        warnings,
        passed,
        timed_out: ran.timed_out,
        stdout: ran.stdout,
        stderr: ran.stderr,
        exit_ok: ran.success,
        tests,
        expected: job.expected_stdout.clone(),
    }
}

/// Normalize program output for comparison: unify newlines, trim line ends and
/// trailing blank lines.
pub fn normalize(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    let lines: Vec<&str> = s.lines().map(|l| l.trim_end()).collect();
    let mut end = lines.len();
    while end > 0 && lines[end - 1].is_empty() {
        end -= 1;
    }
    lines[..end].join("\n")
}

/// Remove comments (`//` and nested `/* */`) so forbid-patterns don't trigger on them.
/// With `blank_strings`, the contents of string literals are dropped too. Char literals
/// like `'"'` and lifetimes like `'a` are handled so they can't confuse the scan.
fn strip_source(code: &str, blank_strings: bool) -> String {
    let c: Vec<char> = code.chars().collect();
    let mut out = String::with_capacity(code.len());
    let mut i = 0;
    while i < c.len() {
        match c[i] {
            '/' if c.get(i + 1) == Some(&'/') => {
                while i < c.len() && c[i] != '\n' {
                    i += 1;
                }
            }
            '/' if c.get(i + 1) == Some(&'*') => {
                let mut depth = 0;
                while i < c.len() {
                    if c[i] == '/' && c.get(i + 1) == Some(&'*') {
                        depth += 1;
                        i += 2;
                    } else if c[i] == '*' && c.get(i + 1) == Some(&'/') {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        if c[i] == '\n' {
                            out.push('\n');
                        }
                        i += 1;
                    }
                }
                out.push(' ');
            }
            // Raw strings: r"...", r#"..."#, br##"..."## (no escapes inside).
            'r' if (i == 0 || !(c[i - 1].is_alphanumeric() || c[i - 1] == '_'))
                && {
                    let h = c[i + 1..].iter().take_while(|&&x| x == '#').count();
                    c.get(i + 1 + h) == Some(&'"')
                } =>
            {
                let hashes = c[i + 1..].iter().take_while(|&&x| x == '#').count();
                let open = i + 1 + hashes;
                out.extend(&c[i..=open]);
                let mut k = open + 1;
                let closes = |k: usize| c[k] == '"' && (1..=hashes).all(|j| c.get(k + j) == Some(&'#'));
                while k < c.len() && !closes(k) {
                    if !blank_strings {
                        out.push(c[k]);
                    }
                    k += 1;
                }
                if k < c.len() {
                    out.extend(&c[k..=k + hashes]);
                    k += hashes + 1;
                }
                i = k;
            }
            '"' => {
                out.push('"');
                i += 1;
                while i < c.len() && c[i] != '"' {
                    if c[i] == '\\' && i + 1 < c.len() {
                        if !blank_strings {
                            out.push(c[i]);
                            out.push(c[i + 1]);
                        }
                        i += 2;
                        continue;
                    }
                    if !blank_strings {
                        out.push(c[i]);
                    }
                    i += 1;
                }
                if i < c.len() {
                    out.push('"');
                    i += 1;
                }
            }
            '\'' => {
                // A char literal ('x', '\n', '"') or a lifetime ('a): copy it whole.
                let end = if c.get(i + 1) == Some(&'\\') {
                    (i + 2..c.len().min(i + 12)).find(|&k| c[k] == '\'')
                } else if c.get(i + 2) == Some(&'\'') {
                    Some(i + 2)
                } else {
                    None
                };
                match end {
                    Some(e) => {
                        out.extend(&c[i..=e]);
                        i = e + 1;
                    }
                    None => {
                        out.push('\'');
                        i += 1;
                    }
                }
            }
            ch => {
                out.push(ch);
                i += 1;
            }
        }
    }
    out
}

struct RunResult {
    stdout: String,
    stderr: String,
    success: bool,
    timed_out: bool,
}

fn read_capped(mut r: impl Read) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 8192];
    let mut cut = false;
    loop {
        match r.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                if buf.len() < OUTPUT_CAP {
                    let take = n.min(OUTPUT_CAP - buf.len());
                    buf.extend_from_slice(&chunk[..take]);
                    cut |= take < n;
                } else {
                    cut = true;
                }
            }
        }
    }
    let mut s = String::from_utf8_lossy(&buf).into_owned();
    if cut {
        s.push_str(&format!("\n... (output cut off after {} KB)\n", OUTPUT_CAP / 1024));
    }
    s
}

fn run_with_timeout(cmd: &mut Command, timeout: Duration) -> std::io::Result<RunResult> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let mut child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let out = child.stdout.take().expect("piped stdout");
    let err = child.stderr.take().expect("piped stderr");
    let t_out = thread::spawn(move || read_capped(out));
    let t_err = thread::spawn(move || read_capped(err));
    let start = Instant::now();
    let (success, timed_out) = loop {
        if let Some(status) = child.try_wait()? {
            break (status.success(), false);
        }
        if start.elapsed() > timeout {
            let _ = child.kill();
            let _ = child.wait();
            break (false, true);
        }
        thread::sleep(Duration::from_millis(10));
    };
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();
    Ok(RunResult { stdout, stderr, success, timed_out })
}

pub fn parse_diagnostics(stderr: &str, player_lines: usize) -> Vec<Diagnostic> {
    let mut out = Vec::new();
    for line in stderr.lines() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        let level = v["level"].as_str().unwrap_or("");
        let message = v["message"].as_str().unwrap_or("").to_string();
        if level != "error" && level != "warning" {
            continue;
        }
        if message.starts_with("aborting due to") || message.contains("warning emitted") || message.contains("warnings emitted") {
            continue;
        }
        let code = v["code"]["code"].as_str().map(str::to_string);
        let spans = v["spans"].as_array().cloned().unwrap_or_default();
        let primary = spans.iter().find(|s| s["is_primary"].as_bool() == Some(true)).or(spans.first());
        let (mut line_no, mut col_start, mut col_end, mut hidden) = (None, 0, 0, false);
        if let Some(s) = primary {
            let ls = s["line_start"].as_u64().unwrap_or(0) as usize;
            let le = s["line_end"].as_u64().unwrap_or(0) as usize;
            if ls >= 1 && ls <= player_lines {
                line_no = Some(ls);
                col_start = s["column_start"].as_u64().unwrap_or(1).saturating_sub(1) as usize;
                col_end = if le == ls {
                    s["column_end"].as_u64().unwrap_or(1).saturating_sub(1) as usize
                } else {
                    usize::MAX
                };
            } else if ls > player_lines {
                hidden = true;
            }
        }
        out.push(Diagnostic {
            error: level == "error",
            code,
            message,
            line: line_no,
            col_start,
            col_end,
            in_hidden_tests: hidden,
            rendered: v["rendered"].as_str().unwrap_or("").trim_end().to_string(),
            fixes: parse_fixes(&v, player_lines),
        });
    }
    out
}

/// Collect compiler suggestions that only touch the player's lines.
fn parse_fixes(v: &serde_json::Value, player_lines: usize) -> Vec<Fix> {
    let mut fixes = Vec::new();
    for child in v["children"].as_array().into_iter().flatten() {
        let mut edits = Vec::new();
        let mut ok = true;
        for span in child["spans"].as_array().into_iter().flatten() {
            let Some(text) = span["suggested_replacement"].as_str() else { continue };
            let applicability = span["suggestion_applicability"].as_str().unwrap_or("");
            if applicability == "HasPlaceholders" {
                ok = false;
            }
            let ls = span["line_start"].as_u64().unwrap_or(0) as usize;
            let le = span["line_end"].as_u64().unwrap_or(0) as usize;
            if ls == 0 || le > player_lines {
                ok = false;
            }
            edits.push(FixEdit {
                line_start: ls,
                col_start: span["column_start"].as_u64().unwrap_or(1).saturating_sub(1) as usize,
                line_end: le,
                col_end: span["column_end"].as_u64().unwrap_or(1).saturating_sub(1) as usize,
                text: text.to_string(),
            });
        }
        if ok && !edits.is_empty() {
            let label = child["message"].as_str().unwrap_or("apply suggestion").to_string();
            fixes.push(Fix { label, edits });
        }
    }
    fixes
}

/// Format code with `rustfmt` (the "Format on Save" upgrade). None if rustfmt is missing
/// or the code doesn't parse.
pub fn rustfmt(code: &str) -> Option<String> {
    use std::io::Write;
    let mut cmd = Command::new(tool("rustfmt"));
    cmd.args(["--edition", "2024", "--emit", "stdout"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().ok()?;
    child.stdin.take()?.write_all(code.as_bytes()).ok()?;
    let out = child.wait_with_output().ok()?;
    if !out.status.success() {
        return None;
    }
    String::from_utf8(out.stdout).ok()
}

/// Run only the player's own `#[test]`s (the "Test Runner" upgrade).
pub fn spawn_player_tests(def: &ChallengeDef, code: String, build_root: &Path) -> Receiver<Outcome> {
    let mut job = Job::new(def, code, build_root);
    job.mode = CheckMode::Test;
    job.tests = String::new();
    job.forbid.clear();
    job.build_dir = build_root.join(format!("{}_mytests", def.id));
    spawn(job)
}

/// Compile without running, for the editor's live check ("Lantern Language Server").
/// Returns diagnostics for the player's code (errors and warnings).
pub fn spawn_check(def: &ChallengeDef, code: String, build_root: &Path) -> Receiver<Vec<Diagnostic>> {
    let (tx, rx) = channel();
    let job = Job::new(def, code, build_root);
    let dir = build_root.join(format!("{}_check", def.id));
    thread::spawn(move || {
        let _ = tx.send(check(&job, &dir).unwrap_or_default());
    });
    rx
}

fn check(job: &Job, dir: &Path) -> Option<Vec<Diagnostic>> {
    std::fs::create_dir_all(dir).ok()?;
    let player_lines = job.code.lines().count().max(1);
    std::fs::write(dir.join("main.rs"), assemble(&job.code, job.mode, &job.tests)).ok()?;
    let mut cmd = Command::new(tool("rustc"));
    cmd.current_dir(dir)
        .args(["--edition", "2024", "--crate-name", "challenge", "--error-format=json"])
        .args(["-A", "dead_code", "--emit=metadata", "-o", "check.rmeta"]);
    if job.mode == CheckMode::Test {
        cmd.arg("--test");
    }
    // Unfinished starter code (`todo!()`) leaves parameters unused: don't nag about that yet.
    if job.code.contains("todo!(") {
        cmd.args(["-A", "unused_variables"]);
    }
    cmd.arg("main.rs");
    let out = run_with_timeout(&mut cmd, COMPILE_TIMEOUT).ok()?;
    Some(parse_diagnostics(&out.stderr, player_lines))
}

/// Parse libtest's human output into per-test results with failure messages.
/// Results of a `--test` run. `player_lines`: how many lines are the player's own code.
pub fn parse_test_output(stdout: &str, player_lines: usize) -> Vec<TestResult> {
    let mut results: Vec<TestResult> = Vec::new();
    for line in stdout.lines() {
        let Some(rest) = line.strip_prefix("test ") else { continue };
        let Some((name, status)) = rest.rsplit_once(" ... ") else { continue };
        let (passed, message) = match status.trim() {
            "ok" => (true, String::new()),
            "FAILED" => (false, String::new()),
            // Started but never reported: the run was stopped while this check was going.
            "" => (false, tr(TIMED_OUT).to_string()),
            _ => continue,
        };
        results.push(TestResult { name: pretty_test_name(name), passed, message });
    }
    // Failure details: "---- hidden_tests::name stdout ----" sections.
    let lines: Vec<&str> = stdout.lines().collect();
    let mut i = 0;
    while i < lines.len() {
        if let Some(name) = lines[i].strip_prefix("---- ").and_then(|l| l.strip_suffix(" stdout ----")) {
            let pretty = pretty_test_name(name);
            let mut msg = Vec::new();
            i += 1;
            while i < lines.len() && !lines[i].starts_with("---- ") && lines[i].trim() != "failures:" {
                let l = lines[i];
                if l.starts_with("thread '") {
                    // "thread '...' panicked at main.rs:12:5:" -> point at the player's line.
                    let at = l.split("panicked at main.rs:").nth(1).and_then(|r| r.split(':').next()).and_then(|n| n.parse::<usize>().ok());
                    if let Some(n) = at.filter(|n| *n <= player_lines) {
                        msg.push(trf("(It crashed on line {n} of your code.)", &[("n", &n)]));
                    }
                } else if !(l.starts_with("note: run with") || l.trim().is_empty()) {
                    msg.push(l.to_string());
                }
                i += 1;
            }
            if let Some(r) = results.iter_mut().find(|r| r.name == pretty && r.message.is_empty()) {
                r.message = msg.join("\n");
            }
            continue;
        }
        i += 1;
    }
    results
}

/// Message for a check that was still running when the time ran out.
pub const TIMED_OUT: &str = n_("[TIMED OUT] This check never finished: it was still running when the time ran out. Look for a loop that never ends, a lock that's never released, or a read that waits forever.");

fn pretty_test_name(name: &str) -> String {
    name.trim().trim_start_matches("hidden_tests::").replace('_', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_rustc_versions() {
        assert_eq!(parse_version("rustc 1.99.1 (abc123 2026-10-01)"), Some((1, 99)));
        assert_eq!(parse_version("rustc 1.85.0-nightly"), Some((1, 85)));
        assert!(parse_version("rustc 1.84.0 (x)").unwrap() < MIN_RUST);
        assert_eq!(parse_version("garbage"), None);
    }

    #[test]
    fn toolchain_check_finds_working_rustc() {
        assert!(matches!(check_toolchain(false), Toolchain::Ready { .. }), "this machine has rustc");
    }

    /// The live check reports a moved-value error with rustc's "clone it" quick fix,
    /// and applying the fix's edits makes the code compile.
    #[test]
    fn live_check_finds_errors_with_quick_fixes() {
        let code = "fn main() {
    let s = String::from(\"a\");
    let t = s;
    println!(\"{s} {t}\");
}
";
        let job = Job {
            code: code.to_string(),
            mode: CheckMode::Stdout,
            tests: String::new(),
            expected_stdout: String::new(),
            forbid: vec![],
            build_dir: PathBuf::new(),
        };
        let dir = std::env::temp_dir().join(format!("lf_check_test_{}", std::process::id()));
        let diags = check(&job, &dir).expect("rustc runs");
        let err = diags.iter().find(|d| d.error).expect("an error");
        assert_eq!(err.code.as_deref(), Some("E0382"));
        assert_eq!(err.line, Some(4));
        let fix = err.fixes.first().expect("rustc suggests a fix");
        let mut lines: Vec<String> = code.lines().map(str::to_string).collect();
        for e in &fix.edits {
            assert_eq!(e.line_start, e.line_end);
            let line: Vec<char> = lines[e.line_start - 1].chars().collect();
            let new: String = line[..e.col_start].iter().chain(e.text.chars().collect::<Vec<_>>().iter()).chain(line[e.col_end..].iter()).collect();
            lines[e.line_start - 1] = new;
        }
        let fixed = Job { code: lines.join("
"), ..job };
        let after = check(&fixed, &dir).expect("rustc runs");
        assert!(!after.iter().any(|d| d.error), "fix didn't compile: {:?}", fixed.code);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn normalize_ignores_crlf_and_trailing_space() {
        assert_eq!(normalize("a  \r\nb\r\n\r\n"), "a\nb");
    }

    #[test]
    fn parses_libtest_output() {
        let out = "\nrunning 2 tests\ntest hidden_tests::rope_ok ... ok\ntest hidden_tests::rope_bad ... FAILED\n\nfailures:\n\n---- hidden_tests::rope_bad stdout ----\n\nthread 'hidden_tests::rope_bad' panicked at main.rs:9:5:\nassertion `left == right` failed: need 13m\n  left: 12\n right: 13\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n\n\nfailures:\n    hidden_tests::rope_bad\n";
        let r = parse_test_output(out, 100);
        assert_eq!(r.len(), 2);
        assert!(r[0].passed);
        assert!(!r[1].passed);
        assert_eq!(r[1].name, "rope bad");
        assert!(r[1].message.contains("need 13m"));
        assert!(r[1].message.contains("left: 12"));
    }

    /// Content QA: every reference solution passes, every starter fails.
    /// Requires `rustc` on PATH (which the game needs anyway).
    #[test]
    fn solutions_pass_and_starters_fail() {
        use crate::content::{Content, test_langs, test_root};
        let root = test_root();
        // LF_ONLY=<island or challenge ids, comma separated> limits the test while authoring,
        // and LF_LANG=<codes> to some languages (e.g. LF_LANG=es).
        let only: Vec<String> = std::env::var("LF_ONLY").map(|v| v.split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default();
        let mut failures: Vec<String> = vec![];
        for lang in test_langs() {
            let content = Content::load_from(&root, lang).unwrap_or_else(|e| panic!("[{}] content: {e}", lang.code()));
            let build = std::env::temp_dir().join("lanternfall-test-build").join(std::process::id().to_string()).join(lang.code());
            let challenges: Vec<_> = content
                .ordered_challenges()
                .into_iter()
                .filter(|c| {
                    only.is_empty()
                        || only.iter().any(|o| *o == c.id || content.island_of(&c.id).is_some_and(|i| i.id == *o))
                })
                .collect();
            let results: Vec<(String, String)> = thread::scope(|s| {
                let handles: Vec<_> = challenges
                    .iter()
                    .map(|c| {
                        let build = build.clone();
                        s.spawn(move || {
                            let mut problems = String::new();
                            let solved = run(&Job::new(c, c.solution.clone(), &build.join("solution")));
                            if !matches!(solved, Outcome::Ran { passed: true, .. }) {
                                problems.push_str(&format!("solution does not pass: {solved:#?}
"));
                            }
                            let started = run(&Job::new(c, c.starter.clone(), &build.join("starter")));
                            if matches!(started, Outcome::Ran { passed: true, .. }) {
                                problems.push_str("starter code already passes!
");
                            }
                            (c.id.clone(), problems)
                        })
                    })
                    .collect();
                handles.into_iter().map(|h| h.join().unwrap()).collect()
            });
            failures.extend(
                results.into_iter().filter(|(_, p)| !p.is_empty()).map(|(id, p)| format!("== [{}] {id} ==
{p}", lang.code())),
            );
        }
        assert!(failures.is_empty(), "{}", failures.join("
"));
    }

    /// Translations only change text: a translated starter, solution and hidden tests are the
    /// English code with different comments and string contents.
    #[test]
    fn translated_code_matches_english() {
        use crate::content::{Content, test_langs, test_root};
        use crate::i18n::Lang;
        let root = test_root();
        let en = Content::load_from(&root, Lang::En).unwrap();
        let shape = |code: &str| strip_source(code, true).split_whitespace().collect::<Vec<_>>().join(" ");
        let mut problems = vec![];
        for lang in test_langs().into_iter().filter(|l| *l != Lang::En) {
            let tr = Content::load_from(&root, lang).unwrap();
            for c in en.ordered_challenges() {
                let t = &tr.challenges[&c.id];
                for (field, a, b) in [("starter", &c.starter, &t.starter), ("solution", &c.solution, &t.solution), ("tests", &c.tests, &t.tests)] {
                    let (sa, sb) = (shape(a), shape(b));
                    if sa != sb {
                        let at = sa.chars().zip(sb.chars()).take_while(|(x, y)| x == y).count();
                        let near = |s: &str| s.chars().skip(at.saturating_sub(30)).take(70).collect::<String>();
                        problems.push(format!("[{}] {} {field} differs from English beyond text:
  en: ...{}
  {}: ...{}", lang.code(), c.id, near(&sa), lang.code(), near(&sb)));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("
"));
    }

    #[test]
    fn strip_source_handles_comments_strings_and_chars() {
        assert_eq!(strip_source("let a = \"//x\"; // hi", false), "let a = \"//x\"; ");
        assert_eq!(strip_source("/* the old for loop */ x", false), "  x");
        assert_eq!(strip_source("/* a /* nested */ for */x", false), " x");
        assert_eq!(strip_source("let q = '\"'; // for later", false), "let q = '\"'; ");
        assert_eq!(strip_source("fn f<'a>(s: &'a str) {} // for", false), "fn f<'a>(s: &'a str) {} ");
        assert_eq!(strip_source("println!(\"waiting for x\");", true), "println!(\"\");");
        assert_eq!(strip_source("let s = r#\"a \"quoted\" // x\"#; // c", true), "let s = r#\"\"#; ");
        assert_eq!(strip_source("let s = r#\"a // b\"#;", false), "let s = r#\"a // b\"#;");
        assert_eq!(strip_source("for r in x {}", true), "for r in x {}");
    }
}
