//! Sound: WAV/OGG files from `assets/audio/` loaded at startup (same pattern as the art in
//! `assets.rs`). Every sound is optional; playing a missing one is silent, so audio can be
//! replaced one file at a time without rebuilding. The format contract is `audio/SOUND.md`.
//!
//! - `name.wav` is a sound; `name_0.wav`, `name_1.wav`, ... are random variants of `name`.
//! - `name.json` (optional): `{ "gain": 0.8 }`.
//! - The prefix picks the volume slider: `music_`, `amb_`, `voice_`, everything else = effects.

use crate::save::Settings;
use macroquad::audio::{PlaySoundParams, Sound, load_sound_from_bytes, play_sound, set_sound_volume, stop_sound};
use macroquad::rand::gen_range;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Category {
    Effects,
    Voice,
    Music,
    Ambience,
}

impl Category {
    fn of(name: &str) -> Category {
        if name.starts_with("music_") {
            Category::Music
        } else if name.starts_with("amb_") {
            Category::Ambience
        } else if name.starts_with("voice_") {
            Category::Voice
        } else {
            Category::Effects
        }
    }
}

struct Group {
    variants: Vec<Sound>,
    gain: f32,
    category: Category,
    last: usize,
}

/// A looping track and its fade level (0..1).
struct Loop {
    name: String,
    level: f32,
    target: f32,
    /// Music is ducked under dialogue (ambience isn't), also while fading out.
    ducks: bool,
}

#[derive(Default)]
struct Audio {
    groups: HashMap<String, Group>,
    settings: Settings,
    music: Option<Loop>,
    ambience: Option<Loop>,
    /// Loops fading out before they stop.
    fading: Vec<Loop>,
    /// Music level multiplier (ducked while someone is talking).
    duck: f32,
    duck_target: f32,
    last_type_click: f64,
}

/// Seconds for a full fade in/out of a loop.
const FADE_TIME: f32 = 0.6;

thread_local! {
    static AUDIO: RefCell<Audio> = RefCell::new(Audio::default());
}

/// The audio folder: next to the executable first, then the working directory, then (debug
/// builds, `cargo run`) the crate root. A folder counts only if it has the game's sounds.
fn find_root() -> Option<PathBuf> {
    let mut candidates = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets/audio"));
        }
    }
    candidates.push(PathBuf::from("assets/audio"));
    #[cfg(debug_assertions)]
    candidates.push(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/audio"));
    candidates.into_iter().find(|p| p.join("sfx_run.wav").is_file())
}

/// Check a file before handing it to the decoder (which panics on bad input).
fn validate(bytes: &[u8]) -> Result<(), String> {
    if bytes.starts_with(b"OggS") {
        return Ok(());
    }
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("not a WAV or OGG file".into());
    }
    let mut i = 12;
    let mut fmt_ok = false;
    let mut has_data = false;
    while i + 8 <= bytes.len() {
        let id = &bytes[i..i + 4];
        let size = u32::from_le_bytes([bytes[i + 4], bytes[i + 5], bytes[i + 6], bytes[i + 7]]) as usize;
        let body = &bytes[i + 8..(i + 8 + size).min(bytes.len())];
        if id == b"fmt " && body.len() >= 16 {
            let format = u16::from_le_bytes([body[0], body[1]]);
            let channels = u16::from_le_bytes([body[2], body[3]]);
            let rate = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
            let bits = u16::from_le_bytes([body[14], body[15]]);
            if format != 1 || bits != 16 {
                return Err(format!("must be 16-bit PCM (format {format}, {bits} bits)"));
            }
            if !(1..=2).contains(&channels) {
                return Err(format!("must be mono or stereo ({channels} channels)"));
            }
            if rate != 44100 {
                return Err(format!("must be 44100 Hz ({rate} Hz)"));
            }
            fmt_ok = true;
        } else if id == b"data" {
            has_data = size > 0;
        }
        i += 8 + size + (size & 1);
    }
    match (fmt_ok, has_data) {
        (true, true) => Ok(()),
        (false, _) => Err("missing fmt chunk".into()),
        _ => Err("no audio data".into()),
    }
}

/// Group name for a file stem: `step_sand_2` -> `step_sand`.
fn group_of(stem: &str) -> &str {
    match stem.rsplit_once('_') {
        Some((base, n)) if !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()) => base,
        _ => stem,
    }
}

