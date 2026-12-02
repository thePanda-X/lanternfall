//! Save data: progress JSON plus one `.rs` file per challenge with the player's code.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Progress {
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
        }
    }
}

impl Settings {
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
    std::env::var_os("LF_SAVE_DIR").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("save"))
}

pub fn build_dir() -> PathBuf {
    save_dir().join("build")
}

fn progress_path() -> PathBuf {
    save_dir().join("progress.json")
}

fn code_path(id: &str) -> PathBuf {
    save_dir().join("code").join(format!("{id}.rs"))
}

impl Progress {
    pub fn exists() -> bool {
        progress_path().exists()
    }

    pub fn load() -> Option<Progress> {
        let raw = std::fs::read_to_string(progress_path()).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save(&self) {
        let _ = std::fs::create_dir_all(save_dir());
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(progress_path(), json);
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
    let _ = std::fs::write(path, code);
}

/// Wipe progress and code for a new game (keeps the build cache folder).
pub fn wipe() {
    let _ = std::fs::remove_file(progress_path());
    let _ = std::fs::remove_dir_all(save_dir().join("code"));
}
