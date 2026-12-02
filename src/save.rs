//! Save data: progress JSON plus one `.rs` file per challenge with the player's code.
//!
//! Saves live in the per-user data folder (`%APPDATA%\Lanternfall`, `~/Library/Application
//! Support/Lanternfall`, `$XDG_DATA_HOME/lanternfall`), not next to the game, so installed
//! copies can write them and they survive updates. `LF_SAVE_DIR` overrides the location; a
//! `portable.txt` file next to the executable keeps saves in a `save/` folder beside it.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// Version of the progress.json format. Bump it and extend `migrate` when the format changes.
pub const SAVE_VERSION: u32 = 1;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Progress {
    /// Save format version (0 = saves from before versioning).
    #[serde(default)]
    pub version: u32,
    pub island: String,
    pub completed: BTreeSet<String>,
    /// One-shot story beats already shown (island intros etc.).
    pub seen: BTreeSet<String>,
    /// Number of hints revealed per challenge.
    pub hints: BTreeMap<String, usize>,
    #[serde(default)]
    pub settings: Settings,
}

/// Player preferences (editor, audio, gameplay). Kept across new games.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Settings {
    /// Vim keybindings.
    pub vim: bool,
    /// Unlocked editor upgrades the player switched off.
    pub disabled: BTreeSet<String>,
    pub master_volume: f32,
    pub music_volume: f32,
    pub ambience_volume: f32,
    pub sfx_volume: f32,
    pub voice_volume: f32,
    /// Soft clicks while typing in the editor.
    pub typing_sounds: bool,
    /// Dialogue speed: 0 slow, 1 normal, 2 fast, 3 instant.
    pub text_speed: u8,
    /// Vim leader key (a single character; " " = Space).
    pub vim_leader: String,
    /// Vim mappings the player changed: action id -> key sequence (e.g. "<leader>gd").
    pub vim_keys: BTreeMap<String, String>,
    /// UI scale in percent; 0 = automatic (by window size).
    pub ui_scale: u16,
    pub fullscreen: bool,
    /// Code editor font family ("" = the built-in font), weight (100-900) and size.
    pub code_font: String,
    pub code_font_weight: u16,
    pub code_font_size: u16,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            vim: false,
            disabled: BTreeSet::new(),
            master_volume: 0.8,
            music_volume: 0.6,
            ambience_volume: 0.75,
            sfx_volume: 0.8,
            voice_volume: 0.8,
            typing_sounds: true,
            text_speed: 1,
            vim_leader: " ".into(),
            vim_keys: BTreeMap::new(),
            ui_scale: 0,
            fullscreen: false,
            code_font: String::new(),
            code_font_weight: 400,
            code_font_size: 20,
        }
    }
}

impl Settings {
    /// Bring hand-edited or out-of-range values back into range.
    pub fn sanitize(&mut self) {
        for v in [&mut self.master_volume, &mut self.music_volume, &mut self.ambience_volume, &mut self.sfx_volume, &mut self.voice_volume] {
            *v = if v.is_finite() { v.clamp(0.0, 1.0) } else { 0.8 };
        }
        self.text_speed = self.text_speed.min(3);
        if ![0, 75, 100, 125, 150, 175, 200].contains(&self.ui_scale) {
            self.ui_scale = 0;
        }
        self.code_font_size = self.code_font_size.clamp(12, 32);
        self.code_font_weight = self.code_font_weight.clamp(100, 900);
        if self.vim_leader.chars().count() != 1 {
            self.vim_leader = " ".into();
        }
    }

    /// Typewriter speed in characters per second.
    pub fn chars_per_sec(&self) -> f32 {
        match self.text_speed {
            0 => 35.0,
            1 => 70.0,
            2 => 140.0,
            _ => 100_000.0,
        }
    }
}

pub fn save_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        let dir = resolve_save_dir();
        migrate_legacy(&dir);
        dir
    })
    .clone()
}

