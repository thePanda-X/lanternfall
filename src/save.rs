//! Save data: up to `SLOTS` save slots (`slot1/`, `slot2/`, ...), each holding a progress JSON
//! plus one `.rs` file per challenge with the player's code. Settings, fonts and the log are
//! shared by all slots.
//!
//! Saves live in the per-user data folder (`%APPDATA%\Lanternfall`, `~/Library/Application
//! Support/Lanternfall`, `$XDG_DATA_HOME/lanternfall`), not next to the game, so installed
//! copies can write them and they survive updates. `LF_SAVE_DIR` overrides the location; a
//! `portable.txt` file next to the executable keeps saves in a `save/` folder beside it.
//!
//! Compiled challenges are a cache, kept in the per-user cache folder (`%LOCALAPPDATA%\
//! Lanternfall\build`, `~/Library/Caches/Lanternfall/build`, `$XDG_CACHE_HOME/lanternfall/build`)
//! so they don't roam with a Windows profile, and pruned at startup (`clean_build_cache`).
//!
//! Newer versions of the game may add fields: unknown fields are kept when saving, so playing an
//! older version doesn't erase them.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Version of the progress.json format. Bump it and extend `migrate` when the format changes.
pub const SAVE_VERSION: u32 = 1;

/// How many save slots the player can have.
pub const SLOTS: usize = 3;

/// The slot being played (1-based). Progress and code paths follow it.
static SLOT: AtomicUsize = AtomicUsize::new(1);

pub fn slot() -> usize {
    SLOT.load(Ordering::Relaxed)
}

pub fn set_slot(n: usize) {
    SLOT.store(n.clamp(1, SLOTS), Ordering::Relaxed);
}

fn slot_dir(n: usize) -> PathBuf {
    save_dir().join(format!("slot{n}"))
}

/// What the slot picker shows about a save.
pub struct SlotSummary {
    pub island: String,
    pub completed: usize,
    /// Seconds since the save was last written.
    pub age_secs: Option<u64>,
    /// The file exists but couldn't be read (it's set aside when loaded).
    pub broken: bool,
}

/// A summary of slot `n`, or None if it's empty.
pub fn slot_summary(n: usize) -> Option<SlotSummary> {
    let path = slot_dir(n).join("progress.json");
    let raw = std::fs::read_to_string(&path).ok()?;
    let age_secs = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).map(|d| d.as_secs());
    Some(match serde_json::from_str::<Progress>(&raw) {
        Ok(p) => SlotSummary { island: p.island, completed: p.completed.len(), age_secs, broken: false },
        Err(_) => SlotSummary { island: String::new(), completed: 0, age_secs, broken: true },
    })
}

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
    /// Fields this version doesn't know (from a newer version), kept as they were.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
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
    /// Language code (see `i18n::Lang`); "" = not chosen yet (use the system's language).
    pub language: String,
    /// Ask GitHub at startup whether a newer version is out (see `update.rs`).
    pub check_updates: bool,
    /// The coding screen shows only the code and the console (the lesson panel is hidden).
    pub editor_maximized: bool,
    /// Settings this version doesn't know (from a newer version), kept as they were.
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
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
            language: String::new(),
            check_updates: true,
            editor_maximized: false,
            extra: serde_json::Map::new(),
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
        if crate::i18n::Lang::from_code(&self.language).is_none() {
            self.language = crate::i18n::Lang::system().code().into();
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
        migrate_to_slots(&dir);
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
    if dir.join("progress.json").exists() || (1..=SLOTS).any(|n| dir.join(format!("slot{n}")).join("progress.json").exists()) {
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

/// Saves from before slots kept progress.json and code/ directly in the save folder: move them
/// into slot 1.
fn migrate_to_slots(dir: &Path) {
    let old = dir.join("progress.json");
    let slot1 = dir.join("slot1");
    if !old.exists() || slot1.join("progress.json").exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&slot1) {
        crate::log::error(&format!("couldn't create {}: {e}", slot1.display()));
        return;
    }
    if dir.join("code").exists() && !slot1.join("code").exists() {
        if let Err(e) = std::fs::rename(dir.join("code"), slot1.join("code")) {
            crate::log::error(&format!("couldn't move saved code into slot 1: {e}"));
            return;
        }
    }
    match std::fs::rename(&old, slot1.join("progress.json")) {
        Ok(()) => crate::log::info("moved the save into slot 1"),
        Err(e) => crate::log::error(&format!("couldn't move the save into slot 1: {e}")),
    }
}

/// Write a file via a temporary file and a rename, so a crash mid-write can't corrupt it. The
/// data is flushed to disk before the rename, so a power cut can't leave an empty file either.
fn write_atomic(path: &Path, data: &str) -> std::io::Result<()> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(data.as_bytes())?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    // And the rename itself (Unix keeps it in the folder's entry).
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        if let Ok(d) = std::fs::File::open(dir) {
            let _ = d.sync_all();
        }
    }
    Ok(())
}

