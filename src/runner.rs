//! Compiles and checks player code using the real `rustc`.
//!
//! Each run happens on a background thread so the game keeps rendering. Results come
//! back over a channel. Programs are killed after a timeout so an accidental infinite
//! loop can't hang the game.
//!
//! Every job is registered while it runs, so it can be stopped: a new run of the same job
//! stops the old one, dropping a job's [`Task`] stops it (leaving the bench), and
//! [`shutdown`] stops everything when the game quits. On Windows each player program runs in
//! its own Job Object, so stopping it also stops any processes it started, and everything we
//! start is killed by Windows if the game itself exits or crashes. Elsewhere the player's
//! program gets its own process group, which is killed as a whole; after a crash of the game
//! itself, a program still running is cut off at its next write to the (closed) output pipe.

use crate::i18n::{n_, tr, trf};
use crate::content::{ChallengeDef, CheckMode};
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

/// A command that doesn't flash a console window (the release game has none of its own, so
/// Windows would open one for every console program it starts).
pub fn command(program: impl AsRef<std::ffi::OsStr>) -> Command {
    #[allow(unused_mut)]
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Stops a job: the compiler or program it's waiting on is killed and it ends early.
#[derive(Clone, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// A job on a background thread. Dropping it stops the job.
pub struct Task<T> {
    rx: Receiver<T>,
    cancel: Cancel,
}

impl<T> Task<T> {
    /// The result, once it's ready.
    pub fn try_recv(&self) -> Option<T> {
        self.rx.try_recv().ok()
    }
}

impl<T> Drop for Task<T> {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

/// A running job and the build folder it uses.
struct Active {
    id: u64,
    dir: PathBuf,
    cancel: Cancel,
}

static ACTIVE: Mutex<Vec<Active>> = Mutex::new(Vec::new());
static NEXT_ID: AtomicU64 = AtomicU64::new(1);

fn active() -> std::sync::MutexGuard<'static, Vec<Active>> {
    ACTIVE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Removes a job from ACTIVE when its thread ends (even by panic).
struct Registered(u64);

impl Drop for Registered {
    fn drop(&mut self) {
        active().retain(|a| a.id != self.0);
    }
}

/// Run `work` on a background thread as a job using build folder `dir`. An older job using the
/// same folder is stopped first (its program may still hold the files we're about to replace).
fn start<T: Send + 'static>(dir: PathBuf, work: impl FnOnce(&Cancel) -> T + Send + 'static) -> Task<T> {
    let cancel = Cancel::default();
    let id = NEXT_ID.fetch_add(1, Ordering::Relaxed);
    {
        let mut active = active();
        for a in active.iter().filter(|a| a.dir == dir) {
            a.cancel.cancel();
        }
        active.push(Active { id, dir: dir.clone(), cancel: cancel.clone() });
    }
    let (tx, rx) = channel();
    let c = cancel.clone();
    thread::spawn(move || {
        let _registered = Registered(id);
        // Give the stopped job a moment to kill its program and let go of the folder.
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) && active().iter().any(|a| a.dir == dir && a.id < id) {
            thread::sleep(Duration::from_millis(10));
        }
        if !c.is_cancelled() {
            let _ = tx.send(work(&c));
        }
    });
    Task { rx, cancel }
}

/// Stop every running job and wait (briefly) for their programs to be killed. Call on quit.
pub fn shutdown() {
    for a in active().iter() {
        a.cancel.cancel();
    }
    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(1500) && !active().is_empty() {
        thread::sleep(Duration::from_millis(10));
    }
}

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
    /// Run rustfmt over the code first (Format on Save), and check the formatted code.
    pub format: bool,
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
            format: false,
        }
    }
}

/// What a run job sends back.
pub struct Finished {
    pub outcome: Outcome,
    /// The formatted code, when the job formatted it and that changed it. The outcome's line
    /// numbers refer to this text.
    pub formatted: Option<String>,
}