fn resolve_save_dir() -> PathBuf {
    if let Some(d) = std::env::var_os("LF_SAVE_DIR") {
        return PathBuf::from(d);
    }
    if cfg!(test) {
        // Unit tests never touch the player's real save.
        return std::env::temp_dir().join("lanternfall-test-save");
    }
    let exe_dir = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf));
    if let Some(dir) = &exe_dir {
        if dir.join("portable.txt").exists() {
            return dir.join("save");
        }
    }
    user_data_dir().unwrap_or_else(|| PathBuf::from("save"))
}

/// The platform's per-user data folder for the game.
fn user_data_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("APPDATA").map(|d| d.join("Lanternfall"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Application Support/Lanternfall"))
    } else {
        env("XDG_DATA_HOME").or_else(|| env("HOME").map(|h| h.join(".local/share"))).map(|d| d.join("lanternfall"))
    }
}

/// Earlier builds saved to `./save` (relative to where the game was started). Copy such a save
/// into the new location once, if the new location has no save yet. The old folder is left alone.
fn migrate_legacy(dir: &Path) {
    // Only once per save folder, and never into a folder chosen explicitly (LF_SAVE_DIR).
    let marker = dir.join("migration-checked");
    if std::env::var_os("LF_SAVE_DIR").is_some() || marker.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(dir);
    let _ = std::fs::write(&marker, "Old ./save folders were checked for a save to copy here.
");
    if dir.join("progress.json").exists() {
        return;
    }
    let mut olds = vec![PathBuf::from("save")];
    if let Some(exe_dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(Path::to_path_buf)) {
        olds.push(exe_dir.join("save"));
    }
    for old in olds {
        let same = old.canonicalize().ok().zip(dir.canonicalize().ok()).is_some_and(|(a, b)| a == b);
        if same || !old.join("progress.json").exists() {
            continue;
        }
        let _ = std::fs::create_dir_all(dir.join("code"));
        let _ = std::fs::copy(old.join("progress.json"), dir.join("progress.json"));
        if let Ok(entries) = std::fs::read_dir(old.join("code")) {
            for e in entries.flatten() {
                let _ = std::fs::copy(e.path(), dir.join("code").join(e.file_name()));
            }
        }
        crate::log::info(&format!("copied the old save from {} to {}", old.display(), dir.display()));
        return;
    }
}

/// Write a file via a temporary file and a rename, so a crash mid-write can't corrupt it.
fn write_atomic(path: &Path, data: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)
}

/// Bring an older save up to the current format.
fn migrate(mut p: Progress) -> Progress {
    if p.version < 1 {
        // v0 -> v1: no field changes; v1 only added the version number itself.
        p.version = 1;
    }
    p
}

pub fn build_dir() -> PathBuf {
    save_dir().join("build")
}

fn progress_path() -> PathBuf {
    save_dir().join("progress.json")
}

/// Settings also live in their own file, so changes made before a game is started or
/// continued (e.g. on the title screen) are kept without creating a save.
fn settings_path() -> PathBuf {
    save_dir().join("settings.json")
}

static BROKEN: std::sync::Mutex<Option<PathBuf>> = std::sync::Mutex::new(None);

