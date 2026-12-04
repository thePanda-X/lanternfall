//! Languages: which one the player reads, and the interface strings for it.
//!
//! English is the source language. Translations live in `content/lang/<code>/`:
//! - `ui.toml`: interface strings (`[ui]`, keyed by the English text) and speaker names that
//!   aren't NPCs (`[speakers]`).
//! - the same file layout as `content/`, with only the text fields translated (see
//!   `content.rs`, which merges them over the English files).
//!
//! Code wraps every player-visible string in `tr("English")` (or `trf` for strings with
//! `{placeholders}`). A test checks each language translates exactly the strings the code uses.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lang {
    En,
    Es,
    PtBr,
}

impl Lang {
    pub const ALL: [Lang; 3] = [Lang::En, Lang::Es, Lang::PtBr];

    /// The setting / folder name (`content/lang/<code>`).
    pub fn code(self) -> &'static str {
        match self {
            Lang::En => "en",
            Lang::Es => "es",
            Lang::PtBr => "pt-BR",
        }
    }

    /// The language's own name, as shown in the language picker.
    pub fn native_name(self) -> &'static str {
        match self {
            Lang::En => "English",
            Lang::Es => "Español",
            Lang::PtBr => "Português (Brasil)",
        }
    }

    pub fn from_code(code: &str) -> Option<Lang> {
        Lang::ALL.into_iter().find(|l| l.code().eq_ignore_ascii_case(code))
    }

    /// The best match for a system locale such as "es-ES", "pt_BR" or "en-US".
    /// Any Spanish gets Spanish and any Portuguese gets Brazilian Portuguese.
    pub fn from_locale(locale: &str) -> Lang {
        let primary = locale.split(['-', '_', '.']).next().unwrap_or("").to_ascii_lowercase();
        match primary.as_str() {
            "es" => Lang::Es,
            "pt" => Lang::PtBr,
            _ => Lang::En,
        }
    }

    /// The operating system's language.
    pub fn system() -> Lang {
        sys_locale::get_locale().map(|l| Lang::from_locale(&l)).unwrap_or(Lang::En)
    }

    fn index(self) -> u8 {
        Lang::ALL.iter().position(|l| *l == self).unwrap_or(0) as u8
    }

    /// The next language in the picker (wrapping around).
    pub fn cycle(self, delta: i32) -> Lang {
        let n = Lang::ALL.len() as i32;
        Lang::ALL[(self.index() as i32 + delta).rem_euclid(n) as usize]
    }
}

static CURRENT: AtomicU8 = AtomicU8::new(0);

/// Interface strings for the current language: English -> translation (leaked, so `tr` can
/// hand out `&'static str`; a language switch leaks one small table).
static TABLE: Mutex<Option<HashMap<String, &'static str>>> = Mutex::new(None);

pub fn current() -> Lang {
    Lang::ALL[CURRENT.load(Ordering::Relaxed) as usize]
}

/// Switch the interface language, loading its strings from `content_root/lang/<code>/ui.toml`.
pub fn set(lang: Lang, content_root: &Path) {
    let table = match load_ui(lang, content_root) {
        Ok(t) => t,
        Err(e) => {
            crate::log::error(&format!("interface strings for {} failed to load: {e}", lang.code()));
            UiFile::default()
        }
    };
    let leaked: HashMap<String, &'static str> =
        table.ui.into_iter().map(|(k, v)| (k, &*Box::leak(crate::ui::sanitize(&v).into_boxed_str()))).collect();
    *TABLE.lock().unwrap_or_else(|e| e.into_inner()) = Some(leaked);
    CURRENT.store(lang.index(), Ordering::Relaxed);
}

#[derive(serde::Deserialize, Default)]
pub struct UiFile {
    #[serde(default)]
    pub ui: HashMap<String, String>,
    /// Dialogue speakers that aren't island NPCs (e.g. "You"): English -> translation.
    #[serde(default)]
    pub speakers: HashMap<String, String>,
}