/// Start a job on a background thread.
pub fn spawn(mut job: Job) -> Task<Finished> {
    start(job.build_dir.clone(), move |cancel| {
        let mut formatted = None;
        if job.format
            && let Some(f) = rustfmt_with(&job.code, cancel).filter(|f| *f != job.code)
        {
            job.code = f.clone();
            formatted = Some(f);
        }
        Finished { outcome: run_cancellable(&job, cancel), formatted }
    })
}

/// Format code with rustfmt on a background thread. The result is None if rustfmt is missing,
/// the code doesn't parse, or it took too long.
pub fn spawn_format(code: String) -> Task<Option<String>> {
    start(PathBuf::from("<rustfmt>"), move |cancel| rustfmt_with(&code, cancel))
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
    /// rustup is installed but has no default toolchain (`rustup default stable` fixes it).
    NoDefault { detail: String },
    /// rustc is older than MIN_RUST.
    TooOld { version: String },
    /// rustc runs but can't link a program (no C linker / build tools).
    NoLinker { version: String, detail: String },
}

/// Tools looked up so far: name, command, and whether `--version` worked.
static TOOLS: Mutex<Vec<(&'static str, PathBuf, bool)>> = Mutex::new(Vec::new());

/// The command for a Rust tool: found on PATH, or in the cargo bin folder (rustup puts it there,
/// and a freshly installed rustup isn't on this process's PATH until the game restarts).
/// Looked up once (see `check_toolchain(true)` to look again).
pub fn tool(name: &'static str) -> PathBuf {
    lookup(name).0
}

/// Whether the tool ran (`<tool> --version` succeeded) when it was looked up.
pub fn has_tool(name: &'static str) -> bool {
    lookup(name).1
}

fn lookup(name: &'static str) -> (PathBuf, bool) {
    // Held while searching, so two threads asking at once don't both run the search.
    let mut tools = TOOLS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, p, ok)) = tools.iter().find(|(n, ..)| *n == name) {
        return (p.clone(), *ok);
    }
    let found = find_tool(name);
    tools.push((name, found.0.clone(), found.1));
    found
}

/// The first candidate whose `--version` works; else the first that starts at all (e.g. a
/// rustup proxy with no toolchain installed, so the error can be shown); else just `name`.
fn find_tool(name: &str) -> (PathBuf, bool) {
    let mut starts = None;
    for c in tool_candidates(name, cfg!(target_os = "macos")) {
        match command(&c).arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status() {
            Ok(s) if s.success() => return (c, true),
            Ok(_) => {
                starts.get_or_insert(c);
            }
            Err(_) => {}
        }
    }
    (starts.unwrap_or_else(|| PathBuf::from(name)), false)
}

/// Where to look for a Rust tool, in order: PATH, then the cargo bin folders. On macOS also
/// Homebrew's (`/opt/homebrew/bin` on Apple Silicon, `/usr/local/bin` on Intel, where the
/// standalone Rust installer goes too): a game opened from Finder gets launchd's PATH
/// (`/usr/bin:/bin:/usr/sbin:/sbin`), not the shell's, so `brew install rust` isn't on it.
fn tool_candidates(name: &str, mac: bool) -> Vec<PathBuf> {
    let mut candidates = vec![PathBuf::from(name)];
    let exe = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    if let Some(home) = std::env::var_os("CARGO_HOME") {
        candidates.push(PathBuf::from(home).join("bin").join(&exe));
    }
    let home = std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" });
    if let Some(home) = home {
        candidates.push(PathBuf::from(home).join(".cargo").join("bin").join(&exe));
    }
    if mac {
        candidates.push(Path::new("/opt/homebrew/bin").join(&exe));
        candidates.push(Path::new("/usr/local/bin").join(&exe));
    }
    candidates
}

