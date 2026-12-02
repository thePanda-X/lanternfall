//! A small log file for bug reports: `lanternfall.log` in the save folder (the previous run's
//! log is kept as `lanternfall.prev.log`). Panics are written here too, with a backtrace.

use std::io::Write;
use std::sync::Mutex;

static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);
/// Lines logged before the file was open (e.g. while finding the save folder).
static EARLY: Mutex<Vec<String>> = Mutex::new(Vec::new());

/// Where the current log lives.
pub fn path() -> std::path::PathBuf {
    crate::save::save_dir().join("lanternfall.log")
}

/// Open the log (rotating the old one) and install the panic hook. Call once at startup.
pub fn init() {
    let p = path();
    if let Some(dir) = p.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    let _ = std::fs::rename(&p, p.with_file_name("lanternfall.prev.log"));
    if let Ok(mut f) = std::fs::File::create(&p) {
        for line in EARLY.lock().unwrap_or_else(|e| e.into_inner()).drain(..) {
            let _ = f.write_all(line.as_bytes());
        }
        *FILE.lock().unwrap_or_else(|e| e.into_inner()) = Some(f);
    }
    info(&format!(
        "Lanternfall {} on {} {} - saves in {}",
        env!("CARGO_PKG_VERSION"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        crate::save::save_dir().display()
    ));
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let bt = std::backtrace::Backtrace::force_capture();
        write("PANIC", &format!("{info}\n{bt}"));
        default(info);
    }));
}

fn write(level: &str, msg: &str) {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    let line = format!("[{:02}:{:02}:{:02} UTC] {level:5} {msg}\n", secs / 3600 % 24, secs / 60 % 60, secs % 60);
    if cfg!(debug_assertions) || level != "INFO" {
        eprint!("{line}");
    }
    if let Ok(mut guard) = FILE.lock() {
        match guard.as_mut() {
            Some(f) => {
                let _ = f.write_all(line.as_bytes());
                let _ = f.flush();
            }
            None => EARLY.lock().unwrap_or_else(|e| e.into_inner()).push(line),
        }
    }
}

pub fn info(msg: &str) {
    write("INFO", msg);
}

pub fn warn(msg: &str) {
    write("WARN", msg);
}

pub fn error(msg: &str) {
    write("ERROR", msg);
}
