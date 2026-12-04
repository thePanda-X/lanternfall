//! Data-driven game content: islands, NPCs, challenges, Ferrous's error advice.
//! Everything lives in `content/` as TOML so new challenges need no engine changes.

use crate::sprites::SpriteKind;
use crate::ui::sanitize;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use crate::i18n::Lang;

#[derive(Deserialize, Clone, Debug)]
pub struct Line {
    pub who: String,
    pub say: String,
    /// Optional sound played when this line appears (e.g. "sfx_gate").
    #[serde(default)]
    pub sound: Option<String>,
}

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum CheckMode {
    /// Run `main` and compare stdout with `expected_stdout`.
    Stdout,
    /// Run hidden `#[test]`s from `tests`.
    Test,
}

#[derive(Deserialize, Clone, Debug)]
pub struct Forbid {
    pub pattern: String,
    pub why: String,
    /// Only look at code: text inside string literals doesn't count (e.g. a forbidden `for `
    /// shouldn't trigger on `println!("waiting for the tide")`).
    #[serde(default)]
    pub code_only: bool,
}

#[derive(Deserialize, Clone, Debug)]
pub struct ChallengeDef {
    pub id: String,
    pub title: String,
    pub giver: String,
    pub mode: CheckMode,
    #[serde(default)]
    pub intro: Vec<Line>,
    #[serde(default)]
    pub outro: Vec<Line>,
    pub lesson: String,
    pub task: String,
    /// Concrete inputs and the results they should produce, valid and invalid alike.
    /// Shown under "Examples" in the brief; every challenge must have some.
    #[serde(default)]
    pub examples: String,
    pub starter: String,
    #[serde(default)]
    pub tests: String,
    #[serde(default)]
    pub expected_stdout: String,
    #[serde(default)]
    pub hints: Vec<String>,
    #[serde(default)]
    pub forbid: Vec<Forbid>,
    /// Reference solution; used by the content test-suite and `LF_SOLVE`.
    #[serde(default)]
    pub solution: String,
}

#[derive(Deserialize, Clone, Debug)]
pub struct NpcDef {
    pub id: String,
    pub name: String,
    pub sprite: SpriteKind,
    pub pos: [i32; 2],
    #[serde(default)]
    pub tint: Option<String>,
    #[serde(default)]
    pub idle: Vec<Line>,
    #[serde(default)]
    pub done: Vec<Line>,
    /// Special behavior, e.g. "sail".
    #[serde(default)]
    pub action: Option<String>,
    /// Only present once this challenge is solved (e.g. someone who arrives later).
    #[serde(default)]
    pub appears_after: Option<String>,
    /// Gone once this challenge is solved (e.g. the defeated Static).
    #[serde(default)]
    pub leaves_after: Option<String>,
    /// Voice for dialogue babble, e.g. "kid" -> assets/audio/voice_kid_*.wav.
    /// Defaults to the sprite's voice; "none" for silent speakers.
    #[serde(default)]
    pub voice: Option<String>,
}

impl NpcDef {
    /// The sound name of this NPC's voice, if any.
    pub fn voice_name(&self) -> Option<String> {
        let v = match self.voice.as_deref() {
            Some("none") => return None,
            Some(v) => v.to_string(),
            None => self.sprite.default_voice()?.to_string(),
        };
        Some(format!("voice_{v}"))
    }
}

#[derive(Deserialize, Clone, Debug)]
pub struct IslandDef {
    pub id: String,
    pub name: String,
    pub chapter: String,
    #[serde(default)]
    pub next: Option<String>,
    pub challenges: Vec<String>,
    pub spawn: [i32; 2],
    #[serde(default)]
    pub intro: Vec<Line>,
    #[serde(default)]
    pub complete: Vec<Line>,
    pub map: String,
    /// Gate digit ("1".."9") -> challenge id that opens it.
    #[serde(default)]
    pub gates: BTreeMap<String, String>,
    #[serde(default, rename = "npc")]
    pub npcs: Vec<NpcDef>,
    /// Sprite for the island's beacon (`L` tile). Default "beacon".
    #[serde(default)]
    pub beacon_sprite: Option<String>,
    /// Music while exploring this island. Default "music_island".
    #[serde(default)]
    pub music: Option<String>,
    /// The story's finale: after the `complete` lines, roll the ending credits.
    #[serde(default)]
    pub finale: bool,
}

