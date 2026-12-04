//! The code editor's font: any monospace font installed on the system (Fira Code, JetBrains
//! Mono, Cascadia, Consolas...) or dropped into a `fonts/` folder in the save folder.
//!
//! Fonts are discovered on a background thread. Each installed weight file (Regular, Medium,
//! Bold...) is a separate choice. Variable fonts show as a single weight: the renderer
//! draws their default instance. Ligatures aren't drawn (each character is drawn on its own,
//! which is what a code editor grid wants anyway).

use crate::i18n::n_;
use crate::save::Settings;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// One usable font file.
#[derive(Clone, Debug)]
pub struct Face {
    pub family: String,
    pub weight: u16,
    pub variable: bool,
    pub path: PathBuf,
}

/// None while scanning (the first time).
static FACES: Mutex<Option<Vec<Face>>> = Mutex::new(None);
static STARTED: std::sync::Once = std::sync::Once::new();
static RESCANNING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Code font sizes offered in settings.
pub const SIZES: std::ops::RangeInclusive<u16> = 12..=32;

/// Start looking for fonts (once). Cheap to call every frame.
pub fn start_scan() {
    STARTED.call_once(|| {
        std::thread::spawn(|| {
            let faces = scan();
            crate::log::info(&format!("found {} monospace font files: {}", faces.len(), families(&faces).join(", ")));
            *FACES.lock().unwrap_or_else(|e| e.into_inner()) = Some(faces);
        });
    });
}

/// Look again (e.g. when settings open), keeping the current list until the new one is ready,
/// so fonts added to the fonts folder show up without a restart.
pub fn rescan() {
    start_scan();
    if FACES.lock().unwrap_or_else(|e| e.into_inner()).is_none() || RESCANNING.swap(true, std::sync::atomic::Ordering::SeqCst) {
        return;
    }
    std::thread::spawn(|| {
        let faces = scan();
        *FACES.lock().unwrap_or_else(|e| e.into_inner()) = Some(faces);
        RESCANNING.store(false, std::sync::atomic::Ordering::SeqCst);
    });
}

/// The fonts found, or None while still scanning.
pub fn faces() -> Option<Vec<Face>> {
    FACES.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Font families, sorted, without duplicates.
pub fn families(faces: &[Face]) -> Vec<String> {
    let mut v: Vec<String> = faces.iter().map(|f| f.family.clone()).collect();
    v.sort_by_key(|f| f.to_lowercase());
    v.dedup();
    v
}

/// Weights available for a family, ascending.
pub fn weights(faces: &[Face], family: &str) -> Vec<u16> {
    let mut v: Vec<u16> = faces.iter().filter(|f| f.family == family).map(|f| f.weight).collect();
    v.sort();
    v.dedup();
    v
}

/// The file for a family at (or nearest to) a weight.
pub fn pick<'a>(faces: &'a [Face], family: &str, weight: u16) -> Option<&'a Face> {
    faces.iter().filter(|f| f.family == family).min_by_key(|f| (f.weight as i32 - weight as i32).abs())
}

/// "Regular", "Bold"... for a weight number.
pub fn weight_name(w: u16) -> &'static str {
    match w {
        0..=149 => n_("Thin"),
        150..=249 => n_("ExtraLight"),
        250..=349 => n_("Light"),
        350..=449 => n_("Regular"),
        450..=549 => n_("Medium"),
        550..=649 => n_("SemiBold"),
        650..=749 => n_("Bold"),
        750..=849 => n_("ExtraBold"),
        _ => n_("Black"),
    }
}

/// Folders to look in: the game's own font folder first, then the system's.
pub fn font_dirs() -> Vec<PathBuf> {
    let env = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    let mut dirs = vec![crate::save::save_dir().join("fonts")];
    if cfg!(windows) {
        dirs.push(env("WINDIR").unwrap_or_else(|| PathBuf::from(r"C:\Windows")).join("Fonts"));
        if let Some(local) = env("LOCALAPPDATA") {
            dirs.push(local.join(r"Microsoft\Windows\Fonts"));
        }
    } else if cfg!(target_os = "macos") {
        dirs.push("/Library/Fonts".into());
        dirs.push("/System/Library/Fonts".into());
        if let Some(home) = env("HOME") {
            dirs.push(home.join("Library/Fonts"));
        }
    } else {
        dirs.push("/usr/share/fonts".into());
        dirs.push("/usr/local/share/fonts".into());
        if let Some(home) = env("HOME") {
            dirs.push(home.join(".local/share/fonts"));
            dirs.push(home.join(".fonts"));
        }
        if let Some(data) = env("XDG_DATA_HOME") {
            dirs.push(data.join("fonts"));
        }
    }
    dirs
}

fn scan() -> Vec<Face> {
    let mut files = vec![];
    for d in font_dirs() {
        collect(&d, 0, &mut files);
    }
    let mut faces: Vec<Face> = files.iter().filter_map(|p| inspect(p)).collect();
    // The same font installed twice (system + user): keep the first.
    let mut seen = std::collections::HashSet::new();
    faces.retain(|f| seen.insert((f.family.clone(), f.weight)));
    faces
}