/// If the save couldn't be read this session: where the unreadable file was moved.
pub fn broken_save() -> Option<PathBuf> {
    BROKEN.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn code_path(id: &str) -> PathBuf {
    save_dir().join("code").join(format!("{id}.rs"))
}

impl Progress {
    pub fn exists() -> bool {
        progress_path().exists()
    }

    pub fn load() -> Option<Progress> {
        let path = progress_path();
        let raw = std::fs::read_to_string(&path).ok()?;
        match serde_json::from_str::<Progress>(&raw) {
            Ok(mut p) => {
                if p.version > SAVE_VERSION {
                    crate::log::warn(&format!("save is from a newer version ({}); loading what we understand", p.version));
                }
                p.settings.sanitize();
                Some(migrate(p))
            }
            Err(e) => {
                // Keep the unreadable file instead of overwriting it on the next save.
                let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
                let backup = path.with_file_name(format!("progress.broken-{stamp}.json"));
                let _ = std::fs::rename(&path, &backup);
                crate::log::error(&format!("couldn't read the save ({e}); moved it to {}", backup.display()));
                *BROKEN.lock().unwrap_or_else(|e| e.into_inner()) = Some(backup);
                None
            }
        }
    }

    pub fn save(&self) {
        save_settings(&self.settings);
        let mut p = self.clone();
        p.version = p.version.max(SAVE_VERSION);
        match serde_json::to_string_pretty(&p) {
            Ok(json) => {
                if let Err(e) = write_atomic(&progress_path(), &json) {
                    crate::log::error(&format!("couldn't save progress: {e}"));
                }
            }
            Err(e) => crate::log::error(&format!("couldn't encode progress: {e}")),
        }
    }

    pub fn is_done(&self, id: &str) -> bool {
        self.completed.contains(id)
    }
}

pub fn load_code(id: &str) -> Option<String> {
    std::fs::read_to_string(code_path(id)).ok()
}

pub fn save_code(id: &str, code: &str) {
    let path = code_path(id);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = write_atomic(&path, code) {
        crate::log::error(&format!("couldn't save code for {id}: {e}"));
    }
}

/// Load the player's settings: settings.json, or those inside an older progress.json.
pub fn load_settings() -> Settings {
    let from_file = std::fs::read_to_string(settings_path()).ok().and_then(|raw| serde_json::from_str::<Settings>(&raw).ok());
    let mut s = from_file
        .or_else(|| {
            std::fs::read_to_string(progress_path()).ok().and_then(|raw| serde_json::from_str::<Progress>(&raw).ok()).map(|p| p.settings)
        })
        .unwrap_or_default();
    s.sanitize();
    s
}

/// Save just the settings (works before any game is started).
pub fn save_settings(s: &Settings) {
    match serde_json::to_string_pretty(s) {
        Ok(json) => {
            if let Err(e) = write_atomic(&settings_path(), &json) {
                crate::log::error(&format!("couldn't save settings: {e}"));
            }
        }
        Err(e) => crate::log::error(&format!("couldn't encode settings: {e}")),
    }
}

/// Wipe progress and code for a new game (keeps the build cache folder).
pub fn wipe() {
    let _ = std::fs::remove_file(progress_path());
    let _ = std::fs::remove_dir_all(save_dir().join("code"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_saves_load_and_migrate() {
        let v0 = r#"{"island":"wreck_shore","completed":["a"],"seen":[],"hints":{}}"#;
        let p: Progress = serde_json::from_str(v0).unwrap();
        assert_eq!(p.version, 0);
        assert_eq!(p.settings.ui_scale, 0, "missing settings use defaults");
        let p = migrate(p);
        assert_eq!(p.version, SAVE_VERSION);
        assert!(p.is_done("a"));
    }

    #[test]
    fn sanitize_fixes_out_of_range_settings() {
        let mut s = Settings { text_speed: 9, ui_scale: 133, code_font_size: 99, master_volume: 7.0, vim_leader: "ab".into(), ..Default::default() };
        s.sanitize();
        assert_eq!((s.text_speed, s.ui_scale, s.code_font_size, s.master_volume), (3, 0, 32, 1.0));
        assert_eq!(s.vim_leader, " ");
    }

    #[test]
    fn atomic_write_replaces_file() {
        let dir = std::env::temp_dir().join(format!("lf_save_test_{}", std::process::id()));
        let f = dir.join("x.json");
        write_atomic(&f, "one").unwrap();
        write_atomic(&f, "two").unwrap();
        assert_eq!(std::fs::read_to_string(&f).unwrap(), "two");
        assert!(!f.with_extension("tmp").exists());
        let _ = std::fs::remove_dir_all(dir);
    }
}