#[derive(Deserialize)]
struct WorldDef {
    islands: Vec<String>,
}

pub struct Content {
    /// The language this content was loaded in.
    pub lang: Lang,
    pub islands: Vec<IslandDef>,
    pub challenges: HashMap<String, ChallengeDef>,
    /// Error code (e.g. "E0382") -> Ferrous's explanation.
    pub error_advice: HashMap<String, String>,
    /// Editor upgrades, in unlock order.
    pub upgrades: Vec<UpgradeDef>,
    /// Hover documentation: item name (e.g. "String::from", "println!") -> markdown.
    pub docs: std::rc::Rc<HashMap<String, String>>,
    /// Ending credits lines (content/credits.toml).
    pub credits: Vec<String>,
    /// Speaker names that aren't NPCs (e.g. "You"): English -> this language.
    pub speakers: HashMap<String, String>,
}

#[derive(Deserialize, Default)]
struct CreditsFile {
    lines: Vec<String>,
}

/// An editor feature the story unlocks (see content/upgrades.toml).
#[derive(Deserialize, Clone, Debug)]
pub struct UpgradeDef {
    /// Feature id used by the editor (auto_pairs, error_lens, ...).
    pub id: String,
    pub name: String,
    /// Challenge whose completion unlocks it.
    pub after: String,
    pub summary: String,
    /// Story beat played after the challenge's outro (then the "new item" card shows).
    #[serde(default)]
    pub lines: Vec<Line>,
    /// Icon sprite in assets/sprites (default `icon_<id>`).
    #[serde(default)]
    pub icon: Option<String>,
}

impl UpgradeDef {
    pub fn icon_name(&self) -> String {
        self.icon.clone().unwrap_or_else(|| format!("icon_{}", self.id))
    }
}

#[derive(Deserialize)]
struct UpgradeFile {
    upgrade: Vec<UpgradeDef>,
}

#[derive(Deserialize)]
struct DocEntry {
    doc: String,
}

#[derive(Deserialize)]
struct Advice {
    say: String,
}