/// Load every sound under assets/audio. Problems are logged, never fatal.
pub async fn init(settings: &Settings) {
    let mut audio = Audio { settings: settings.clone(), duck: 1.0, duck_target: 1.0, ..Default::default() };
    let Some(root) = find_root() else {
        crate::log::warn("[audio] no assets/audio folder, the game will be silent");
        AUDIO.with(|a| *a.borrow_mut() = audio);
        return;
    };
    let mut files: Vec<PathBuf> = std::fs::read_dir(&root)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    files.sort();
    for path in files {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext != "wav" && ext != "ogg" {
            continue;
        }
        let stem = path.file_stem().unwrap().to_string_lossy().to_string();
        let bytes = match std::fs::read(&path) {
            Ok(b) => b,
            Err(e) => {
                crate::log::warn(&format!("[audio] {}: {e}", path.display()));
                continue;
            }
        };
        if let Err(e) = validate(&bytes) {
            crate::log::warn(&format!("[audio] skipping {}: {e}", path.display()));
            continue;
        }
        let Ok(sound) = load_sound_from_bytes(&bytes).await else {
            crate::log::warn(&format!("[audio] couldn't decode {}", path.display()));
            continue;
        };
        let name = group_of(&stem).to_string();
        let group = audio.groups.entry(name.clone()).or_insert_with(|| {
            let gain = std::fs::read_to_string(root.join(format!("{name}.json")))
                .ok()
                .and_then(|t| serde_json::from_str::<serde_json::Value>(&t).ok())
                .and_then(|v| v["gain"].as_f64())
                .unwrap_or(1.0) as f32;
            Group { variants: vec![], gain, category: Category::of(&name), last: usize::MAX }
        });
        group.variants.push(sound);
    }
    AUDIO.with(|a| *a.borrow_mut() = audio);
}

fn volume_for(s: &Settings, c: Category) -> f32 {
    let v = match c {
        Category::Effects => s.sfx_volume,
        Category::Voice => s.voice_volume,
        Category::Music => s.music_volume,
        Category::Ambience => s.ambience_volume,
    };
    (s.master_volume * v).clamp(0.0, 1.0)
}

/// Apply new volume settings (loops pick them up on the next `update`).
pub fn set_settings(settings: &Settings) {
    AUDIO.with(|a| a.borrow_mut().settings = settings.clone());
    update(0.0);
}

/// Duck the music a little while dialogue is on screen, so voices stay clear.
pub fn set_ducked(ducked: bool) {
    AUDIO.with(|a| a.borrow_mut().duck_target = if ducked { 0.7 } else { 1.0 });
}

/// Advance fades and ducking. Call once per frame.
pub fn update(dt: f32) {
    AUDIO.with(|a| {
        let mut guard = a.borrow_mut();
        // Reborrow the RefMut as a plain &mut so the fields can be borrowed separately.
        let a = &mut *guard;
        // A negative step would make `clamp(-step, step)` panic (min > max).
        let step = dt.max(0.0) / FADE_TIME;
        let d = a.duck_target - a.duck;
        a.duck += d.clamp(-step, step);
        for l in a.music.iter_mut().chain(a.ambience.iter_mut()).chain(a.fading.iter_mut()) {
            l.level += (l.target - l.level).clamp(-step, step);
        }
        // Stop loops that finished fading out.
        let done: Vec<String> = a.fading.iter().filter(|l| l.level <= 0.0).map(|l| l.name.clone()).collect();
        for name in &done {
            if let Some(g) = a.groups.get(name) {
                for s in &g.variants {
                    stop_sound(s);
                }
            }
        }
        a.fading.retain(|l| l.level > 0.0);
        let duck = a.duck;
        let levels: Vec<(String, f32)> = a
            .music
            .iter()
            .chain(a.ambience.iter())
            .chain(a.fading.iter())
            .map(|l| (l.name.clone(), l.level * if l.ducks { duck } else { 1.0 }))
            .collect();
        for (name, level) in levels {
            if let Some(g) = a.groups.get(&name) {
                let v = volume_for(&a.settings, g.category) * g.gain * level;
                for s in &g.variants {
                    set_sound_volume(s, v);
                }
            }
        }
    });
}