/// Bring an older save up to the current format.
fn migrate(mut p: Progress) -> Progress {
    if p.version < 1 {
        // v0 -> v1: no field changes; v1 only added the version number itself.
        p.version = 1;
    }
    p
}

/// Where challenges are compiled. Shared by all slots; safe to delete.
pub fn build_dir() -> PathBuf {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        // A save folder chosen explicitly (LF_SAVE_DIR, portable, tests) keeps everything in it.
        let explicit = cfg!(test) || std::env::var_os("LF_SAVE_DIR").is_some() || save_dir() != user_data_dir().unwrap_or_default();
        let cache = if explicit { None } else { user_cache_dir() };
        cache.unwrap_or_else(save_dir).join("build")
    })
    .clone()
}

/// The platform's per-user cache folder for the game.
fn user_cache_dir() -> Option<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    if cfg!(windows) {
        env("LOCALAPPDATA").map(|d| d.join("Lanternfall"))
    } else if cfg!(target_os = "macos") {
        env("HOME").map(|h| h.join("Library/Caches/Lanternfall"))
    } else {
        env("XDG_CACHE_HOME").or_else(|| env("HOME").map(|h| h.join(".cache"))).map(|d| d.join("lanternfall"))
    }
}

/// Build folders not used for this long are deleted at startup.
const BUILD_MAX_AGE: std::time::Duration = std::time::Duration::from_secs(14 * 24 * 60 * 60);

/// Tidy the build cache (call once at startup, off the main thread): delete the old build folder
/// in the save folder (earlier versions kept it there, in the roaming profile on Windows) and
/// challenge build folders that haven't been used in two weeks.
pub fn clean_build_cache() {
    let build = build_dir();
    let old = save_dir().join("build");
    if old != build && old.is_dir() {
        match std::fs::remove_dir_all(&old) {
            Ok(()) => crate::log::info(&format!("removed the old build folder {}", old.display())),
            Err(e) => crate::log::warn(&format!("couldn't remove the old build folder {}: {e}", old.display())),
        }
    }
    let Ok(entries) = std::fs::read_dir(&build) else { return };
    for e in entries.flatten() {
        let stale = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age > BUILD_MAX_AGE);
        if stale && e.path().is_dir() {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

fn progress_path() -> PathBuf {
    slot_dir(slot()).join("progress.json")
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
    slot_dir(slot()).join("code").join(format!("{id}.rs"))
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

/// The language the player's saved code for a challenge was started in (its starter's
/// comments, strings and expected output). Code saved before languages existed is English.
pub fn code_lang(id: &str) -> crate::i18n::Lang {
    std::fs::read_to_string(code_path(id).with_extension("lang"))
        .ok()
        .and_then(|c| crate::i18n::Lang::from_code(c.trim()))
        .unwrap_or(crate::i18n::Lang::En)
}

/// Save the player's code, and the language it was started in.
pub fn save_code(id: &str, code: &str, lang: crate::i18n::Lang) {
    let path = code_path(id);
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    if let Err(e) = write_atomic(&path, code).and_then(|_| write_atomic(&path.with_extension("lang"), lang.code())) {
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

/// Erase slot `n`: its progress and code (settings and the build cache are shared and kept).
pub fn wipe_slot(n: usize) {
    let dir = slot_dir(n);
    let _ = std::fs::remove_file(dir.join("progress.json"));
    let _ = std::fs::remove_dir_all(dir.join("code"));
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
    fn unslotted_save_moves_into_slot_one() {
        let dir = std::env::temp_dir().join(format!("lf_slot_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        write_atomic(&dir.join("progress.json"), "{}").unwrap();
        write_atomic(&dir.join("code").join("a.rs"), "fn main() {}").unwrap();
        migrate_to_slots(&dir);
        assert!(!dir.join("progress.json").exists());
        assert!(dir.join("slot1").join("progress.json").exists());
        assert!(dir.join("slot1").join("code").join("a.rs").exists());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn slot_is_clamped() {
        set_slot(9);
        assert_eq!(slot(), SLOTS);
        set_slot(0);
        assert_eq!(slot(), 1);
    }

    /// A save from a newer version keeps the fields this version doesn't know.
    #[test]
    fn unknown_fields_survive_a_resave() {
        let newer = r#"{"version":9,"island":"a","completed":[],"seen":[],"hints":{},"pets":["crab"],"settings":{"vim":true,"theme":"dusk"}}"#;
        let p: Progress = serde_json::from_str(newer).unwrap();
        let again: serde_json::Value = serde_json::from_str(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!(again["pets"][0], "crab");
        assert_eq!(again["settings"]["theme"], "dusk");
        assert_eq!(again["settings"]["vim"], true);
        assert_eq!(again["version"], 9);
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