impl Content {
    /// Find the content directory: next to the executable first (an unrelated `content/`
    /// folder in the directory the game was started from mustn't win), then the working dir,
    /// then (debug builds, `cargo run`) the crate root.
    pub fn find_root() -> Option<PathBuf> {
        let mut candidates = vec![];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("content"));
            }
        }
        candidates.push(PathBuf::from("content"));
        #[cfg(debug_assertions)]
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("content"));
        candidates.into_iter().find(|p| p.join("world.toml").is_file())
    }

    pub fn load(lang: Lang) -> Result<Content, String> {
        let root = Self::find_root().ok_or("Couldn't find the content/ folder.")?;
        Self::load_from(&root, lang)
    }

    /// Load the content in `lang`: the English files with that language's translations
    /// (`content/lang/<code>/`, same layout) merged over them.
    pub fn load_from(root: &Path, lang: Lang) -> Result<Content, String> {
        let l = Loader { root, lang };
        let world: WorldDef = l.read(Path::new("world.toml"))?;
        let mut islands = Vec::new();
        for id in &world.islands {
            let island: IslandDef = l.read(&Path::new("islands").join(format!("{id}.toml")))?;
            islands.push(island);
        }

        let mut challenges = HashMap::new();
        for rel in l.files("challenges") {
            let c: ChallengeDef = l.read(&rel)?;
            challenges.insert(c.id.clone(), c);
        }

        let mut advice: HashMap<String, Advice> = l.read(Path::new("ferrous_errors.toml"))?;
        // Extra advice files (one per chapter author): content/errors/*.toml
        for rel in l.files("errors") {
            advice.extend(l.read::<HashMap<String, Advice>>(&rel)?);
        }
        let error_advice = advice.into_iter().map(|(k, v)| (k, v.say)).collect();

        let upgrades = l.read::<UpgradeFile>(Path::new("upgrades.toml"))?.upgrade;
        let mut docs: HashMap<String, DocEntry> = l.read(Path::new("docs.toml"))?;
        // Extra hover docs (one file per chapter): content/docs/*.toml
        for rel in l.files("docs") {
            docs.extend(l.read::<HashMap<String, DocEntry>>(&rel)?);
        }
        let docs = std::rc::Rc::new(docs.into_iter().map(|(k, v)| (k, v.doc.trim().to_string())).collect());

        let credits = if root.join("credits.toml").exists() { l.read::<CreditsFile>(Path::new("credits.toml"))?.lines } else { vec![] };

        let speakers = crate::i18n::load_ui(lang, root)?.speakers;
        let mut content = Content { lang, islands, challenges, error_advice, upgrades, docs, credits, speakers };
        if lang != Lang::En {
            content.translate_speakers(root)?;
        }
        content.validate()?;
        Ok(content)
    }

    /// Dialogue lines name their speaker in English (translations don't repeat `who`):
    /// rename each to the speaker's translated name, so portraits and voices still match.
    fn translate_speakers(&mut self, root: &Path) -> Result<(), String> {
        let english = Content::load_from(root, Lang::En)?;
        let mut names: HashMap<String, String> = self.speakers.clone();
        for (en, tr) in english.islands.iter().zip(&self.islands) {
            for (a, b) in en.npcs.iter().zip(&tr.npcs) {
                names.insert(a.name.clone(), b.name.clone());
            }
        }
        let rename = |lines: &mut Vec<Line>| {
            for l in lines {
                if let Some(n) = names.get(&l.who) {
                    l.who = n.clone();
                }
            }
        };
        for i in &mut self.islands {
            rename(&mut i.intro);
            rename(&mut i.complete);
            for n in &mut i.npcs {
                rename(&mut n.idle);
                rename(&mut n.done);
            }
        }
        for c in self.challenges.values_mut() {
            rename(&mut c.intro);
            rename(&mut c.outro);
        }
        for u in &mut self.upgrades {
            rename(&mut u.lines);
        }
        Ok(())
    }

    /// A speaker that isn't an island NPC (e.g. "You"), in this content's language.
    pub fn speaker(&self, english: &str) -> String {
        self.speakers.get(english).cloned().unwrap_or_else(|| english.to_string())
    }

    fn validate(&self) -> Result<(), String> {
        for u in &self.upgrades {
            if !self.challenges.contains_key(&u.after) {
                return Err(format!("Upgrade '{}' unlocks after unknown challenge '{}'", u.id, u.after));
            }
            if !crate::editor::FEATURES.contains(&u.id.as_str()) {
                return Err(format!("Upgrade '{}' is not an editor feature", u.id));
            }
        }
        for island in &self.islands {
            for cid in &island.challenges {
                let c = self
                    .challenges
                    .get(cid)
                    .ok_or_else(|| format!("Island '{}' lists unknown challenge '{cid}'", island.id))?;
                if c.giver != "ferrous" && !island.npcs.iter().any(|n| n.id == c.giver) {
                    return Err(format!("Challenge '{cid}' giver '{}' is not on island '{}'", c.giver, island.id));
                }
            }
            for n in &island.npcs {
                for c in n.appears_after.iter().chain(n.leaves_after.iter()) {
                    if !self.challenges.contains_key(c) {
                        return Err(format!("NPC '{}' on '{}' refers to unknown challenge '{c}'", n.id, island.id));
                    }
                }
            }
            for (gate, cid) in &island.gates {
                if !island.challenges.contains(cid) {
                    return Err(format!("Gate {gate} on '{}' refers to '{cid}' which isn't on that island", island.id));
                }
            }
            if let Some(next) = &island.next {
                if self.island(next).is_none() {
                    return Err(format!("Island '{}' has unknown next island '{next}'", island.id));
                }
            }
        }
        Ok(())
    }

    pub fn island(&self, id: &str) -> Option<&IslandDef> {
        self.islands.iter().find(|i| i.id == id)
    }

    pub fn first_island(&self) -> &IslandDef {
        &self.islands[0]
    }

    /// Which island (and chapter) a challenge belongs to.
    pub fn island_of(&self, challenge: &str) -> Option<&IslandDef> {
        self.islands.iter().find(|i| i.challenges.iter().any(|c| c == challenge))
    }

    /// All challenges in story order.
    pub fn ordered_challenges(&self) -> Vec<&ChallengeDef> {
        self.islands.iter().flat_map(|i| i.challenges.iter()).filter_map(|c| self.challenges.get(c)).collect()
    }
}

/// `*.toml` files in a folder (sorted); empty if the folder doesn't exist.
fn toml_files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "toml")).collect())
        .unwrap_or_default();
    v.sort();
    v
}