/// rustup's error when it has no toolchain to run ("no default is configured").
fn is_no_default_toolchain(stderr: &str) -> bool {
    let s = stderr.to_lowercase();
    s.contains("no default") || s.contains("rustup default") || s.contains("rustup could not choose")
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
    let version = match command(&rustc).arg("--version").stdin(Stdio::null()).output() {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout).trim().to_string(),
        Ok(out) => {
            let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
            crate::log::error(&format!("toolchain check: `rustc --version` failed:\n{stderr}"));
            if is_no_default_toolchain(&stderr) {
                let detail = stderr.lines().filter(|l| !l.trim().is_empty()).take(4).collect::<Vec<_>>().join("\n");
                return Toolchain::NoDefault { detail };
            }
            return Toolchain::Missing;
        }
        Err(_) => return Toolchain::Missing,
    };
    if parse_version(&version).is_some_and(|v| v < MIN_RUST) {
        return Toolchain::TooOld { version };
    }
    // Compile and link a hello world: catches a missing linker (e.g. no MSVC build tools).
    let dir = std::env::temp_dir().join(format!("lanternfall-check-{}", std::process::id()));
    let _ = std::fs::create_dir_all(&dir);
    let _ = std::fs::write(dir.join("main.rs"), "fn main() { println!(\"ok\"); }\n");
    let exe = format!("hello{}", std::env::consts::EXE_SUFFIX);
    let mut cmd = command(&rustc);
    cmd.current_dir(&dir).args(["--edition", "2024", "-C", "debuginfo=0", "-o", &exe, "main.rs"]);
    let linked = run_with_timeout(&mut cmd, COMPILE_TIMEOUT, &Cancel::default(), Spawn::Tool);
    let _ = std::fs::remove_dir_all(&dir);
    match linked {
        Ok(r) if r.success => {}
        Ok(r) => {
            let detail: String = r.stderr.lines().filter(|l| !l.trim().is_empty()).take(6).collect::<Vec<_>>().join("\n");
            crate::log::error(&format!("toolchain check: rustc can't build a program:\n{}", r.stderr));
            return Toolchain::NoLinker { version, detail };
        }
        Err(e) => {
            crate::log::error(&format!("toolchain check: couldn't run rustc: {e}"));
            return Toolchain::Missing;
        }
    }
    // The lookup already ran `rustfmt --version`.
    Toolchain::Ready { version, rustfmt: has_tool("rustfmt") }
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

/// Run a job here and now (tests; the game uses `spawn`).
#[cfg(test)]
pub fn run(job: &Job) -> Outcome {
    run_cancellable(job, &Cancel::default())
}

/// Delete a file if it's there. False if it's there and can't be deleted (e.g. the program is
/// still running, or an antivirus scanner holds it).
fn remove_if_present(path: &Path) -> bool {
    match std::fs::remove_file(path) {
        Ok(()) => true,
        Err(e) => e.kind() == std::io::ErrorKind::NotFound || !path.exists(),
    }
}

/// Folders made when a build folder's old program couldn't be replaced (see `run_cancellable`).
const SPARE_PREFIX: &str = "spare-";

