//! Data-driven game content: islands, NPCs, challenges, Ferrous's error advice.
//! Everything lives in `content/` as TOML so new challenges need no engine changes.

use crate::sprites::SpriteKind;
use crate::ui::sanitize;
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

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
    /// Find the content directory: next to the executable, the working dir, or the
    /// crate root (when running via `cargo run`).
    pub fn find_root() -> Option<PathBuf> {
        let mut candidates = vec![PathBuf::from("content")];
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                candidates.push(dir.join("content"));
            }
        }
        candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("content"));
        candidates.into_iter().find(|p| p.join("world.toml").exists())
    }

    pub fn load() -> Result<Content, String> {
        let root = Self::find_root().ok_or("Couldn't find the content/ folder.")?;
        Self::load_from(&root)
    }

    pub fn load_from(root: &Path) -> Result<Content, String> {
        let world: WorldDef = read_toml(&root.join("world.toml"))?;
        let mut islands = Vec::new();
        for id in &world.islands {
            let island: IslandDef = read_toml(&root.join("islands").join(format!("{id}.toml")))?;
            islands.push(island);
        }

        let mut challenges = HashMap::new();
        let dir = root.join("challenges");
        let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "toml") {
                let c: ChallengeDef = read_toml(&path)?;
                challenges.insert(c.id.clone(), c);
            }
        }

        let mut advice: HashMap<String, Advice> = read_toml(&root.join("ferrous_errors.toml"))?;
        // Extra advice files (one per chapter author): content/errors/*.toml
        for path in toml_files(&root.join("errors")) {
            advice.extend(read_toml::<HashMap<String, Advice>>(&path)?);
        }
        let error_advice = advice.into_iter().map(|(k, v)| (k, v.say)).collect();

        let upgrades = read_toml::<UpgradeFile>(&root.join("upgrades.toml"))?.upgrade;
        let mut docs: HashMap<String, DocEntry> = read_toml(&root.join("docs.toml"))?;
        // Extra hover docs (one file per chapter): content/docs/*.toml
        for path in toml_files(&root.join("docs")) {
            docs.extend(read_toml::<HashMap<String, DocEntry>>(&path)?);
        }
        let docs = std::rc::Rc::new(docs.into_iter().map(|(k, v)| (k, v.doc.trim().to_string())).collect());

        let credits_path = root.join("credits.toml");
        let credits = if credits_path.exists() { read_toml::<CreditsFile>(&credits_path)?.lines } else { vec![] };

        let content = Content { islands, challenges, error_advice, upgrades, docs, credits };
        content.validate()?;
        Ok(content)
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

fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, String> {
    let raw = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    // Normalize punctuation so the pixel font can render everything.
    let raw = sanitize(&raw.replace("\r\n", "\n"));
    toml::from_str(&raw).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    /// Each error code's advice lives in exactly one file (later files would silently win).
    #[test]
    fn error_advice_keys_are_unique() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("content");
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
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("content");
        let c = Content::load_from(&root).expect("content should load");
        assert!(!c.islands.is_empty());
        for ch in c.ordered_challenges() {
            assert!(!ch.solution.trim().is_empty(), "challenge {} has no reference solution", ch.id);
            match ch.mode {
                CheckMode::Stdout => assert!(!ch.expected_stdout.trim().is_empty(), "{} needs expected_stdout", ch.id),
                CheckMode::Test => assert!(!ch.tests.trim().is_empty(), "{} needs tests", ch.id),
            }
        }
    }
}