pub fn load_ui(lang: Lang, content_root: &Path) -> Result<UiFile, String> {
    if lang == Lang::En {
        return Ok(UiFile::default());
    }
    let path = content_root.join("lang").join(lang.code()).join("ui.toml");
    let raw = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&raw.replace("\r\n", "\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// The current language's version of an interface string (the English text if untranslated).
pub fn tr(english: &'static str) -> &'static str {
    let table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
    table.as_ref().and_then(|t| t.get(english).copied()).unwrap_or(english)
}

/// Marks a string for translation where `tr` can't run (constants); translate it with `tr`
/// where it's shown. The translation test finds these too.
pub const fn n_(english: &'static str) -> &'static str {
    english
}

/// `tr` for a string with `{name}` placeholders, filled from `args`.
pub fn trf(english: &'static str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    fill(tr(english), args)
}

/// Replace each `{name}` in `template` with its value from `args`.
pub fn fill(template: &str, args: &[(&str, &dyn std::fmt::Display)]) -> String {
    let mut out = template.to_string();
    for (name, value) in args {
        out = out.replace(&format!("{{{name}}}"), &value.to_string());
    }
    out
}

/// The `{placeholders}` in a string, sorted.
#[cfg(test)]
pub fn placeholders(s: &str) -> Vec<String> {
    let mut v = Vec::new();
    let mut rest = s;
    while let Some(start) = rest.find('{') {
        let after = &rest[start + 1..];
        match after.find('}') {
            Some(end) if after[..end].chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && end > 0 => {
                v.push(after[..end].to_string());
                rest = &after[end + 1..];
            }
            _ => rest = after,
        }
    }
    v.sort();
    v
}

/// Remember the content folder so the language can be switched from anywhere.
static ROOT: OnceLock<std::path::PathBuf> = OnceLock::new();

pub fn set_root(root: &Path) {
    let _ = ROOT.set(root.to_path_buf());
}

pub fn root() -> Option<&'static Path> {
    ROOT.get().map(|p| p.as_path())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_map_to_languages() {
        assert_eq!(Lang::from_locale("es-ES"), Lang::Es);
        assert_eq!(Lang::from_locale("es_MX.UTF-8"), Lang::Es);
        assert_eq!(Lang::from_locale("pt-PT"), Lang::PtBr);
        assert_eq!(Lang::from_locale("pt_BR"), Lang::PtBr);
        assert_eq!(Lang::from_locale("en-GB"), Lang::En);
        assert_eq!(Lang::from_locale("fr-FR"), Lang::En);
        assert_eq!(Lang::En.cycle(-1), Lang::PtBr);
        assert_eq!(Lang::PtBr.cycle(1), Lang::En);
    }

    #[test]
    fn placeholders_are_found_and_filled() {
        assert_eq!(placeholders("Next stop: {name}. {n} left, {{x}}"), vec!["n", "name", "x"]);
        assert_eq!(fill("{a} and {b}", &[("a", &1), ("b", &"two")]), "1 and two");
    }

    /// Every `tr(...)`/`trf(...)`/`n_(...)` string literal in the code, unescaped. The literal
    /// may start on a later line than the call (`trf(\n    "...",`) and may be a raw string
    /// (`r"..."`, `r#"..."#`).
    fn used_strings() -> Vec<String> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = vec![];
        let mut dirs = vec![src];
        while let Some(d) = dirs.pop() {
            for e in std::fs::read_dir(d).unwrap().flatten() {
                let p = e.path();
                if p.is_dir() {
                    dirs.push(p);
                } else if p.extension().is_some_and(|x| x == "rs") && !p.ends_with("i18n.rs") {
                    files.push(p);
                }
            }
        }
        let mut out = vec![];
        for f in files {
            // rustc reads CRLF in a literal as LF.
            let text = std::fs::read_to_string(&f).unwrap().replace("\r\n", "\n");
            for marker in ["tr(", "trf(", "n_("] {
                let mut rest = text.as_str();
                while let Some(i) = rest.find(marker) {
                    // Skip identifiers that merely end in "tr" (e.g. `attr(`).
                    let before = rest[..i].chars().last();
                    rest = &rest[i + marker.len()..];
                    if before.is_some_and(|c| c.is_alphanumeric() || c == '_') {
                        continue;
                    }
                    let arg = rest.trim_start();
                    if let Some((lit, len)) = string_literal(arg) {
                        out.push(lit);
                        rest = &arg[len..];
                    }
                }
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// The string literal at the start of `s` (plain or raw), unescaped, and its length in
    /// the source. None if `s` doesn't start with one (e.g. `tr(name)`).
    fn string_literal(s: &str) -> Option<(String, usize)> {
        if let Some(raw) = s.strip_prefix('r') {
            let hashes = raw.chars().take_while(|c| *c == '#').count();
            let body = raw[hashes..].strip_prefix('"')?;
            let close = format!("\"{}", "#".repeat(hashes));
            let end = body.find(&close)?;
            return Some((body[..end].to_string(), 1 + hashes + 1 + end + close.len()));
        }
        let body = s.strip_prefix('"')?;
        let mut out = String::new();
        let mut chars = body.char_indices().peekable();
        while let Some((i, c)) = chars.next() {
            match c {
                '"' => return Some((out, 1 + i + 1)),
                '\\' => match chars.next()?.1 {
                    'n' => out.push('\n'),
                    't' => out.push('\t'),
                    'r' => out.push('\r'),
                    '0' => out.push('\0'),
                    // Line continuation: skip the newline and the next line's indentation.
                    '\n' => {
                        while chars.peek().is_some_and(|(_, c)| c.is_whitespace()) {
                            chars.next();
                        }
                    }
                    other => out.push(other),
                },
                c => out.push(c),
            }
        }
        None
    }

    #[test]
    fn finds_strings_split_over_lines_and_raw() {
        assert_eq!(string_literal("\"a\\\n     b\\n\" rest"), Some(("ab\n".to_string(), 13)));
        assert_eq!(string_literal("r#\"say \"hi\"\"# x"), Some(("say \"hi\"".to_string(), 13)));
        assert_eq!(string_literal("name)"), None);
    }

    /// Each language translates exactly the interface strings the code uses, keeping every
    /// `{placeholder}`, and names a translation for each non-NPC speaker.
    #[test]
    fn ui_strings_are_translated() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("content");
        let used = used_strings();
        assert!(used.len() > 50, "found only {} tr() strings", used.len());
        let mut problems = vec![];
        for lang in Lang::ALL.into_iter().filter(|l| *l != Lang::En) {
            let file = load_ui(lang, &root).unwrap();
            for s in &used {
                match file.ui.get(s) {
                    None => problems.push(format!("[{}] missing: {s:?}", lang.code())),
                    Some(t) if placeholders(t) != placeholders(s) => {
                        problems.push(format!("[{}] placeholders differ: {s:?} -> {t:?}", lang.code()))
                    }
                    Some(t) if t.trim().is_empty() => problems.push(format!("[{}] empty: {s:?}", lang.code())),
                    _ => {}
                }
            }
            for k in file.ui.keys() {
                if !used.contains(k) {
                    problems.push(format!("[{}] unused (not in any tr()): {k:?}", lang.code()));
                }
            }
        }
        assert!(problems.is_empty(), "{} problems:\n{}", problems.len(), problems.join("\n"));
    }
}