fn run_cancellable(job: &Job, cancel: &Cancel) -> Outcome {
    // Cheap content checks first (e.g. "don't just print the literal answer").
    for (pattern, why, code_only) in &job.forbid {
        if strip_source(&job.code, *code_only).contains(pattern.as_str()) {
            return Outcome::Rejected(why.clone());
        }
    }

    if let Err(e) = std::fs::create_dir_all(&job.build_dir) {
        return Outcome::Rejected(trf("Couldn't create build folder: {e}", &[("e", &e)]));
    }
    let exe_name = format!("challenge{}", std::env::consts::EXE_SUFFIX);
    // Spare folders from earlier runs: remove the ones no longer in use.
    if let Ok(entries) = std::fs::read_dir(&job.build_dir) {
        for e in entries.flatten() {
            if e.file_name().to_string_lossy().starts_with(SPARE_PREFIX) {
                let _ = std::fs::remove_dir_all(e.path());
            }
        }
    }
    let mut dir = job.build_dir.clone();
    if !remove_if_present(&dir.join(&exe_name)) {
        // The last build's program is still running or locked: rustc couldn't replace it, so
        // build in a fresh folder instead.
        let spare = dir.join(format!("{SPARE_PREFIX}{}-{}", std::process::id(), NEXT_ID.fetch_add(1, Ordering::Relaxed)));
        crate::log::warn(&format!("{} is locked; building in {}", dir.join(&exe_name).display(), spare.display()));
        if let Err(e) = std::fs::create_dir_all(&spare) {
            return Outcome::Rejected(trf("Couldn't create build folder: {e}", &[("e", &e)]));
        }
        dir = spare;
    }
    let player_lines = job.code.lines().count().max(1);
    let src = assemble(&job.code, job.mode, &job.tests);
    if let Err(e) = std::fs::write(dir.join("main.rs"), &src) {
        return Outcome::Rejected(trf("Couldn't write source file: {e}", &[("e", &e)]));
    }
    let exe_path = dir.join(&exe_name);

    // --- compile ---
    let mut cmd = command(tool("rustc"));
    cmd.current_dir(&dir)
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
    let compiled = match run_with_timeout(&mut cmd, COMPILE_TIMEOUT, cancel, Spawn::Tool) {
        Ok(r) => r,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Outcome::ToolchainMissing(e.to_string());
        }
        Err(e) => {
            crate::log::error(&format!("couldn't start rustc: {e}"));
            return Outcome::Rejected(trf("Couldn't start rustc: {e}", &[("e", &e)]));
        }
    };
    // MSVC writes a debug database next to the program even without debug info: not needed.
    let _ = std::fs::remove_file(dir.join("challenge.pdb"));
    if cancel.is_cancelled() {
        return Outcome::Rejected("stopped".into());
    }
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
    let mut cmd = command(&exe_path);
    cmd.current_dir(&dir);
    if job.mode == CheckMode::Test {
        cmd.args(["--test-threads=1", "--color", "never"]);
    }
    let ran = match run_with_timeout(&mut cmd, run_timeout(job.mode), cancel, Spawn::Program) {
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

/// What `run_with_timeout` starts.
#[derive(Clone, Copy, PartialEq)]
enum Spawn {
    /// rustc or rustfmt.
    Tool,
    /// The player's program: it may start processes of its own, which are stopped with it.
    Program,
}

fn run_with_timeout(cmd: &mut Command, timeout: Duration, cancel: &Cancel, kind: Spawn) -> std::io::Result<RunResult> {
    run_with_input(cmd, timeout, cancel, kind, None)
}

/// Run a command to completion, the timeout, or `cancel`, collecting its output. `input` is
/// written to its stdin.
fn run_with_input(cmd: &mut Command, timeout: Duration, cancel: &Cancel, kind: Spawn, input: Option<String>) -> std::io::Result<RunResult> {
    #[cfg(unix)]
    if kind == Spawn::Program {
        // Its own process group, so killing the group stops whatever it started too.
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let stdin = if input.is_some() { Stdio::piped() } else { Stdio::null() };
    let mut child = cmd.stdin(stdin).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()?;
    let tree = sys::adopt(&child, kind);
    if let (Some(text), Some(mut pipe)) = (input, child.stdin.take()) {
        thread::spawn(move || {
            use std::io::Write;
            let _ = pipe.write_all(text.as_bytes());
        });
    }
    let out = child.stdout.take().expect("piped stdout");
    let err = child.stderr.take().expect("piped stderr");
    let t_out = thread::spawn(move || read_capped(out));
    let t_err = thread::spawn(move || read_capped(err));
    let start = Instant::now();
    let (success, timed_out) = loop {
        match child.try_wait() {
            Ok(Some(status)) => break (status.success(), false),
            Ok(None) => {}
            Err(e) => {
                kill(&mut child, &tree, kind);
                return Err(e);
            }
        }
        let late = start.elapsed() > timeout;
        if late || cancel.is_cancelled() {
            kill(&mut child, &tree, kind);
            break (false, late);
        }
        thread::sleep(Duration::from_millis(10));
    };
    // Whatever the program left running (it's finished) goes too, so it can't hold the pipes open.
    drop(tree);
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();
    Ok(RunResult { stdout, stderr, success, timed_out })
}

fn kill(child: &mut Child, tree: &sys::Tree, kind: Spawn) {
    tree.kill();
    #[cfg(unix)]
    if kind == Spawn::Program {
        sys::kill_group(child.id());
    }
    let _ = kind;
    let _ = child.kill();
    let _ = child.wait();
}

/// Stopping a process together with the processes it started.
#[cfg(windows)]
mod sys {
    use super::Spawn;
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    use std::process::Child;
    use std::sync::OnceLock;

    type Handle = *mut c_void;
    const JOB_OBJECT_EXTENDED_LIMIT_INFORMATION: i32 = 9;
    const JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE: u32 = 0x2000;

    #[repr(C)]
    #[derive(Default)]
    struct BasicLimits {
        per_process_user_time_limit: i64,
        per_job_user_time_limit: i64,
        limit_flags: u32,
        minimum_working_set_size: usize,
        maximum_working_set_size: usize,
        active_process_limit: u32,
        affinity: usize,
        priority_class: u32,
        scheduling_class: u32,
    }

    #[repr(C)]
    #[derive(Default)]
    struct ExtendedLimits {
        basic: BasicLimits,
        io_counters: [u64; 6],
        process_memory_limit: usize,
        job_memory_limit: usize,
        peak_process_memory_used: usize,
        peak_job_memory_used: usize,
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateJobObjectW(attributes: *mut c_void, name: *const u16) -> Handle;
        fn SetInformationJobObject(job: Handle, class: i32, info: *const c_void, len: u32) -> i32;
        fn AssignProcessToJobObject(job: Handle, process: Handle) -> i32;
        fn TerminateJobObject(job: Handle, exit_code: u32) -> i32;
        fn CloseHandle(h: Handle) -> i32;
    }

    /// A Job Object whose processes all die when it's closed (or when this game exits, which
    /// closes it).
    fn new_job() -> Option<Handle> {
        unsafe {
            let job = CreateJobObjectW(std::ptr::null_mut(), std::ptr::null());
            if job.is_null() {
                return None;
            }
            let limits = ExtendedLimits { basic: BasicLimits { limit_flags: JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, ..Default::default() }, ..Default::default() };
            let ok = SetInformationJobObject(
                job,
                JOB_OBJECT_EXTENDED_LIMIT_INFORMATION,
                &limits as *const ExtendedLimits as *const c_void,
                std::mem::size_of::<ExtendedLimits>() as u32,
            );
            if ok == 0 {
                CloseHandle(job);
                return None;
            }
            Some(job)
        }
    }

    /// The player's program's own Job Object (None for tools, or if Windows refused one).
    pub struct Tree(Option<Handle>);

    impl Tree {
        /// Stop the program and everything it started.
        pub fn kill(&self) {
            if let Some(job) = self.0 {
                unsafe { TerminateJobObject(job, 1) };
            }
        }
    }

    impl Drop for Tree {
        fn drop(&mut self) {
            if let Some(job) = self.0.take() {
                unsafe { CloseHandle(job) };
            }
        }
    }

    /// Put a new process in a Job Object: the player's program in its own (stopped as a whole
    /// with `Tree::kill`), tools in one shared job. Either way, Windows kills them if the game
    /// exits or crashes while they run.
    pub fn adopt(child: &Child, kind: Spawn) -> Tree {
        let process = child.as_raw_handle() as Handle;
        match kind {
            Spawn::Program => {
                let job = new_job();
                if let Some(j) = job
                    && unsafe { AssignProcessToJobObject(j, process) } == 0
                {
                    unsafe { CloseHandle(j) };
                    return Tree(None);
                }
                Tree(job)
            }
            Spawn::Tool => {
                // Stored as an address: raw handles aren't Sync.
                static SHARED: OnceLock<Option<usize>> = OnceLock::new();
                if let Some(job) = SHARED.get_or_init(|| new_job().map(|j| j as usize)) {
                    unsafe { AssignProcessToJobObject(*job as Handle, process) };
                }
                Tree(None)
            }
        }
    }
}

#[cfg(not(windows))]
mod sys {
    use super::Spawn;
    use std::process::Child;

    pub struct Tree;

    impl Tree {
        pub fn kill(&self) {}
    }

    pub fn adopt(_child: &Child, _kind: Spawn) -> Tree {
        Tree
    }

    #[cfg(unix)]
    unsafe extern "C" {
        #[link_name = "kill"]
        fn c_kill(pid: i32, sig: i32) -> i32;
    }

    /// SIGKILL the process group `pid` leads.
    #[cfg(unix)]
    pub fn kill_group(pid: u32) {
        unsafe { c_kill(-(pid as i32), 9) };
    }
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
/// or the code doesn't parse. Blocks: use [`spawn_format`] from the game.
#[cfg(test)]
pub fn rustfmt(code: &str) -> Option<String> {
    rustfmt_with(code, &Cancel::default())
}

/// rustfmt shouldn't take more than a moment; if it hangs, give up and leave the code alone.
const FORMAT_TIMEOUT: Duration = Duration::from_secs(10);

fn rustfmt_with(code: &str, cancel: &Cancel) -> Option<String> {
    if !has_tool("rustfmt") {
        return None;
    }
    let mut cmd = command(tool("rustfmt"));
    cmd.args(["--edition", "2024", "--emit", "stdout"]);
    let out = run_with_input(&mut cmd, FORMAT_TIMEOUT, cancel, Spawn::Tool, Some(code.to_string())).ok()?;
    if !out.success || out.stdout.is_empty() {
        return None;
    }
    Some(out.stdout)
}

/// Run only the player's own `#[test]`s (the "Test Runner" upgrade).
pub fn spawn_player_tests(def: &ChallengeDef, code: String, build_root: &Path, format: bool) -> Task<Finished> {
    let mut job = Job::new(def, code, build_root);
    job.mode = CheckMode::Test;
    job.tests = String::new();
    job.forbid.clear();
    job.build_dir = build_root.join(format!("{}_mytests", def.id));
    job.format = format;
    spawn(job)
}

/// Compile without running, for the editor's live check ("Lantern Language Server").
/// Returns diagnostics for the player's code (errors and warnings).
pub fn spawn_check(def: &ChallengeDef, code: String, build_root: &Path) -> Task<Vec<Diagnostic>> {
    let job = Job::new(def, code, build_root);
    let dir = build_root.join(format!("{}_check", def.id));
    start(dir.clone(), move |cancel| check(&job, &dir, cancel).unwrap_or_default())
}

fn check(job: &Job, dir: &Path, cancel: &Cancel) -> Option<Vec<Diagnostic>> {
    std::fs::create_dir_all(dir).ok()?;
    let player_lines = job.code.lines().count().max(1);
    std::fs::write(dir.join("main.rs"), assemble(&job.code, job.mode, &job.tests)).ok()?;
    let mut cmd = command(tool("rustc"));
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
    let out = run_with_timeout(&mut cmd, COMPILE_TIMEOUT, cancel, Spawn::Tool).ok()?;
    if cancel.is_cancelled() {
        return None;
    }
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
    #[cfg_attr(not(target_os = "macos"), ignore = "macOS only")]
    fn homebrew_rust_is_found_on_macos() {
        // Opened from Finder, PATH is launchd's and misses Homebrew's bin folders.
        let mac = tool_candidates("rustc", true);
        assert!(mac.contains(&PathBuf::from("/opt/homebrew/bin/rustc")));
        assert!(mac.contains(&PathBuf::from("/usr/local/bin/rustc")));
        assert_eq!(mac[0], PathBuf::from("rustc"), "PATH still wins");
        let other = tool_candidates("rustc", false);
        assert!(!other.iter().any(|p| p.starts_with("/opt/homebrew")));
    }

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
            format: false,
        };
        let dir = std::env::temp_dir().join(format!("lf_check_test_{}", std::process::id()));
        let diags = check(&job, &dir, &Cancel::default()).expect("rustc runs");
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
        let after = check(&fixed, &dir, &Cancel::default()).expect("rustc runs");
        assert!(!after.iter().any(|d| d.error), "fix didn't compile: {:?}", fixed.code);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn test_job(code: &str, dir: &Path, expected: &str) -> Job {
        Job {
            code: code.to_string(),
            mode: CheckMode::Stdout,
            tests: String::new(),
            expected_stdout: expected.to_string(),
            forbid: vec![],
            build_dir: dir.to_path_buf(),
            format: false,
        }
    }

    /// Dropping a job's task (leaving the bench) kills its program.
    #[test]
    fn dropping_a_task_kills_its_program() {
        let dir = std::env::temp_dir().join(format!("lf_cancel_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let code = "fn main() { loop { std::thread::sleep(std::time::Duration::from_millis(5)); } }\n";
        let task = spawn(test_job(code, &dir, ""));
        let exe = dir.join(format!("challenge{}", std::env::consts::EXE_SUFFIX));
        let t0 = Instant::now();
        while !(exe.exists() && !dir.join("challenge.pdb").exists() && active().iter().any(|a| a.dir == dir)) && t0.elapsed() < Duration::from_secs(60) {
            thread::sleep(Duration::from_millis(20));
        }
        thread::sleep(Duration::from_millis(300));
        assert!(task.try_recv().is_none(), "the program loops forever");
        drop(task);
        let t0 = Instant::now();
        while active().iter().any(|a| a.dir == dir) {
            assert!(t0.elapsed() < Duration::from_secs(2), "the job didn't stop");
            thread::sleep(Duration::from_millis(10));
        }
        // The program is gone, so its file can be deleted (Windows locks running programs).
        assert!(remove_if_present(&exe));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// If the last build's program is still running (and its file locked), the next run builds
    /// elsewhere instead of failing with "rustc failed".
    #[test]
    fn locked_program_builds_in_a_spare_folder() {
        let dir = std::env::temp_dir().join(format!("lf_locked_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let code = "fn main() {\n    if std::env::args().count() > 1 {\n        std::thread::sleep(std::time::Duration::from_secs(20));\n    }\n    println!(\"ok\");\n}\n";
        let job = test_job(code, &dir, "ok\n");
        assert!(matches!(run(&job), Outcome::Ran { passed: true, .. }));
        let exe = dir.join(format!("challenge{}", std::env::consts::EXE_SUFFIX));
        let mut holder = command(&exe).arg("wait").spawn().expect("start the program");
        let again = run(&job);
        let _ = holder.kill();
        let _ = holder.wait();
        assert!(matches!(again, Outcome::Ran { passed: true, .. }), "{again:#?}");
        if cfg!(windows) {
            // (Elsewhere a running program's file can be replaced, so no spare is needed.)
            let spares = std::fs::read_dir(&dir).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(SPARE_PREFIX)).count();
            assert_eq!(spares, 1, "built in a spare folder");
        }
        assert!(!dir.join("challenge.pdb").exists(), "debug databases are deleted");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn detects_rustup_without_a_default_toolchain() {
        let msg = "error: rustup could not choose a version of rustc to run, because one wasn't specified explicitly, and no default is configured.\nhelp: run 'rustup default stable' to download the latest stable release of Rust and set it as your default toolchain.";
        assert!(is_no_default_toolchain(msg));
        assert!(!is_no_default_toolchain("error: linker `cc` not found"));
    }

    #[test]
    fn formats_code_in_the_background() {
        if !has_tool("rustfmt") {
            return;
        }
        let task = spawn_format("fn main(){let x=1;println!(\"{x}\");}\n".into());
        let t0 = Instant::now();
        let out = loop {
            if let Some(out) = task.try_recv() {
                break out;
            }
            assert!(t0.elapsed() < Duration::from_secs(20));
            thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(out.as_deref(), Some("fn main() {\n    let x = 1;\n    println!(\"{x}\");\n}\n"));
        assert_eq!(rustfmt("fn main( {"), None, "code that doesn't parse is left alone");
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