/// A typing click, rate-limited so key auto-repeat doesn't machine-gun it.
pub fn type_click() {
    let now = macroquad::time::get_time();
    let ok = AUDIO.with(|a| {
        let mut a = a.borrow_mut();
        if now - a.last_type_click < 0.045 {
            return false;
        }
        a.last_type_click = now;
        true
    });
    if ok {
        play("type_click");
    }
}

/// Play a sound once (a random variant). Missing sounds are silent.
pub fn play(name: &str) {
    play_scaled(name, 1.0);
}

pub fn play_scaled(name: &str, scale: f32) {
    AUDIO.with(|a| {
        let mut a = a.borrow_mut();
        let settings = a.settings.clone();
        let Some(g) = a.groups.get_mut(name) else { return };
        if g.variants.is_empty() {
            return;
        }
        let volume = volume_for(&settings, g.category) * g.gain * scale;
        if volume <= 0.001 {
            return;
        }
        // Random variant, avoiding an immediate repeat.
        let n = g.variants.len();
        let mut i = gen_range(0, n);
        if n > 1 && i == g.last {
            i = (i + 1) % n;
        }
        g.last = i;
        play_sound(&g.variants[i], PlaySoundParams { looped: false, volume });
    });
}

/// Crossfade a loop slot to a new track (no-op if it's already playing).
fn set_loop(name: Option<&str>, slot: fn(&mut Audio) -> &mut Option<Loop>) {
    AUDIO.with(|a| {
        let mut a = a.borrow_mut();
        if slot(&mut a).as_ref().map(|l| l.name.as_str()) == name {
            return;
        }
        if let Some(mut old) = slot(&mut a).take() {
            old.target = 0.0;
            a.fading.push(old);
        }
        let Some(name) = name else { return };
        // Coming back to a track that is still fading out: pick it up where it is.
        if let Some(i) = a.fading.iter().position(|l| l.name == name) {
            let mut l = a.fading.remove(i);
            l.target = 1.0;
            *slot(&mut a) = Some(l);
            return;
        }
        let ducks = name.starts_with("music_");
        *slot(&mut a) = Some(Loop { name: name.to_string(), level: 0.0, target: 1.0, ducks });
        if let Some(s) = a.groups.get(name).and_then(|g| g.variants.first()) {
            play_sound(s, PlaySoundParams { looped: true, volume: 0.0 });
        }
    });
}

/// Switch the looping music track (no-op if it's already playing).
pub fn set_music(name: Option<&str>) {
    set_loop(name, |a| &mut a.music);
}

/// Switch the looping ambience (no-op if it's already playing).
pub fn set_ambience(name: Option<&str>) {
    set_loop(name, |a| &mut a.ambience);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn variant_names_group_together() {
        assert_eq!(group_of("step_sand_2"), "step_sand");
        assert_eq!(group_of("voice_kid_10"), "voice_kid");
        assert_eq!(group_of("music_title"), "music_title");
        assert_eq!(group_of("sfx_run"), "sfx_run");
    }

    #[test]
    fn negative_dt_does_not_panic() {
        // The wall clock stepping back gave a frame time of about -0.24s and crashed here.
        AUDIO.with(|a| {
            let mut a = a.borrow_mut();
            a.duck = 1.0;
            a.duck_target = 0.7;
            a.music = Some(Loop { name: "music_title".into(), level: 0.5, target: 1.0, ducks: true });
        });
        update(-0.2417);
        AUDIO.with(|a| {
            let a = a.borrow();
            assert_eq!(a.duck, 1.0);
            assert_eq!(a.music.as_ref().unwrap().level, 0.5);
        });
    }

    #[test]
    fn rejects_bad_files() {
        assert!(validate(b"hello").is_err());
        let mut wav = Vec::new();
        wav.extend(b"RIFF\0\0\0\0WAVEfmt ");
        wav.extend(16u32.to_le_bytes());
        wav.extend(1u16.to_le_bytes()); // PCM
        wav.extend(1u16.to_le_bytes()); // mono
        wav.extend(22050u32.to_le_bytes()); // wrong rate
        wav.extend([0u8; 6]);
        wav.extend(16u16.to_le_bytes());
        wav.extend(b"data");
        wav.extend(2u32.to_le_bytes());
        wav.extend([0u8; 2]);
        assert!(validate(&wav).unwrap_err().contains("44100"));
        wav[24..28].copy_from_slice(&44100u32.to_le_bytes());
        assert!(validate(&wav).is_ok());
    }
}