#[cfg(test)]
fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    read_value(path)?.try_into().map_err(|e: toml::de::Error| format!("{}: {e}", path.display()))
}

fn read_value(path: &Path) -> Result<toml::Value, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Normalize punctuation so the pixel font can render everything.
    let raw = sanitize(&raw.replace("\r\n", "\n"));
    let table: toml::Table = toml::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(toml::Value::Table(table))
}

// ---------------------------------------------------------------------------
// Translations
//
// `content/lang/<code>/` mirrors `content/`. A translated file holds only text: it is merged
// over the English file key by key, and arrays (dialogue lines, hints...) element by element,
// so the two must have the same length. Only the keys in `TEXT_KEYS` can be translated;
// ids, speakers (`who`), sounds, maps, forbid patterns etc. always come from English.
// ---------------------------------------------------------------------------

/// Keys whose values are player-visible text (or code shown to the player), or lists of it.
/// A table inside a list (a dialogue line) has its own text keys.
const TEXT_KEYS: &[&str] = &[
    "title", "name", "chapter", "say", "lesson", "task", "examples", "starter", "tests", "expected_stdout", "hints",
    "why", "solution", "summary", "doc", "lines",
];

/// Text keys a translation may override but needn't: a forbid `pattern` only changes when it
/// looks for printed text that the translation changed (e.g. "don't just print the answer").
const OPTIONAL_TEXT_KEYS: &[&str] = &["pattern"];

fn is_text_key(k: &str) -> bool {
    TEXT_KEYS.contains(&k) || OPTIONAL_TEXT_KEYS.contains(&k)
}

/// The directory holding a language's translated files.
pub fn lang_dir(root: &Path, lang: Lang) -> PathBuf {
    root.join("lang").join(lang.code())
}

struct Loader<'a> {
    root: &'a Path,
    lang: Lang,
}

impl Loader<'_> {
    /// Files under `content/<dir>`, relative to the content root.
    fn files(&self, dir: &str) -> Vec<PathBuf> {
        toml_files(&self.root.join(dir)).into_iter().filter_map(|p| p.file_name().map(|f| Path::new(dir).join(f))).collect()
    }

    fn read<T: serde::de::DeserializeOwned>(&self, rel: &Path) -> Result<T, String> {
        let path = self.root.join(rel);
        let mut value = read_value(&path)?;
        if self.lang != Lang::En {
            let tpath = lang_dir(self.root, self.lang).join(rel);
            if tpath.exists() {
                let overlay = read_value(&tpath)?;
                merge(&mut value, overlay, "", false).map_err(|e| format!("{}: {e}", tpath.display()))?;
            }
        }
        value.try_into().map_err(|e: toml::de::Error| format!("{}: {e}", path.display()))
    }
}

/// Merge a translation over the English value. `text` = we're inside a translatable key.
fn merge(base: &mut toml::Value, overlay: toml::Value, at: &str, text: bool) -> Result<(), String> {
    use toml::Value;
    let here = |k: &str| if at.is_empty() { k.to_string() } else { format!("{at}.{k}") };
    match (base, overlay) {
        (Value::Table(b), Value::Table(o)) => {
            for (k, v) in o {
                let Some(slot) = b.get_mut(&k) else {
                    return Err(format!("`{}` isn't in the English file", here(&k)));
                };
                merge(slot, v, &here(&k), is_text_key(&k))?;
            }
            Ok(())
        }
        (Value::Array(b), Value::Array(o)) => {
            if b.len() != o.len() {
                return Err(format!("`{at}` has {} entries but the English has {}", o.len(), b.len()));
            }
            for (i, (slot, v)) in b.iter_mut().zip(o).enumerate() {
                merge(slot, v, &format!("{at}[{i}]"), text)?;
            }
            Ok(())
        }
        (slot @ Value::String(_), v @ Value::String(_)) if text => {
            *slot = v;
            Ok(())
        }
        (Value::String(_), Value::String(_)) => Err(format!("`{at}` can't be translated (it isn't text)")),
        _ => Err(format!("`{at}` has a different type than in English")),
    }
}