fn collect(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for e in entries.flatten() {
        let p = e.path();
        if p.is_dir() {
            if depth < 4 {
                collect(&p, depth + 1, out);
            }
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("ttf") || x.eq_ignore_ascii_case("otf")) {
            out.push(p);
        }
    }
}

/// Read a font file's family and weight; None unless it's an upright monospace font.
fn inspect(path: &Path) -> Option<Face> {
    // Skip huge files (CJK fonts are rarely monospace and slow to read).
    if std::fs::metadata(path).ok()?.len() > 25 * 1024 * 1024 {
        return None;
    }
    let data = std::fs::read(path).ok()?;
    let face = ttf_parser::Face::parse(&data, 0).ok()?;
    if face.is_italic() || face.is_oblique() {
        return None;
    }
    // Some monospace fonts don't set the flag: also compare a narrow and a wide glyph.
    let adv = |c: char| face.glyph_index(c).and_then(|g| face.glyph_hor_advance(g));
    let mono = face.is_monospaced() || matches!((adv('i'), adv('M'), adv('.')), (Some(a), Some(b), Some(c)) if a == b && b == c);
    if !mono || adv('a').is_none() || adv('{').is_none() {
        return None;
    }
    let name = |id: u16| {
        face.names()
            .into_iter()
            .filter(|n| n.name_id == id && n.is_unicode())
            .find_map(|n| n.to_string())
            .filter(|s| !s.trim().is_empty())
    };
    let family = name(ttf_parser::name_id::TYPOGRAPHIC_FAMILY).or_else(|| name(ttf_parser::name_id::FAMILY))?;
    let family: String = family.chars().filter(|c| c.is_ascii() && !c.is_ascii_control()).collect();
    if family.trim().is_empty() {
        return None;
    }
    Some(Face { family: family.trim().to_string(), weight: face.weight().to_number(), variable: face.is_variable(), path: path.to_path_buf() })
}

/// What's currently applied to the editor, to notice when the settings change.
static APPLIED: Mutex<Option<(String, u16, u16)>> = Mutex::new(None);

/// Load the font chosen in settings into the UI (once the scan is done; no-op if unchanged).
pub fn apply(settings: &Settings) {
    let want = (settings.code_font.clone(), settings.code_font_weight, settings.code_font_size);
    if APPLIED.lock().unwrap_or_else(|e| e.into_inner()).as_ref() == Some(&want) {
        return;
    }
    let size = settings.code_font_size.clamp(*SIZES.start(), *SIZES.end());
    if settings.code_font.is_empty() {
        crate::ui::set_code_font(None, size, None);
    } else {
        start_scan();
        let Some(faces) = faces() else {
            // Still scanning: keep the built-in font at the chosen size for now.
            crate::ui::set_code_font(None, size, None);
            return;
        };
        let font = pick(&faces, &settings.code_font, settings.code_font_weight).and_then(|f| {
            let bytes = std::fs::read(&f.path).ok()?;
            let metrics = ttf_parser::Face::parse(&bytes, 0).ok().map(|face| {
                let em = face.units_per_em() as f32;
                (face.ascender() as f32 / em, -(face.descender() as f32) / em)
            });
            match macroquad::text::load_ttf_font_from_bytes(&bytes) {
                Ok(font) => Some((font, metrics)),
                Err(e) => {
                    crate::log::warn(&format!("couldn't load font {}: {e:?}", f.path.display()));
                    None
                }
            }
        });
        if font.is_none() {
            crate::log::warn(&format!("code font '{}' not found; using the built-in font", settings.code_font));
        }
        let (font, metrics) = font.map_or((None, None), |(f, m)| (Some(f), m));
        crate::ui::set_code_font(font, size, metrics);
    }
    *APPLIED.lock().unwrap_or_else(|e| e.into_inner()) = Some(want);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weight_names_and_picking() {
        assert_eq!(weight_name(400), "Regular");
        assert_eq!(weight_name(700), "Bold");
        let f = |w| Face { family: "Mono".into(), weight: w, variable: false, path: PathBuf::new() };
        let faces = vec![f(300), f(400), f(700)];
        assert_eq!(pick(&faces, "Mono", 600).unwrap().weight, 700);
        assert_eq!(pick(&faces, "Mono", 450).unwrap().weight, 400);
        assert_eq!(weights(&faces, "Mono"), vec![300, 400, 700]);
        assert!(pick(&faces, "Other", 400).is_none());
    }

    #[test]
    fn scan_finds_monospace_fonts_only() {
        // Every machine this runs on has at least one monospace system font (Consolas,
        // Menlo, DejaVu Sans Mono...), but CI containers may not: only check what's found.
        for f in scan() {
            assert!(!f.family.is_empty());
            assert!(f.weight > 0);
        }
    }
}