/// Translatable strings in `base` that `overlay` doesn't translate (paths), for coverage checks.
#[cfg(test)]
fn untranslated(base: &toml::Value, overlay: Option<&toml::Value>, at: &str, text: bool, out: &mut Vec<String>) {
    use toml::Value;
    match base {
        Value::Table(b) => {
            for (k, v) in b {
                let path = if at.is_empty() { k.clone() } else { format!("{at}.{k}") };
                let o = overlay.and_then(|o| o.get(k));
                untranslated(v, o, &path, TEXT_KEYS.contains(&k.as_str()), out);
            }
        }
        Value::Array(b) => {
            for (i, v) in b.iter().enumerate() {
                let o = overlay.and_then(|o| o.as_array()).and_then(|a| a.get(i));
                untranslated(v, o, &format!("{at}[{i}]"), text, out);
            }
        }
        // Empty strings and English-only blanks need no translation.
        Value::String(s) if text && overlay.is_none() && !s.trim().is_empty() => out.push(at.to_string()),
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    /// Each error code's advice lives in exactly one file (later files would silently win).
    #[test]
    fn error_advice_keys_are_unique() {
        let root = test_root();
        let mut owner: HashMap<String, String> = HashMap::new();
        let files = std::iter::once(root.join("ferrous_errors.toml")).chain(toml_files(&root.join("errors")));
        for f in files {
            let advice: HashMap<String, Advice> = read_toml(&f).unwrap();
            for k in advice.keys() {
                let name = f.file_name().unwrap().to_string_lossy().to_string();
                if let Some(prev) = owner.insert(k.clone(), name.clone()) {
                    panic!("{k} is defined in both {prev} and {name}");
                }
            }
        }
    }

    use super::*;

    #[test]
    fn content_loads_and_validates() {
        let root = test_root();
        for lang in test_langs() {
            let c = Content::load_from(&root, lang).unwrap_or_else(|e| panic!("[{}] content should load: {e}", lang.code()));
            assert!(!c.islands.is_empty());
            for ch in c.ordered_challenges() {
                assert!(!ch.solution.trim().is_empty(), "challenge {} has no reference solution", ch.id);
                assert!(!ch.examples.trim().is_empty(), "challenge {} has no examples", ch.id);
                match ch.mode {
                    CheckMode::Stdout => assert!(!ch.expected_stdout.trim().is_empty(), "{} needs expected_stdout", ch.id),
                    CheckMode::Test => assert!(!ch.tests.trim().is_empty(), "{} needs tests", ch.id),
                }
            }
        }
    }

    /// Every English content file, relative to the content root.
    fn english_files(root: &Path) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = toml_files(root).into_iter().filter_map(|p| p.file_name().map(PathBuf::from)).collect();
        for dir in ["islands", "challenges", "errors", "docs"] {
            v.extend(toml_files(&root.join(dir)).into_iter().filter_map(|p| p.file_name().map(|f| Path::new(dir).join(f))));
        }
        v
    }

    /// Each translation covers every piece of text, and has no files English doesn't.
    #[test]
    fn translations_are_complete() {
        let root = test_root();
        let mut problems = vec![];
        for lang in test_langs().into_iter().filter(|l| *l != Lang::En) {
            let dir = lang_dir(&root, lang);
            let files = english_files(&root);
            for rel in &files {
                let base = read_value(&root.join(rel)).unwrap();
                let tpath = dir.join(rel);
                let overlay = tpath.exists().then(|| read_value(&tpath).unwrap());
                let mut missing = vec![];
                untranslated(&base, overlay.as_ref(), "", false, &mut missing);
                if !missing.is_empty() {
                    let shown: Vec<_> = missing.iter().take(6).cloned().collect();
                    problems.push(format!("[{}] {}: {} untranslated ({}{})", lang.code(), rel.display(), missing.len(), shown.join(", "), if missing.len() > 6 { ", ..." } else { "" }));
                }
            }
            let mut extra = english_files(&dir);
            extra.retain(|f| f != Path::new("ui.toml") && !files.contains(f));
            for f in extra {
                problems.push(format!("[{}] {} has no English original", lang.code(), f.display()));
            }
        }
        assert!(problems.is_empty(), "{} problems:
{}", problems.len(), problems.join("
"));
    }

    /// Translated dialogue keeps working portraits and voices: every speaker has a translated
    /// name, and an NPC who appears on several islands has the same name on all of them.
    #[test]
    fn speakers_translate_consistently() {
        let root = test_root();
        let en = Content::load_from(&root, Lang::En).unwrap();
        let mut whos: Vec<String> = vec![];
        let mut add = |lines: &[Line]| whos.extend(lines.iter().map(|l| l.who.clone()));
        for i in &en.islands {
            add(&i.intro);
            add(&i.complete);
            for n in &i.npcs {
                add(&n.idle);
                add(&n.done);
            }
        }
        for c in en.challenges.values() {
            add(&c.intro);
            add(&c.outro);
        }
        for u in &en.upgrades {
            add(&u.lines);
        }
        whos.push("You".into());
        whos.sort();
        whos.dedup();
        let mut problems = vec![];
        for lang in test_langs().into_iter().filter(|l| *l != Lang::En) {
            let tr = Content::load_from(&root, lang).unwrap();
            let mut names: HashMap<String, String> = HashMap::new();
            for (a, b) in en.islands.iter().zip(&tr.islands) {
                for (x, y) in a.npcs.iter().zip(&b.npcs) {
                    if let Some(prev) = names.insert(x.name.clone(), y.name.clone()) {
                        if prev != y.name {
                            problems.push(format!("[{}] '{}' is '{prev}' on one island and '{}' on '{}'", lang.code(), x.name, y.name, a.id));
                        }
                    }
                }
            }
            for w in &whos {
                if w != "Ferrous" && !names.contains_key(w) && !tr.speakers.contains_key(w) {
                    problems.push(format!("[{}] speaker '{w}' is not an NPC: add it to [speakers] in ui.toml", lang.code()));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("
"));
    }

    /// A forbid pattern that stops players printing the answer verbatim ("I am Ferrous") must
    /// follow the translated output, or translated players could hard-code the answer.
    #[test]
    fn forbid_patterns_follow_translated_output() {
        let root = test_root();
        let en = Content::load_from(&root, Lang::En).unwrap();
        let mut problems = vec![];
        for lang in test_langs().into_iter().filter(|l| *l != Lang::En) {
            let tr = Content::load_from(&root, lang).unwrap();
            for c in en.challenges.values() {
                let t = &tr.challenges[&c.id];
                for (a, b) in c.forbid.iter().zip(&t.forbid) {
                    let text = a.pattern.trim_end_matches('"');
                    if !a.code_only && c.expected_stdout.contains(text) && !t.expected_stdout.contains(b.pattern.trim_end_matches('"')) {
                        problems.push(format!("[{}] {}: forbid pattern {:?} isn't in the translated output", lang.code(), c.id, b.pattern));
                    }
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("
"));
    }

    /// The built-in pixel font covers Latin-1; anything beyond it would draw as a box.
    #[test]
    fn all_text_is_drawable() {
        let root = test_root();
        let mut problems = vec![];
        let mut files: Vec<PathBuf> = english_files(&root).into_iter().map(|f| root.join(f)).collect();
        for lang in test_langs().into_iter().filter(|l| *l != Lang::En) {
            let dir = lang_dir(&root, lang);
            files.extend(english_files(&dir).into_iter().map(|f| dir.join(f)));
            files.push(dir.join("ui.toml"));
        }
        for f in files.into_iter().filter(|f| f.exists()) {
            let text = sanitize(&std::fs::read_to_string(&f).unwrap());
            for (n, line) in text.lines().enumerate() {
                if let Some(c) = line.chars().find(|c| *c as u32 > 0xFF) {
                    problems.push(format!("{}:{}: '{c}' (U+{:04X}) can't be drawn", f.display(), n + 1, c as u32));
                }
            }
        }
        assert!(problems.is_empty(), "{}", problems.join("
"));
    }
}

/// The content folder tests read: `LF_CONTENT_ROOT`, or this crate's `content/`.
#[cfg(test)]
pub fn test_root() -> PathBuf {
    std::env::var_os("LF_CONTENT_ROOT").map(PathBuf::from).unwrap_or_else(|| Path::new(env!("CARGO_MANIFEST_DIR")).join("content"))
}

/// Languages the content tests cover: all, or those in `LF_LANG` (comma separated codes).
#[cfg(test)]
pub fn test_langs() -> Vec<Lang> {
    match std::env::var("LF_LANG") {
        Ok(v) if !v.trim().is_empty() => v.split(',').filter_map(|c| Lang::from_code(c.trim())).collect(),
        _ => Lang::ALL.to_vec(),
    }
}
