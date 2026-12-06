//! Lanternfall: a pixel-art adventure that teaches Rust.

// Release builds are a windowed app on Windows: no console window behind the game. Problems go
// to lanternfall.log (see log.rs), panics included.
#![cfg_attr(all(windows, not(debug_assertions), not(test)), windows_subsystem = "windows")]

mod assets;
mod audio;
mod clipboard;
mod coding;
mod credits;
mod codex;
mod content;
mod dialogue;
mod editor;
mod fonts;
mod highlight;
mod i18n;
mod input;
mod log;
mod pause;
mod runner;
mod save;
mod sprites;
mod ui;
mod unlock;
mod update;
mod world;

use coding::{CodingEvent, CodingScreen};
use codex::Codex;
use content::{ChallengeDef, Content, IslandDef, Line, NpcDef};
use dialogue::{After, Dialogue, Speaker};
use pause::{PauseEvent, PauseMenu};
use i18n::{tr, trf};
use input::Input;
use macroquad::prelude::*;
use save::Progress;
use sprites::{Dir, SpriteKind, SpriteParams};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use ui::{UI_FONT, pal};
use world::{Map, TILE, Tile};

/// Internal (pixel-art) resolution of the world view.
const VW: f32 = 320.0;
const VH: f32 = 180.0;
const WALK_SPEED: f32 = 72.0;
const FOLLOW_GAP: f32 = 18.0;
/// Pixels walked between footstep sounds.
const STEP_EVERY: f32 = 14.0;

fn window_conf() -> Conf {
    // High DPI: draw at the screen's real resolution so text is sharp on scaled displays
    // (Windows at 125%+, Retina Macs). Positions stay in logical pixels (macroquad divides the
    // framebuffer size and the mouse by the DPI scale), so layout and the interface-size setting
    // work as before. Off on Linux, where window sizes would come out in physical pixels.
    let high_dpi = cfg!(any(windows, target_os = "macos"));
    let dpi = if high_dpi { system_dpi_scale() } else { 1.0 };
    Conf {
        window_title: "Lanternfall".to_owned(),
        window_width: (1280.0 * dpi).round() as i32,
        window_height: (720.0 * dpi).round() as i32,
        high_dpi,
        fullscreen: save::load_settings().fullscreen,
        window_resizable: true,
        // The lantern, made from assets/sprites/icon_lantern_theme.png by build.rs.
        icon: Some(macroquad::miniquad::conf::Icon {
            small: *include_bytes!(concat!(env!("OUT_DIR"), "/icon_16.rgba")),
            medium: *include_bytes!(concat!(env!("OUT_DIR"), "/icon_32.rgba")),
            big: *include_bytes!(concat!(env!("OUT_DIR"), "/icon_64.rgba")),
        }),
        ..Default::default()
    }
}

/// The Windows display scale (1.5 at 150%). With high DPI on, miniquad creates the window at the
/// size asked in real pixels, so it's scaled up here to stay 1280x720 logical, like before.
#[cfg(windows)]
fn system_dpi_scale() -> f32 {
    #[link(name = "user32")]
    unsafe extern "system" {
        fn SetProcessDPIAware() -> i32;
        fn GetDpiForSystem() -> u32;
    }
    // miniquad makes the same call when the window opens; until then Windows reports 96 DPI.
    let dpi = unsafe {
        SetProcessDPIAware();
        GetDpiForSystem()
    };
    if dpi == 0 { 1.0 } else { (dpi as f32 / 96.0).clamp(1.0, 4.0) }
}

#[cfg(not(windows))]
fn system_dpi_scale() -> f32 {
    // macOS sizes windows in points already.
    1.0
}

struct Actor {
    pos: Vec2,
    facing: Dir,
    moving: bool,
    anim: f32,
}

impl Actor {
    fn new(pos: Vec2) -> Self {
        Actor { pos, facing: Dir::Down, moving: false, anim: 0.0 }
    }
}

struct Npc {
    def: NpcDef,
    pos: Vec2,
    tint: Option<Color>,
}

struct IslandState {
    def: IslandDef,
    map: Map,
    npcs: Vec<Npc>,
    beacon: Option<(i32, i32)>,
}

fn tile_center(tx: i32, ty: i32) -> Vec2 {
    vec2(tx as f32 * TILE + TILE / 2.0, ty as f32 * TILE + TILE - 2.0)
}

impl IslandState {
    fn new(def: &IslandDef) -> Self {
        let map = Map::parse(&def.map);
        let npcs = def
            .npcs
            .iter()
            .map(|n| Npc {
                def: n.clone(),
                pos: tile_center(n.pos[0], n.pos[1]),
                tint: n.tint.as_deref().and_then(sprites::parse_hex),
            })
            .collect();
        let beacon = map.find(Tile::Beacon);
        IslandState { def: def.clone(), map, npcs, beacon }
    }
}

enum Mode {
    /// The splash shown at startup; the time since it began.
    Splash(f32),
    Title,
    Explore,
    Dialogue(Dialogue),
    Coding(CodingScreen),
    Codex(Codex),
    Pause(PauseMenu),
    Unlock(unlock::UnlockCard, After),
    Credits(credits::Credits),
}

struct Transition {
    t: f32,
    to: String,
    text: String,
    switched: bool,
}

const TRANSITION_TIME: f32 = 2.4;

/// Splash timing (seconds). First each studio logo (the PNGs in `assets/splash/`) for
/// SPLASH_LOGO_TIME, then the lantern scene: the lantern lights at SPLASH_LIGHT_AT and
/// everything fades into the title at SPLASH_TIME (both relative to the scene's start).
const SPLASH_LOGO_TIME: f32 = 2.8;
const SPLASH_LIGHT_AT: f32 = 0.9;
const SPLASH_TIME: f32 = 3.4;
const SPLASH_FADE: f32 = 0.6;

/// The save-slot picker on the title screen.
struct SlotMenu {
    /// Highlighted slot (0-based).
    sel: usize,
    /// When erasing a slot was first asked for: (slot, time). A second press erases it.
    confirm_erase: Option<(usize, f64)>,
}

impl SlotMenu {
    fn new() -> Self {
        // Start on the slot played last.
        SlotMenu { sel: save::slot() - 1, confirm_erase: None }
    }

    fn confirming(&self, i: usize) -> bool {
        self.confirm_erase.is_some_and(|(s, t)| s == i && get_time() - t < 4.0)
    }
}

/// Where each slot card is drawn.
fn slot_rects() -> Vec<Rect> {
    let (sw, sh) = (ui::sw(), ui::sh());
    let w = (sw - 80.0).min(620.0);
    let h = 74.0;
    let gap = 12.0;
    let top = (sh * 0.42).max(190.0);
    (0..save::SLOTS).map(|i| Rect::new(((sw - w) / 2.0).round(), top + i as f32 * (h + gap), w, h)).collect()
}

/// "just now", "5 minutes ago", "3 days ago"...
fn ago(secs: u64) -> String {
    let (n, one, many) = match secs {
        0..60 => return tr("just now").into(),
        60..3600 => (secs / 60, tr("1 minute ago"), tr("{n} minutes ago")),
        3600..86_400 => (secs / 3600, tr("1 hour ago"), tr("{n} hours ago")),
        _ => (secs / 86_400, tr("1 day ago"), tr("{n} days ago")),
    };
    if n == 1 { one.to_string() } else { i18n::fill(many, &[("n", &n)]) }
}

struct Game {
    content: Content,
    progress: Progress,
    island: IslandState,
    player: Actor,
    ferrous: Actor,
    trail: VecDeque<Vec2>,
    mode: Mode,
    input: Input,
    rt: RenderTarget,
    transition: Option<Transition>,
    toast: Option<(String, f64)>,
    toolchain: Arc<Mutex<Option<runner::Toolchain>>>,
    /// A newer release, once the background check finds one (see update.rs).
    update: Arc<Mutex<Option<update::Update>>>,
    /// The "install Rust" help screen is open over the title.
    setup: bool,
    /// Whether the challenge currently open was already solved when opened.
    opened_done: bool,
    /// Distance walked since the last footstep sound.
    step_dist: f32,
    time: f32,
    /// Exploring is the active screen this frame (the HUD's talk prompt and key hints).
    exploring: bool,
    /// The save-slot picker is open over the title.
    slots: Option<SlotMenu>,
    /// The player chose Quit on the title screen.
    quit: bool,
    /// The highlighted title menu item (see TITLE_ITEMS).
    title_sel: usize,
    /// The title's language list is open, with this language highlighted.
    lang_menu: Option<usize>,
    /// Settings opened from the title screen.
    title_settings: Option<PauseMenu>,
}

/// The title screen's menu.
const TITLE_ITEMS: [&str; 3] = [i18n::n_("Play"), i18n::n_("Settings"), i18n::n_("Quit")];

/// What the player picked on the title screen.
enum TitleChoice {
    Play,
    Settings,
    Quit,
}

impl Game {
    fn new(content: Content) -> Self {
        let rt = render_target(VW as u32, VH as u32);
        rt.texture.set_filter(FilterMode::Nearest);
        let toolchain = Arc::new(Mutex::new(None));
        spawn_toolchain_check(&toolchain, false);
        // Check the save now: an unreadable one is moved aside (and reported on the title).
        let _ = Progress::load();
        let settings = save::load_settings();
        let update = Arc::new(Mutex::new(None));
        if settings.check_updates {
            update::spawn_check(&update);
        }
        let first = content.first_island().clone();
        let island = IslandState::new(&first);
        let spawn = tile_center(first.spawn[0], first.spawn[1]);
        Game {
            progress: Progress {
                island: first.id.clone(),
                settings,
                ..Default::default()
            },
            island,
            player: Actor::new(spawn),
            ferrous: Actor::new(spawn + vec2(-14.0, 0.0)),
            trail: VecDeque::new(),
            mode: Mode::Splash(0.0),
            input: Input::new(),
            rt,
            transition: None,
            toast: None,
            toolchain,
            update,
            setup: false,
            opened_done: false,
            step_dist: 0.0,
            time: 0.0,
            exploring: false,
            slots: None,
            quit: false,
            title_sel: 0,
            lang_menu: None,
            title_settings: None,
            content,
        }
    }

    // ----- state helpers ---------------------------------------------------------

    fn new_game(&mut self) {
        // Preferences (audio, display, editor) survive a new game.
        let settings = self.progress.settings.clone();
        save::wipe_slot(save::slot());
        let first = self.content.first_island().id.clone();
        self.progress = Progress { island: first.clone(), settings, ..Default::default() };
        self.progress.seen.insert("tracked:complete".into());
        self.load_island(&first);
    }

    fn continue_game(&mut self) {
        match Progress::load() {
            Some(mut p) if self.content.island(&p.island).is_some() => {
                let island = p.island.clone();
                // The settings in memory are the newest (they may have changed on the title).
                p.settings = self.progress.settings.clone();
                // Saves from before "complete:" was recorded: islands already lit count as seen.
                if p.seen.insert("tracked:complete".into()) {
                    for i in &self.content.islands {
                        if i.challenges.iter().all(|c| p.is_done(c)) {
                            p.seen.insert(format!("complete:{}", i.id));
                        }
                    }
                }
                self.progress = p;
                self.load_island(&island);
            }
            _ => self.new_game(),
        }
    }

    fn load_island(&mut self, id: &str) {
        let def = self.content.island(id).unwrap_or(self.content.first_island()).clone();
        self.island = IslandState::new(&def);
        let spawn = tile_center(def.spawn[0], def.spawn[1]);
        self.player = Actor::new(spawn);
        self.ferrous = Actor::new(self.ferrous_spot(spawn));
        self.trail.clear();
        self.progress.island = def.id.clone();
        self.progress.save();
        self.mode = Mode::Explore;
        let key = format!("island:{}", def.id);
        if !self.progress.seen.contains(&key) {
            self.progress.seen.insert(key);
            self.progress.save();
            self.start_dialogue(def.intro.clone(), After::Nothing);
        } else if self.island_complete() && !self.progress.seen.contains(&format!("complete:{}", def.id)) {
            // The beacon was lit but the game closed before its scene played: play it now.
            self.handle_after(After::IslandComplete);
        }
    }

    /// A walkable spot next to `p` for Ferrous to stand on.
    fn ferrous_spot(&self, p: Vec2) -> Vec2 {
        [vec2(-14.0, 0.0), vec2(14.0, 0.0), vec2(0.0, 14.0), vec2(0.0, -14.0)]
            .into_iter()
            .map(|o| p + o)
            .find(|q| self.walkable_at(*q) && self.island.npcs.iter().all(|n| !self.npc_present(n) || n.pos.distance(*q) > 10.0))
            .unwrap_or(p)
    }

    fn walkable_at(&self, q: Vec2) -> bool {
        let open = |g: u8| self.gate_open(g);
        !self.island.map.solid((q.x / TILE).floor() as i32, (q.y / TILE).floor() as i32, &open)
    }

    /// Whether an NPC is on the island right now (`appears_after` / `leaves_after`).
    fn npc_present(&self, n: &Npc) -> bool {
        n.def.appears_after.as_ref().is_none_or(|c| self.progress.is_done(c))
            && n.def.leaves_after.as_ref().is_none_or(|c| !self.progress.is_done(c))
    }

    fn gate_open(&self, g: u8) -> bool {
        self.island.def.gates.get(&g.to_string()).is_some_and(|cid| self.progress.is_done(cid))
    }

    fn island_complete(&self) -> bool {
        self.island.def.challenges.iter().all(|c| self.progress.is_done(c))
    }

    fn next_challenge(&self) -> Option<ChallengeDef> {
        self.island
            .def
            .challenges
            .iter()
            .find(|c| !self.progress.is_done(c))
            .and_then(|c| self.content.challenges.get(c))
            .cloned()
    }

    /// Switch to the language chosen in settings, if it changed: reload the content in it and
    /// swap the texts of whatever is on screen.
    fn sync_language(&mut self) {
        let want = i18n::Lang::from_code(&self.progress.settings.language).unwrap_or(i18n::Lang::En);
        if want == self.content.lang {
            return;
        }
        let Some(root) = i18n::root() else { return };
        match Content::load_from(root, want) {
            Ok(content) => {
                i18n::set(want, root);
                self.content = content;
                if let Some(def) = self.content.island(&self.island.def.id).cloned() {
                    for n in &mut self.island.npcs {
                        if let Some(d) = def.npcs.iter().find(|d| d.id == n.def.id) {
                            n.def = d.clone();
                        }
                    }
                    self.island.def = def;
                }
                if let Mode::Coding(c) = &mut self.mode {
                    c.relocalize(&self.content);
                }
                log::info(&format!("language: {}", want.code()));
            }
            Err(e) => {
                log::error(&format!("content in {} failed to load: {e}", want.code()));
                self.progress.settings.language = self.content.lang.code().into();
            }
        }
    }

    fn speaker_name(&self, id: &str) -> String {
        if id == "ferrous" {
            return "Ferrous".into();
        }
        self.island.npcs.iter().find(|n| n.def.id == id).map(|n| n.def.name.clone()).unwrap_or_else(|| id.into())
    }

    fn start_dialogue(&mut self, lines: Vec<Line>, after: After) {
        if lines.is_empty() {
            self.mode = Mode::Explore;
            self.handle_after(after);
            return;
        }
        let cast: Vec<(String, SpriteKind, Option<Color>, Option<String>)> = self
            .island
            .npcs
            .iter()
            .map(|n| (n.def.name.clone(), n.def.sprite, n.tint, n.def.voice_name()))
            .chain([
                ("Ferrous".to_string(), SpriteKind::Crab, None, Some("voice_ferrous".to_string())),
                (self.content.speaker("You"), SpriteKind::Keeper, None, Some("voice_keeper".to_string())),
            ])
            .collect();
        let speaker = move |who: &str| match cast.iter().find(|(n, ..)| n == who) {
            Some((_, k, t, v)) => Speaker {
                portrait: Some((*k, *t)),
                voice: v.clone(),
                entrance: (*k == SpriteKind::Static).then(|| "sfx_static".to_string()),
            },
            None => Speaker { portrait: None, voice: None, entrance: None },
        };
        let cps = self.progress.settings.chars_per_sec();
        self.mode = Mode::Dialogue(Dialogue::new(lines, after, &speaker, cps));
    }

    fn handle_after(&mut self, after: After) {
        match after {
            After::Nothing => {}
            After::OpenChallenge(id) => {
                if let Some(def) = self.content.challenges.get(&id) {
                    self.opened_done = self.progress.is_done(&id);
                    self.mode = Mode::Coding(CodingScreen::open(def, &self.content, &mut self.progress));
                }
            }
            After::Sail(to) => {
                audio::play("sfx_sail");
                let name = self.content.island(&to).map(|i| i.name.clone()).unwrap_or_default();
                self.transition = Some(Transition { t: 0.0, to, text: trf("Sailing to {name}...", &[("name", &name)]), switched: false });
            }
            After::Unlock(ids, next) => {
                let items: Vec<_> = ids.iter().filter_map(|id| self.content.upgrades.iter().find(|u| &u.id == id).cloned()).collect();
                self.mode = Mode::Unlock(unlock::UnlockCard::new(items), *next);
            }
            After::IslandComplete => {
                audio::play("sfx_beacon");
                self.toast = Some((trf("The beacon of {island} burns again!", &[("island", &self.island.def.name)]), get_time()));
                self.progress.seen.insert(format!("complete:{}", self.island.def.id));
                self.progress.save();
                let lines = self.island.def.complete.clone();
                let next = if self.island.def.finale { After::Credits } else { After::Nothing };
                self.start_dialogue(lines, next);
            }
            After::Credits => {
                let names = self.content.islands.iter().map(|i| i.name.clone()).collect();
                self.mode = Mode::Credits(credits::Credits::new(self.content.credits.clone(), names));
            }
        }
    }

    fn line(who: &str, say: impl Into<String>) -> Line {
        Line { who: who.into(), say: say.into(), sound: None }
    }

    // ----- exploring -------------------------------------------------------------

    fn blocked(&self, p: Vec2) -> bool {
        let hw = 4.0;
        let corners = [vec2(p.x - hw, p.y - 5.0), vec2(p.x + hw, p.y - 5.0), vec2(p.x - hw, p.y - 0.5), vec2(p.x + hw, p.y - 0.5)];
        let open = |g: u8| self.gate_open(g);
        for c in corners {
            let (tx, ty) = ((c.x / TILE).floor() as i32, (c.y / TILE).floor() as i32);
            if self.island.map.solid(tx, ty, &open) {
                return true;
            }
        }
        self.island.npcs.iter().filter(|n| self.npc_present(n)).any(|n| {
            n.def.sprite != SpriteKind::Boat && (p.x - n.pos.x).abs() < 9.0 && p.y > n.pos.y - 7.0 && p.y < n.pos.y + 4.0
        })
    }

    /// The entity the player would talk to right now: (id, name).
    fn interact_target(&self) -> Option<(String, String)> {
        let probe = self.player.pos + self.player.facing.vec() * 10.0 - vec2(0.0, 4.0);
        let mut best: Option<(f32, String, String)> = None;
        let mut consider = |id: &str, name: &str, pos: Vec2, reach: f32| {
            let d = probe.distance(pos - vec2(0.0, 5.0));
            if d < reach && best.as_ref().is_none_or(|b| d < b.0) {
                best = Some((d, id.to_string(), name.to_string()));
            }
        };
        consider("ferrous", "Ferrous", self.ferrous.pos, 16.0);
        for n in self.island.npcs.iter().filter(|n| self.npc_present(n)) {
            let reach = if n.def.sprite == SpriteKind::Boat { 26.0 } else { 17.0 };
            consider(&n.def.id, &n.def.name, n.pos, reach);
        }
        if best.is_none() {
            // Nothing in front: someone right next to the player still counts (any side).
            let me = self.player.pos;
            let mut near = |id: &str, name: &str, pos: Vec2, reach: f32| {
                let d = me.distance(pos);
                if d < reach && best.as_ref().is_none_or(|b| d < b.0) {
                    best = Some((d, id.to_string(), name.to_string()));
                }
            };
            near("ferrous", "Ferrous", self.ferrous.pos, 15.0);
            for n in self.island.npcs.iter().filter(|n| self.npc_present(n)) {
                let reach = if n.def.sprite == SpriteKind::Boat { 22.0 } else { 15.0 };
                near(&n.def.id, &n.def.name, n.pos, reach);
            }
        }
        best.map(|(_, id, name)| (id, name))
    }

    fn interact(&mut self, id: &str) {
        audio::play("ui_talk");
        let npc = self.island.npcs.iter().find(|n| n.def.id == id).map(|n| n.def.clone());

        if npc.as_ref().and_then(|n| n.action.as_deref()) == Some("sail") {
            let lines;
            let mut after = After::Nothing;
            if self.island_complete() {
                if let Some(next) = self.island.def.next.clone() {
                    let name = self.content.island(&next).map(|i| i.name.clone()).unwrap_or_default();
                    lines = vec![Self::line("Ferrous", trf("All aboard! Next stop: {name}.", &[("name", &name)]))];
                    after = After::Sail(next);
                } else {
                    lines = vec![
                        Self::line("Ferrous", tr("Every beacon in the archipelago is lit, Keeper. There's nowhere left on the charts...")),
                        Self::line("Ferrous", tr("...so I suppose we'll have to draw new ones. Together.")),
                        Self::line("Ferrous", tr("(Thank you for playing Lanternfall! Your codex holds every lesson -- press C to revisit them.)")),
                    ];
                }
            } else {
                lines = vec![Self::line(
                    "Ferrous",
                    tr("We can't leave until this island's beacon is lit. Folks need to see that someone is coming."),
                )];
            }
            self.start_dialogue(lines, after);
            return;
        }

        if let Some(c) = self.next_challenge() {
            if c.giver == id {
                let key = format!("intro:{}", c.id);
                let lines = if self.progress.seen.contains(&key) || c.intro.is_empty() {
                    vec![Self::line(&self.speaker_name(id), trf("Ready to get back to \"{title}\"?", &[("title", &c.title)]))]
                } else {
                    self.progress.seen.insert(key);
                    c.intro.clone()
                };
                self.start_dialogue(lines, After::OpenChallenge(c.id.clone()));
                return;
            }
        }

        if id == "ferrous" {
            let say = if self.island_complete() && self.island.def.next.is_none() {
                tr("Every light in the archipelago is talking again. Take your time, Keeper -- the codex (C) remembers every lesson.").to_string()
            } else if self.island_complete() {
                tr("The beacon burns! Let's find the boat and move on.").to_string()
            } else if let Some(c) = self.next_challenge() {
                trf("Our next job is with {name}. Look for the \"!\" above their head.", &[("name", &self.speaker_name(&c.giver))])
            } else {
                tr("*happy clicking*").to_string()
            };
            self.start_dialogue(vec![Self::line("Ferrous", say)], After::Nothing);
            return;
        }

        if let Some(n) = npc {
            let theirs: Vec<&String> = self
                .island
                .def
                .challenges
                .iter()
                .filter(|c| self.content.challenges.get(*c).is_some_and(|d| d.giver == n.id))
                .collect();
            // NPCs without challenges of their own (signs, bystanders) switch to their
            // `done` lines once the whole island is complete.
            let all_done =
                if theirs.is_empty() { self.island_complete() } else { theirs.iter().all(|c| self.progress.is_done(c)) };
            let lines = if all_done && !n.done.is_empty() {
                n.done.clone()
            } else if !n.idle.is_empty() {
                n.idle.clone()
            } else {
                vec![Self::line(&n.name, "...")]
            };
            self.start_dialogue(lines, After::Nothing);
        }
    }

    fn update_explore(&mut self, dt: f32) {
        let mut dir = Vec2::ZERO;
        // Arrows, WASD (ZQSD on AZERTY) and, as a little easter egg for vim users, hjkl.
        if is_key_down(KeyCode::W) || is_key_down(KeyCode::Z) || is_key_down(KeyCode::Up) || is_key_down(KeyCode::K) {
            dir.y -= 1.0;
        }
        if is_key_down(KeyCode::S) || is_key_down(KeyCode::Down) || is_key_down(KeyCode::J) {
            dir.y += 1.0;
        }
        if is_key_down(KeyCode::A) || is_key_down(KeyCode::Q) || is_key_down(KeyCode::Left) || is_key_down(KeyCode::H) {
            dir.x -= 1.0;
        }
        if is_key_down(KeyCode::D) || is_key_down(KeyCode::Right) || is_key_down(KeyCode::L) {
            dir.x += 1.0;
        }
        self.player.moving = dir != Vec2::ZERO;
        if self.player.moving {
            let dir = dir.normalize();
            self.player.facing = if dir.x.abs() > dir.y.abs() {
                if dir.x > 0.0 { Dir::Right } else { Dir::Left }
            } else if dir.y > 0.0 {
                Dir::Down
            } else {
                Dir::Up
            };
            let step = dir * WALK_SPEED * dt.min(0.05);
            let old = self.player.pos;
            let nx = self.player.pos + vec2(step.x, 0.0);
            if !self.blocked(nx) {
                self.player.pos = nx;
            }
            let ny = self.player.pos + vec2(0.0, step.y);
            if !self.blocked(ny) {
                self.player.pos = ny;
            }
            if self.player.pos != old {
                self.trail.push_back(self.player.pos);
                if self.trail.len() > 400 {
                    self.trail.pop_front();
                }
            }
            self.player.anim += dt;
            // No footsteps while walking into a wall.
            self.step_dist += self.player.pos.distance(old);
            if self.step_dist >= STEP_EVERY {
                self.step_dist -= STEP_EVERY;
                if let Some(snd) = self.step_sound() {
                    audio::play(snd);
                }
            }
        }

        // Ferrous follows along the player's trail.
        let mut target = None;
        let mut acc = 0.0;
        let mut prev = self.player.pos;
        for p in self.trail.iter().rev() {
            acc += prev.distance(*p);
            prev = *p;
            if acc >= FOLLOW_GAP {
                target = Some(*p);
                break;
            }
        }
        // Never cut across water: if the straight line to the target is blocked, hop to it.
        if let Some(t) = target {
            let mid = (self.ferrous.pos + t) / 2.0;
            if !self.walkable_at(self.ferrous.pos) || !self.walkable_at(mid) {
                self.ferrous.pos = t;
            }
        }
        let f = &mut self.ferrous;
        f.moving = false;
        if let Some(t) = target {
            let to = t - f.pos;
            let d = to.length();
            if d > 1.0 {
                let speed = WALK_SPEED * if d > 30.0 { 1.6 } else { 1.05 };
                f.pos += to / d * (speed * dt.min(0.05)).min(d);
                f.moving = true;
                f.facing = if to.x.abs() > to.y.abs() {
                    if to.x > 0.0 { Dir::Right } else { Dir::Left }
                } else if to.y > 0.0 {
                    Dir::Down
                } else {
                    Dir::Up
                };
                f.anim += dt;
            }
        }

        if is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter) {
            if let Some((id, _)) = self.interact_target() {
                self.interact(&id);
                return;
            }
        }
        if is_key_pressed(KeyCode::C) || is_key_pressed(KeyCode::Tab) {
            self.mode = Mode::Codex(Codex::new());
            return;
        }
        if is_key_pressed(KeyCode::Escape) {
            audio::play("ui_pause");
            self.mode = Mode::Pause(PauseMenu::new());
        }
    }

    // ----- main update -----------------------------------------------------------

    fn frame(&mut self) {
        let dt = ui::frame_time();
        self.time += dt;
        let input = self.input.poll();
        // A copy is written once Ctrl+C/X are released (see clipboard.rs).
        clipboard::flush();
        ui::begin_frame(self.progress.settings.ui_scale);
        fonts::apply(&self.progress.settings);
        self.sync_language();
        if is_key_pressed(KeyCode::F11) {
            self.progress.settings.fullscreen = !self.progress.settings.fullscreen;
            set_fullscreen(self.progress.settings.fullscreen);
            if self.in_menus() {
                save::save_settings(&self.progress.settings);
            } else {
                self.progress.save();
            }
        }

        // Sailing transition drives itself.
        if let Some(tr) = self.transition.as_mut() {
            tr.t += dt;
            if tr.t >= TRANSITION_TIME / 2.0 && !tr.switched {
                tr.switched = true;
                let to = tr.to.clone();
                self.load_island(&to);
            }
            if self.transition.as_ref().is_some_and(|t| t.t >= TRANSITION_TIME) {
                self.transition = None;
            }
        }

        self.update_music();

        self.exploring = matches!(self.mode, Mode::Explore);
        let mode = std::mem::replace(&mut self.mode, Mode::Explore);
        self.mode = match mode {
            Mode::Splash(t) => {
                let logo = assets::get().logos.len() as f32 * SPLASH_LOGO_TIME;
                // Capped: the first frames' time includes loading, which would skip the splash.
                let t2 = t + dt.min(1.0 / 30.0);
                if t - logo < SPLASH_LIGHT_AT && t2 - logo >= SPLASH_LIGHT_AT {
                    audio::play("sfx_beacon");
                }
                if t2 < logo {
                    self.draw_logo(t2);
                } else {
                    self.draw_splash(t2 - logo);
                }
                // The studio logos always play in full; a key or click skips the lantern scene.
                let skip = t2 >= logo && (!input.keys.is_empty() || is_mouse_button_pressed(MouseButton::Left));
                if skip || t2 >= logo + SPLASH_TIME {
                    Mode::Title
                } else {
                    Mode::Splash(t2)
                }
            }
            Mode::Title if self.setup => {
                self.draw_title();
                self.draw_setup();
                if is_key_pressed(KeyCode::R) {
                    *self.toolchain.lock().unwrap() = None;
                    spawn_toolchain_check(&self.toolchain, true);
                    audio::play("ui_select");
                }
                if is_key_pressed(KeyCode::O) {
                    open_url("https://rustup.rs");
                }
                if is_key_pressed(KeyCode::Escape) {
                    self.setup = false;
                    audio::play("ui_back");
                }
                if is_key_pressed(KeyCode::Enter) {
                    // Play anyway (or Rust is ready now).
                    self.setup = false;
                    self.slots = Some(SlotMenu::new());
                    audio::play("ui_select");
                }
                Mode::Title
            }
            Mode::Title if self.slots.is_some() => {
                self.draw_title();
                self.draw_slots();
                if self.update_slots() {
                    // A game started: continue_game/new_game set self.mode themselves.
                    return;
                }
                Mode::Title
            }
            Mode::Title if self.title_settings.is_some() => {
                self.draw_title();
                let mut pm = self.title_settings.take().unwrap();
                match pm.frame(&input, &self.content, &mut self.progress) {
                    // Back / Esc: close the panel.
                    PauseEvent::Resume | PauseEvent::Title => {}
                    PauseEvent::SettingsChanged => {
                        save::save_settings(&self.progress.settings);
                        audio::set_settings(&self.progress.settings);
                        self.title_settings = Some(pm);
                    }
                    PauseEvent::None | PauseEvent::Codex => self.title_settings = Some(pm),
                }
                Mode::Title
            }
            Mode::Title => {
                self.draw_title();
                // Keys go to the language list while it's open (Esc closes it, not the game).
                let list_open = self.lang_menu.is_some();
                let choice = self.title_menu();
                if !list_open && self.lang_menu.is_none() {
                    if is_key_pressed(KeyCode::H) {
                        self.setup = true;
                        audio::play("ui_select");
                        return;
                    }
                    if is_key_pressed(KeyCode::Escape) {
                        self.quit = true;
                    }
                    let (mx, my) = ui::mouse();
                    let clicked = is_mouse_button_pressed(MouseButton::Left) && self.update_notice_rect().is_some_and(|r| r.contains(vec2(mx, my)));
                    if is_key_pressed(KeyCode::U) || clicked {
                        self.open_update_page();
                    }
                }
                match choice {
                    Some(TitleChoice::Play) => {
                        let ready = matches!(*self.toolchain.lock().unwrap(), Some(runner::Toolchain::Ready { .. }));
                        let known = self.toolchain.lock().unwrap().is_some();
                        if known && !ready {
                            // Rust isn't usable: explain how to fix it before playing.
                            self.setup = true;
                        } else {
                            self.slots = Some(SlotMenu::new());
                        }
                        audio::play("ui_select");
                    }
                    Some(TitleChoice::Settings) => {
                        self.title_settings = Some(PauseMenu::title_settings());
                        audio::play("ui_pause");
                    }
                    Some(TitleChoice::Quit) => self.quit = true,
                    None => {}
                }
                Mode::Title
            }
            Mode::Explore => {
                if self.transition.is_none() {
                    self.update_explore(dt);
                }
                self.draw_world();
                if !matches!(self.mode, Mode::Explore) {
                    // update_explore switched modes (dialogue, codex, title).
                    return;
                }
                Mode::Explore
            }
            Mode::Dialogue(d) if self.transition.is_some() => {
                // Hold the conversation until the screen has faded back in.
                self.draw_world();
                Mode::Dialogue(d)
            }
            Mode::Dialogue(mut d) => {
                let advance = is_key_pressed(KeyCode::E) || is_key_pressed(KeyCode::Space) || is_key_pressed(KeyCode::Enter)
                    || is_mouse_button_pressed(MouseButton::Left);
                let finished = d.update(advance);
                self.draw_world();
                if finished {
                    let after = d.after.clone();
                    self.mode = Mode::Explore;
                    self.handle_after(after);
                    return;
                }
                d.draw();
                Mode::Dialogue(d)
            }
            Mode::Coding(mut c) => match {
                if c.animating() {
                    // The world shows behind the workbench while it unfolds / folds away.
                    self.draw_world();
                    c.set_origin(self.player_screen_pos());
                }
                c.frame(&input, &self.content, &mut self.progress)
            } {
                CodingEvent::None => Mode::Coding(c),
                CodingEvent::Close { solved } => {
                    let newly = solved && !self.opened_done;
                    let def = self.content.challenges.get(&c.id).cloned();
                    self.mode = Mode::Explore;
                    if newly {
                        if let Some(def) = def {
                            self.progress.completed.insert(def.id.clone());
                            self.progress.save();
                            let after = if self.island_complete() { After::IslandComplete } else { After::Nothing };
                            let mut lines = def.outro.clone();
                            // A bridge opening creaks as the outro starts.
                            if self.island.def.gates.values().any(|c| *c == def.id) {
                                if let Some(first) = lines.first_mut() {
                                    first.sound.get_or_insert_with(|| "sfx_gate".into());
                                }
                            }
                            let toast = trf("Solved: {title}", &[("title", &def.title)]);
                            let mut after = after;
                            let unlocked: Vec<String> =
                                self.content.upgrades.iter().filter(|u| u.after == def.id).map(|u| u.id.clone()).collect();
                            for u in self.content.upgrades.iter().filter(|u| u.after == def.id) {
                                let mut extra = u.lines.clone();
                                if let Some(first) = extra.first_mut() {
                                    first.sound.get_or_insert_with(|| "sfx_upgrade".into());
                                }
                                lines.extend(extra);
                            }
                            if !unlocked.is_empty() {
                                // The story lines, then the "new item unlocked" card.
                                after = After::Unlock(unlocked, Box::new(after));
                            }
                            self.toast = Some((toast, get_time()));
                            self.start_dialogue(lines, after);
                        }
                    }
                    return;
                }
            },
            Mode::Codex(mut cx) => {
                if cx.frame(&self.content, &self.progress) {
                    audio::play("ui_back");
                    // Back to wherever it was opened from.
                    if cx.from_pause { Mode::Pause(PauseMenu::at(2)) } else { Mode::Explore }
                } else {
                    Mode::Codex(cx)
                }
            }
            Mode::Unlock(mut card, next) => {
                self.draw_world();
                let pressed = is_key_pressed(KeyCode::E)
                    || is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Space)
                    || is_mouse_button_pressed(MouseButton::Left);
                if card.frame(pressed) {
                    self.mode = Mode::Explore;
                    self.handle_after(next);
                    return;
                }
                Mode::Unlock(card, next)
            }
            Mode::Credits(mut cr) => {
                let pressed = is_key_pressed(KeyCode::E)
                    || is_key_pressed(KeyCode::Enter)
                    || is_key_pressed(KeyCode::Space)
                    || is_key_pressed(KeyCode::Escape)
                    || is_mouse_button_pressed(MouseButton::Left);
                if cr.frame(pressed) {
                    if let Some(name) = self.island.def.next.as_ref().and_then(|n| self.content.island(n)).map(|i| i.name.clone()) {
                        self.toast = Some((trf("The boat is ready to sail to {name}.", &[("name", &name)]), get_time()));
                    }
                    Mode::Explore
                } else {
                    Mode::Credits(cr)
                }
            }
            Mode::Pause(mut pm) => {
                self.draw_world();
                match pm.frame(&input, &self.content, &mut self.progress) {
                    PauseEvent::None => Mode::Pause(pm),
                    PauseEvent::Resume => Mode::Explore,
                    PauseEvent::Codex => Mode::Codex({
                        let mut cx = Codex::new();
                        cx.from_pause = true;
                        cx
                    }),
                    PauseEvent::Title => {
                        self.progress.save();
                        Mode::Title
                    }
                    PauseEvent::SettingsChanged => {
                        self.progress.save();
                        audio::set_settings(&self.progress.settings);
                        Mode::Pause(pm)
                    }
                }
            }
        };
    }

    /// Music and ambience follow the current screen.
    fn update_music(&self) {
        audio::set_ducked(matches!(self.mode, Mode::Dialogue(_)));
        audio::update(ui::frame_time());
        let (music, amb) = match self.mode {
            Mode::Splash(_) => {
                // Quiet; the title music starts when the splash ends.
                audio::set_music(None);
                audio::set_ambience(None);
                return;
            }
            Mode::Title => ("music_title", Some("amb_waves")),
            Mode::Coding(_) => ("music_workshop", None),
            Mode::Credits(_) => ("music_credits", Some("amb_waves")),
            _ => (self.island.def.music.as_deref().unwrap_or("music_island"), Some("amb_waves")),
        };
        audio::set_music(Some(music));
        audio::set_ambience(amb);
    }

    /// Footstep sound for the ground under the player's feet.
    fn step_sound(&self) -> Option<&'static str> {
        let p = self.player.pos;
        let tile = self.island.map.get((p.x / TILE).floor() as i32, ((p.y - 1.0) / TILE).floor() as i32);
        Some(match tile {
            world::Tile::Sand | world::Tile::Wreck => "step_sand",
            world::Tile::Path => "step_path",
            world::Tile::Stone => "step_stone",
            world::Tile::Dock | world::Tile::Gate(_) => "step_wood",
            world::Tile::Water => return None,
            _ => "step_grass",
        })
    }

    // ----- drawing ---------------------------------------------------------------

    /// Where the low-res world view goes on screen, in UI pixels. Sized from the real window
    /// (not the interface size), so the world fills the window at every UI scale.
    fn world_rect() -> Rect {
        let (pw, ph) = (screen_width(), screen_height());
        let fit = (pw / VW).min(ph / VH);
        let scale = if fit >= 1.0 { fit.floor().max(1.0) } else { fit };
        // Fill the window when integer scaling would leave big borders.
        let scale = if pw - VW * scale > VW * 0.5 || ph - VH * scale > VH * 0.5 { fit } else { scale };
        let (w, h) = (VW * scale, VH * scale);
        let u = ui::scale();
        Rect::new(((pw - w) / 2.0).floor() / u, ((ph - h) / 2.0).floor() / u, w / u, h / u)
    }

    /// Scale and center the low-res render target on screen.
    fn present_rt(&self) {
        let r = Self::world_rect();
        clear_background(BLACK);
        draw_texture_ex(
            &self.rt.texture,
            r.x,
            r.y,
            WHITE,
            DrawTextureParams { dest_size: Some(vec2(r.w, r.h)), flip_y: true, ..Default::default() },
        );
    }

    /// The player's position on screen (for effects that start at the player).
    fn player_screen_pos(&self) -> Vec2 {
        let (_, view) = self.world_camera(self.player.pos - vec2(0.0, 8.0));
        let r = Self::world_rect();
        vec2(r.x, r.y) + (self.player.pos - vec2(0.0, 10.0) - view.point()) * (r.w / VW)
    }

    fn world_camera(&self, center: Vec2) -> (Camera2D, Rect) {
        let size = self.island.map.pixel_size();
        let cx = if size.x <= VW { size.x / 2.0 } else { center.x.clamp(VW / 2.0, size.x - VW / 2.0) };
        let cy = if size.y <= VH { size.y / 2.0 } else { center.y.clamp(VH / 2.0, size.y - VH / 2.0) };
        let view = Rect::new((cx - VW / 2.0).round(), (cy - VH / 2.0).round(), VW, VH);
        let mut cam = Camera2D::from_display_rect(view);
        cam.render_target = Some(self.rt.clone());
        (cam, view)
    }

    fn draw_world(&self) {
        let (cam, view) = self.world_camera(self.player.pos - vec2(0.0, 8.0));
        set_camera(&cam);
        clear_background(Color::from_hex(0x234f78));
        let open = |g: u8| self.gate_open(g);
        world::draw_map(&self.island.map, view, self.time, &open);

        // Y-sorted entities.
        enum Ent<'a> {
            Npc(&'a Npc),
            Player,
            Ferrous,
            Beacon(i32, i32),
            Tall(i32, i32),
        }
        let mut ents: Vec<(f32, Ent)> = Vec::new();
        for n in self.island.npcs.iter().filter(|n| self.npc_present(n)) {
            ents.push((n.pos.y, Ent::Npc(n)));
        }
        ents.push((self.player.pos.y, Ent::Player));
        ents.push((self.ferrous.pos.y - 0.1, Ent::Ferrous));
        if let Some((bx, by)) = self.island.beacon {
            ents.push((by as f32 * TILE + TILE, Ent::Beacon(bx, by)));
        }
        for (y, tx, ty) in world::tall_tiles(&self.island.map, view) {
            ents.push((y, Ent::Tall(tx, ty)));
        }
        ents.sort_by(|a, b| a.0.total_cmp(&b.0));

        let next_giver = self.next_challenge().map(|c| c.giver);
        let lit = self.island_complete();
        for (_, e) in &ents {
            match e {
                Ent::Npc(n) => {
                    let active = match n.def.sprite {
                        SpriteKind::Gears => {
                            let mine: Vec<&String> = self
                                .island
                                .def
                                .challenges
                                .iter()
                                .filter(|c| self.content.challenges.get(*c).is_some_and(|d| d.giver == n.def.id))
                                .collect();
                            // Machines with their own challenge run once it's solved; decorative
                            // ones start up when the island's beacon is lit.
                            if mine.is_empty() { lit } else { mine.iter().all(|c| self.progress.is_done(c)) }
                        }
                        _ => false,
                    };
                    let facing = if (self.player.pos - n.pos).length() < 40.0 {
                        let d = self.player.pos - n.pos;
                        if d.x.abs() > d.y.abs() { if d.x > 0.0 { Dir::Right } else { Dir::Left } } else if d.y > 0.0 { Dir::Down } else { Dir::Up }
                    } else {
                        Dir::Down
                    };
                    let p = SpriteParams { facing, t: self.time, tint: n.tint, active, ..Default::default() };
                    sprites::draw_sprite(n.def.sprite, n.pos.x, n.pos.y, &p);
                }
                Ent::Player => {
                    let p = SpriteParams { facing: self.player.facing, moving: self.player.moving, t: self.player.anim, ..Default::default() };
                    sprites::draw_sprite(SpriteKind::Keeper, self.player.pos.x.round(), self.player.pos.y.round(), &p);
                }
                Ent::Ferrous => {
                    let p = SpriteParams { facing: self.ferrous.facing, moving: self.ferrous.moving, t: self.time, ..Default::default() };
                    sprites::draw_sprite(SpriteKind::Crab, self.ferrous.pos.x.round(), self.ferrous.pos.y.round(), &p);
                }
                Ent::Beacon(bx, by) => {
                    let sprite = self.island.def.beacon_sprite.as_deref().unwrap_or("beacon");
                    world::draw_beacon(sprite, *bx, *by, lit, self.time)
                }
                Ent::Tall(tx, ty) => world::draw_tall(&self.island.map, *tx, *ty),
            }
        }

        // Bubbles above whoever has work for us.
        if let Some(g) = &next_giver {
            if g == "ferrous" {
                let h = sprites::height(SpriteKind::Crab) + 2.0;
                sprites::alert_bubble(self.ferrous.pos.x.round(), self.ferrous.pos.y.round() - h, self.time);
            } else if let Some(n) = self.island.npcs.iter().find(|n| &n.def.id == g) {
                let h = sprites::height(n.def.sprite) + 2.0;
                sprites::alert_bubble(n.pos.x.round(), n.pos.y.round() - h, self.time);
            }
        }
        if lit {
            if let Some(boat) = self.island.npcs.iter().find(|n| n.def.action.as_deref() == Some("sail")) {
                if self.island.def.next.is_some() {
                    let h = sprites::height(SpriteKind::Boat) + 2.0;
                    sprites::alert_bubble(boat.pos.x.round() + 1.0, boat.pos.y.round() - h, self.time);
                }
            }
        }

        ui::ui_camera();
        self.present_rt();
        self.draw_hud();
    }

    fn draw_hud(&self) {
        let sw = ui::sw();
        let sh = ui::sh();
        // Island name + progress.
        let done = self.island.def.challenges.iter().filter(|c| self.progress.is_done(c)).count();
        let total = self.island.def.challenges.len();
        let longest = self.island.def.name.len().max(self.island.def.chapter.len()) as f32 * ui::char_w(UI_FONT);
        let pips = total as f32 * 14.0 + 24.0;
        let r = Rect::new(12.0, 12.0, (longest + 24.0).max(340.0).max(ui::measure(&self.island.def.name, UI_FONT) + pips + 24.0), 62.0);
        ui::panel(r, Color::new(0.07, 0.08, 0.12, 0.95), pal::BORDER);
        ui::text_at(&self.island.def.name, r.x + 12.0, r.y + 8.0, UI_FONT, pal::ACCENT);
        ui::text_at(&self.island.def.chapter, r.x + 12.0, r.y + 32.0, UI_FONT, pal::DIM);
        // Beacon pips.
        for i in 0..total {
            let x = r.x + r.w - 16.0 - (total - i) as f32 * 14.0;
            let c = if i < done { pal::ACCENT } else { pal::FAINT };
            draw_rectangle(x, r.y + 12.0, 10.0, 10.0, c);
        }

        if self.exploring && self.transition.is_none() {
            if let Some((id, name)) = self.interact_target() {
                let sail = self.island.npcs.iter().any(|n| n.def.id == id && n.def.action.as_deref() == Some("sail"));
                let msg = if sail { trf("[E] Board {name}", &[("name", &name)]) } else { trf("[E] Talk to {name}", &[("name", &name)]) };
                let w = ui::measure(&msg, UI_FONT) + 28.0;
                let pr = Rect::new((sw - w) / 2.0, sh - 64.0, w, 36.0);
                ui::panel(pr, Color::new(0.07, 0.08, 0.12, 0.9), pal::ACCENT);
                ui::text_centered(&msg, sw / 2.0, pr.y + 8.0, UI_FONT, pal::TEXT);
            }
            let keys = tr("WASD/arrows move   E talk   C codex   Esc menu");
            let kw = ui::measure(keys, UI_FONT);
            draw_rectangle(8.0, sh - 34.0, kw + 14.0, 28.0, Color::new(0.05, 0.06, 0.1, 0.6));
            ui::text_at(keys, 15.0, sh - 30.0, UI_FONT, Color::new(1.0, 1.0, 1.0, 0.75));
        }

        if let Some((msg, at)) = &self.toast {
            let age = get_time() - at;
            if age < 4.0 {
                let alpha = if age > 3.3 { ((4.0 - age) / 0.7) as f32 } else { 1.0 };
                let w = ui::char_w(UI_FONT) * msg.len() as f32 + 40.0;
                let pr = Rect::new((sw - w) / 2.0, 20.0, w, 40.0);
                let mut fill = pal::ACCENT_DARK;
                fill.a = alpha;
                let mut border = pal::ACCENT;
                border.a = alpha;
                ui::panel(pr, fill, border);
                let mut tc = pal::TEXT;
                tc.a = alpha;
                ui::text_centered(msg, sw / 2.0, pr.y + 10.0, UI_FONT, tc);
            }
        }

        if let Some(tr) = &self.transition {
            let half = TRANSITION_TIME / 2.0;
            let a = if tr.t < half { (tr.t / 0.6).min(1.0) } else { ((TRANSITION_TIME - tr.t) / 0.6).min(1.0) };
            draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.06, a));
            let mut c = pal::ACCENT;
            c.a = a;
            ui::text_centered(&tr.text, sw / 2.0, sh / 2.0 - 10.0, 32, c);
        }
    }

    /// On the title or splash: no game is loaded, so only settings may be saved.
    fn in_menus(&self) -> bool {
        matches!(self.mode, Mode::Title | Mode::Splash(_))
    }

    /// The studio logos one after another, each fading in and out, fit to the window.
    fn draw_logo(&self, t: f32) {
        let a = assets::get();
        let Some(logo) = a.logos.get((t / SPLASH_LOGO_TIME) as usize) else { return };
        let t = t % SPLASH_LOGO_TIME;
        ui::ui_camera();
        clear_background(BLACK);
        let vis = (t / 0.6).min(1.0) * ((SPLASH_LOGO_TIME - t) / 0.6).clamp(0.0, 1.0);
        let (sw, sh) = (ui::sw(), ui::sh());
        let bg = logo.background;
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(bg.r, bg.g, bg.b, vis));
        let (tw, th) = (logo.texture.width(), logo.texture.height());
        let s = (sw / tw).min(sh / th);
        let (w, h) = (tw * s, th * s);
        let params = DrawTextureParams { dest_size: Some(vec2(w, h)), ..Default::default() };
        draw_texture_ex(&logo.texture, (sw - w) / 2.0, (sh - h) / 2.0, Color::new(1.0, 1.0, 1.0, vis), params);
    }

    /// The startup splash: Ferrous beside a dark beacon; the lantern lights, then it all fades.
    fn draw_splash(&self, t: f32) {
        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, VW, VH));
        cam.render_target = Some(self.rt.clone());
        set_camera(&cam);
        clear_background(Color::from_hex(0x07090f));
        // Fade in over the first half second, out over the last SPLASH_FADE.
        let vis = (t / 0.5).min(1.0) * ((SPLASH_TIME - t) / SPLASH_FADE).clamp(0.0, 1.0);
        let lit = t >= SPLASH_LIGHT_AT;
        // 0..1 as the light blooms after the lantern catches.
        let bloom = ((t - SPLASH_LIGHT_AT) / 0.5).clamp(0.0, 1.0);
        let (bx, by) = ((VW / 2.0).round(), 112.0);
        let a = assets::get();
        // A little rock to stand on.
        draw_ellipse(bx - 4.0, by + 1.0, 26.0, 5.0, 0.0, Color::new(0.09, 0.13, 0.11, vis));
        let shade = 0.35 + 0.65 * bloom;
        let tone = Color::new(shade, shade, shade.max(0.5), vis);
        let mut light = vec2(bx, by - 35.0);
        if let Some(beacon) = a.sprite("beacon") {
            let col = if lit { 1 + (t * 6.0) as u32 % 3 } else { 0 };
            beacon.draw_colored(col, 0, bx, by, 1.0, None, tone);
            light = vec2(bx, by) - beacon.anchor + beacon.light.unwrap_or(vec2(8.0, 13.0));
        }
        if let Some(crab) = a.sprite("crab") {
            crab.draw_colored(0, 0, bx - 18.0, by, 1.0, None, tone);
        }
        if lit {
            let glow = vis * bloom;
            // Many faint rings stack into a soft falloff.
            for i in 0..12 {
                let r = (6.0 + i as f32 * 3.0) * (0.6 + 0.4 * bloom);
                draw_circle(light.x, light.y, r, Color::new(1.0, 0.8, 0.4, 0.035 * glow));
            }
        }
        ui::ui_camera();
        self.present_rt();
        let r = Self::world_rect();
        let text_a = vis * ((t - SPLASH_LIGHT_AT - 0.3) / 0.5).clamp(0.0, 1.0);
        let c = Color::new(pal::DIM.r, pal::DIM.g, pal::DIM.b, text_a);
        ui::text_centered(tr("made with Rust"), r.x + r.w / 2.0, r.y + r.h * 0.7, UI_FONT, c);
    }

    fn draw_title(&self) {
        let t = self.time;
        let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, VW, VH));
        cam.render_target = Some(self.rt.clone());
        set_camera(&cam);
        // Night sky.
        for i in 0..18 {
            let f = i as f32 / 18.0;
            let c = Color::new(0.05 + f * 0.08, 0.07 + f * 0.1, 0.16 + f * 0.14, 1.0);
            draw_rectangle(0.0, i as f32 * 6.0, VW, 6.0, c);
        }
        for i in 0..40u32 {
            let x = ((i * 7919) % 320) as f32;
            let y = ((i * 104_729) % 90) as f32;
            let tw = ((t * 2.0 + i as f32).sin() * 0.5 + 0.5) * 0.8 + 0.2;
            draw_rectangle(x, y, 1.0, 1.0, Color::new(1.0, 1.0, 0.9, tw));
        }
        // Sea.
        draw_rectangle(0.0, 108.0, VW, 72.0, Color::from_hex(0x1b3c5e));
        for i in 0..30 {
            let y = 112.0 + (i % 10) as f32 * 7.0;
            let x = ((i * 53) % 320) as f32 + (t * 6.0 + i as f32).sin() * 3.0;
            draw_rectangle(x.round(), y, 6.0, 1.0, Color::from_hex(0x2f5f8a));
        }
        // Island + dark lighthouse.
        draw_ellipse(240.0, 112.0, 60.0, 10.0, 0.0, Color::from_hex(0x18241c));
        // Lantern flickers on and off: the network is down.
        let flicker = ((t * 0.7).sin() > 0.85) as i32 as f32;
        let a = assets::get();
        if let Some(beacon) = a.sprite("beacon") {
            // The real beacon art as a dusk silhouette.
            let (bx, by) = (238.0, 108.0);
            let col = if flicker > 0.0 { 1 } else { 0 };
            beacon.draw_colored(col, 0, bx, by, 1.0, None, Color::new(0.3, 0.33, 0.48, 1.0));
            let l = vec2(bx, by) - beacon.anchor + beacon.light.unwrap_or(vec2(8.0, 13.0));
            if flicker > 0.0 {
                draw_rectangle(l.x - 2.0, l.y - 2.0, 4.0, 4.0, Color::new(1.0, 0.85, 0.4, 0.85));
                draw_circle(l.x, l.y, 12.0, Color::new(1.0, 0.85, 0.45, 0.15));
            }
        } else {
            draw_rectangle(232.0, 56.0, 12.0, 40.0, Color::from_hex(0x2a2f3d));
            draw_rectangle(230.0, 50.0, 16.0, 6.0, Color::from_hex(0x1f232e));
            draw_rectangle(234.0, 44.0, 8.0, 6.0, Color::new(1.0, 0.85, 0.4, 0.15 + flicker * 0.7));
            if flicker > 0.0 {
                draw_circle(238.0, 47.0, 12.0, Color::new(1.0, 0.85, 0.45, 0.15));
            }
        }
        // Distant dark beacons.
        for (x, y) in [(40.0, 104.0), (110.0, 106.0), (300.0, 105.0)] {
            draw_rectangle(x, y, 3.0, 6.0, Color::from_hex(0x2a2f3d));
        }
        // Little boat.
        let bob = (t * 1.5).sin().round();
        sprites::draw_sprite(SpriteKind::Boat, 90.0, 130.0 + bob, &SpriteParams { t, ..Default::default() });

        ui::ui_camera();
        self.present_rt();

        let sw = ui::sw();
        let sh = ui::sh();
        ui::text_centered("LANTERNFALL", sw / 2.0 + 3.0, sh * 0.16 + 3.0, 72, Color::new(0.0, 0.0, 0.0, 0.6));
        ui::text_centered("LANTERNFALL", sw / 2.0, sh * 0.16, 72, pal::ACCENT);
        ui::text_centered(tr("Relight the islands. Learn Rust."), sw / 2.0, sh * 0.16 + 76.0, 24, pal::TEXT);

        if self.slots.is_some() {
            // The slot picker covers the menu; only the backdrop and the title stay.
            return;
        }
        if self.title_settings.is_some() {
            // The settings panel covers the menu.
            return;
        }
        if let Some(path) = save::broken_save() {
            let msg = trf("Your save couldn't be read, so it was set aside: {path}", &[("path", &path.display())]);
            let w = ui::measure(&msg, 16) + 24.0;
            let y = Self::title_menu_top() - 44.0;
            ui::panel(Rect::new((sw - w) / 2.0, y, w, 30.0), pal::PANEL, pal::ERR);
            ui::text_centered(&msg, sw / 2.0, y + 6.0, 16, pal::ERR);
        }
        let tc = self.toolchain.lock().unwrap().clone();
        let (msg, color) = match tc {
            None => (tr("Checking for the Rust forge...").to_string(), pal::DIM),
            Some(runner::Toolchain::Ready { version, rustfmt: true }) => (trf("Forge ready: {version}", &[("version", &version)]), pal::OK),
            Some(runner::Toolchain::Ready { version, rustfmt: false }) => {
                (trf("Forge ready: {version}  (rustfmt missing: `rustup component add rustfmt`)", &[("version", &version)]), pal::WARN)
            }
            Some(_) => (tr("The Rust forge needs attention - press Enter for help.").to_string(), pal::ERR),
        };
        ui::text_centered(&msg, sw / 2.0, sh - 40.0, UI_FONT, color);
        if let Some(r) = self.update_notice_rect() {
            let hot = r.contains(vec2(ui::mouse().0, ui::mouse().1));
            ui::panel(r, if hot { pal::PANEL_LIGHT } else { pal::PANEL }, pal::ACCENT);
            ui::text_centered(&self.update_notice().unwrap_or_default(), sw / 2.0, r.y + 6.0, 16, pal::ACCENT);
        }
        ui::text_centered(tr("F11 fullscreen   H Rust setup help   L language"), sw / 2.0, sh - 18.0, 16, pal::FAINT);
        // The version, for bug reports (it's in the log too).
        ui::text_at(concat!("v", env!("CARGO_PKG_VERSION")), 12.0, sh - 22.0, 14, pal::FAINT);
    }

    /// "Version X is out!" when the update check found a newer release.
    fn update_notice(&self) -> Option<String> {
        let u = self.update.lock().unwrap();
        u.as_ref().map(|u| trf("Lanternfall {version} is out! Press U or click here to download it.", &[("version", &u.version)]))
    }

    /// The clickable panel holding the update notice, above the forge status line.
    fn update_notice_rect(&self) -> Option<Rect> {
        let msg = self.update_notice()?;
        let w = ui::measure(&msg, 16) + 24.0;
        Some(Rect::new(((ui::sw() - w) / 2.0).round(), ui::sh() - 80.0, w, 30.0))
    }

    /// Opens the new release's page in the browser (the title's update notice).
    fn open_update_page(&self) {
        if let Some(u) = self.update.lock().unwrap().as_ref() {
            open_url(&u.url);
            audio::play("ui_select");
        }
    }

    /// Where the title menu's first button starts.
    fn title_menu_top() -> f32 {
        (ui::sh() * 0.56).max(ui::sh() * 0.16 + 130.0)
    }

    /// The language button (globe + current language) in the title's top-right corner.
    fn lang_button_rect() -> Rect {
        let lang = i18n::current();
        let w = 44.0 + ui::measure(lang.native_name(), UI_FONT) + 30.0;
        Rect::new(ui::sw() - w - 16.0, 16.0, w, 40.0)
    }

    /// The title's menu buttons, language button and language list: draws them and handles
    /// mouse and keyboard. Returns the menu item chosen this frame.
    fn title_menu(&mut self) -> Option<TitleChoice> {
        let sw = ui::sw();
        let (mx, my) = ui::mouse();
        let mouse = vec2(mx, my);
        let moved = mouse_delta_position() != Vec2::ZERO;
        let clicked = is_mouse_button_pressed(MouseButton::Left);
        let pressed = |keys: &[KeyCode]| keys.iter().any(|k| is_key_pressed(*k));
        let up = pressed(&[KeyCode::Up, KeyCode::W, KeyCode::K]);
        let down = pressed(&[KeyCode::Down, KeyCode::S, KeyCode::J]);
        let enter = pressed(&[KeyCode::Enter, KeyCode::KpEnter, KeyCode::Space]);
        let cur = i18n::Lang::from_code(&self.progress.settings.language).unwrap_or(i18n::Lang::En);
        let set_lang = |game: &mut Self, lang: i18n::Lang| {
            if lang != cur {
                game.progress.settings.language = lang.code().into();
                save::save_settings(&game.progress.settings);
            }
            audio::play("ui_toggle");
        };

        // ---- menu buttons ----
        let (bw, bh, gap) = (280.0, 46.0, 12.0);
        let top = Self::title_menu_top();
        let mut chosen = None;
        let menu_open = self.lang_menu.is_some();
        for (i, label) in TITLE_ITEMS.iter().enumerate() {
            let r = Rect::new(((sw - bw) / 2.0).round(), top + i as f32 * (bh + gap), bw, bh);
            if !menu_open && moved && r.contains(mouse) && self.title_sel != i {
                self.title_sel = i;
                audio::play("ui_move");
            }
            // Only the highlighted item is drawn as primary, so the keyboard focus is clear.
            if ui::button(r, tr(label), true, i == self.title_sel) && !menu_open {
                chosen = Some(i);
            }
        }
        if !menu_open {
            if up {
                self.title_sel = (self.title_sel + TITLE_ITEMS.len() - 1) % TITLE_ITEMS.len();
                audio::play("ui_move");
            }
            if down {
                self.title_sel = (self.title_sel + 1) % TITLE_ITEMS.len();
                audio::play("ui_move");
            }
            if enter {
                chosen = Some(self.title_sel);
            }
            if is_key_pressed(KeyCode::L) {
                set_lang(self, cur.cycle(1));
            }
        }

        // ---- language button ----
        let lb = Self::lang_button_rect();
        let hot = lb.contains(mouse) || menu_open;
        ui::panel(lb, if hot { pal::PANEL_LIGHT } else { pal::PANEL }, if hot { pal::ACCENT } else { pal::BORDER });
        draw_globe(lb.x + 22.0, lb.y + lb.h / 2.0, 11.0, if hot { pal::ACCENT } else { pal::TEXT });
        let ty = lb.y + (lb.h - ui::line_h(UI_FONT)) / 2.0;
        ui::text_at(cur.native_name(), lb.x + 42.0, ty, UI_FONT, pal::TEXT);
        // A small "opens a list" caret.
        let (cx, cy) = (lb.x + lb.w - 16.0, lb.y + lb.h / 2.0);
        let flip = if menu_open { -1.0 } else { 1.0 };
        draw_triangle(vec2(cx - 5.0, cy - 2.5 * flip), vec2(cx + 5.0, cy - 2.5 * flip), vec2(cx, cy + 3.5 * flip), pal::DIM);
        if lb.contains(mouse) && clicked {
            self.lang_menu = if menu_open { None } else { Some(cur as usize) };
            audio::play(if menu_open { "ui_back" } else { "ui_select" });
            return None;
        }

        // ---- language list ----
        if let Some(mut sel) = self.lang_menu {
            let langs = i18n::Lang::ALL;
            let ih = 36.0;
            let w = langs.iter().map(|l| ui::measure(l.native_name(), UI_FONT)).fold(lb.w, |a, b| a.max(b + 48.0));
            let list = Rect::new(lb.x + lb.w - w, lb.y + lb.h + 6.0, w, ih * langs.len() as f32 + 8.0);
            ui::panel(list, pal::PANEL, pal::ACCENT);
            if pressed(&[KeyCode::Up, KeyCode::W, KeyCode::K]) {
                sel = (sel + langs.len() - 1) % langs.len();
                audio::play("ui_move");
            }
            if pressed(&[KeyCode::Down, KeyCode::S, KeyCode::J]) {
                sel = (sel + 1) % langs.len();
                audio::play("ui_move");
            }
            let mut pick = enter.then_some(sel);
            for (i, lang) in langs.iter().enumerate() {
                let r = Rect::new(list.x + 4.0, list.y + 4.0 + i as f32 * ih, list.w - 8.0, ih);
                if r.contains(mouse) {
                    if moved {
                        sel = i;
                    }
                    if clicked {
                        pick = Some(i);
                    }
                }
                if i == sel {
                    draw_rectangle(r.x, r.y, r.w, r.h, pal::PANEL_LIGHT);
                }
                if *lang == cur {
                    // The language in use: an accent bar, like a selected settings row.
                    draw_rectangle(r.x, r.y + 4.0, 3.0, r.h - 8.0, pal::ACCENT);
                }
                let color = if *lang == cur { pal::ACCENT } else { pal::TEXT };
                ui::text_at(lang.native_name(), r.x + 16.0, r.y + (ih - ui::line_h(UI_FONT)) / 2.0, UI_FONT, color);
            }
            self.lang_menu = Some(sel);
            if let Some(i) = pick {
                set_lang(self, langs[i]);
                self.lang_menu = None;
            } else if is_key_pressed(KeyCode::Escape) || (clicked && !list.contains(mouse)) {
                self.lang_menu = None;
                audio::play("ui_back");
            }
            return None;
        }

        match chosen {
            Some(0) => Some(TitleChoice::Play),
            Some(1) => Some(TitleChoice::Settings),
            Some(2) => Some(TitleChoice::Quit),
            _ => None,
        }
    }

    /// Input for the slot picker. Returns true when a game was started.
    fn update_slots(&mut self) -> bool {
        let Some(menu) = self.slots.as_mut() else { return false };
        let n = save::SLOTS;
        let old = menu.sel;
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::K) {
            menu.sel = menu.sel.saturating_sub(1);
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::J) {
            menu.sel = (menu.sel + 1).min(n - 1);
        }
        for (i, k) in [KeyCode::Key1, KeyCode::Key2, KeyCode::Key3].into_iter().enumerate().take(n) {
            if is_key_pressed(k) {
                menu.sel = i;
            }
        }
        let mut play = is_key_pressed(KeyCode::Enter) || is_key_pressed(KeyCode::Space);
        let mut erase = is_key_pressed(KeyCode::Delete) || is_key_pressed(KeyCode::Backspace) || is_key_pressed(KeyCode::X);
        let (mx, my) = ui::mouse();
        let moved = mouse_delta_position() != Vec2::ZERO;
        for (i, r) in slot_rects().into_iter().enumerate() {
            let erase_r = Rect::new(r.x + r.w - 96.0, r.y + r.h - 34.0, 84.0, 26.0);
            if r.contains(vec2(mx, my)) {
                if moved {
                    menu.sel = i;
                }
                if is_mouse_button_pressed(MouseButton::Left) {
                    menu.sel = i;
                    if save::slot_summary(i + 1).is_some() && erase_r.contains(vec2(mx, my)) {
                        erase = true;
                    } else {
                        play = true;
                    }
                }
            }
        }
        if menu.sel != old {
            menu.confirm_erase = None;
            audio::play("ui_move");
        }
        let slot = menu.sel + 1;
        if erase && save::slot_summary(slot).is_some() {
            if menu.confirming(menu.sel) {
                save::wipe_slot(slot);
                menu.confirm_erase = None;
                audio::play("ui_back");
            } else {
                menu.confirm_erase = Some((menu.sel, get_time()));
                audio::play("ui_select");
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            audio::play("ui_back");
            if menu.confirm_erase.take().is_none() {
                self.slots = None;
            }
            return false;
        }
        if play {
            self.slots = None;
            save::set_slot(slot);
            audio::play("ui_select");
            if Progress::exists() { self.continue_game() } else { self.new_game() }
            return true;
        }
        false
    }

    /// The save-slot picker, drawn over the title.
    fn draw_slots(&self) {
        let Some(menu) = &self.slots else { return };
        let sw = ui::sw();
        let rects = slot_rects();
        ui::text_centered(tr("Choose a save"), sw / 2.0, rects[0].y - 40.0, 24, pal::TEXT);
        let total = self.content.ordered_challenges().len();
        for (i, r) in rects.iter().enumerate() {
            let sel = i == menu.sel;
            let summary = save::slot_summary(i + 1);
            let confirming = menu.confirming(i);
            let border = if confirming { pal::ERR } else if sel { pal::ACCENT } else { pal::BORDER };
            ui::panel(*r, if sel { pal::PANEL_LIGHT } else { pal::PANEL }, border);
            let (x, y) = (r.x + 18.0, r.y + 12.0);
            ui::text_at(&trf("Slot {n}", &[("n", &(i + 1))]), x, y, UI_FONT, if sel { pal::ACCENT } else { pal::DIM });
            let x2 = x + ui::measure(&trf("Slot {n}", &[("n", &0)]), UI_FONT) + 24.0;
            match &summary {
                None => {
                    ui::text_at(tr("Empty - start a new journey"), x2, y, UI_FONT, pal::TEXT);
                }
                Some(s) if s.broken => {
                    ui::text_at(tr("Unreadable save (it will be set aside)"), x2, y, UI_FONT, pal::ERR);
                }
                Some(s) => {
                    let island = self.content.island(&s.island).map_or(s.island.as_str(), |d| d.name.as_str());
                    ui::text_at(island, x2, y, UI_FONT, pal::TEXT);
                    let mut line = trf("{done} / {total} challenges", &[("done", &s.completed.min(total)), ("total", &total)]);
                    if let Some(a) = s.age_secs {
                        line += &format!("   -   {}", ago(a));
                    }
                    ui::text_at(&line, x2, y + 28.0, 16, pal::DIM);
                }
            }
            if summary.is_some() {
                let erase_r = Rect::new(r.x + r.w - 96.0, r.y + r.h - 34.0, 84.0, 26.0);
                let hover = ui::mouse_in(erase_r);
                let color = if confirming || hover { pal::ERR } else { pal::FAINT };
                ui::text_centered(if confirming { tr("Sure?") } else { tr("Erase") }, erase_r.x + erase_r.w / 2.0, erase_r.y + 4.0, 16, color);
            }
        }
        let last = rects[rects.len() - 1];
        let (hint, color) = match menu.confirm_erase {
            Some((i, _)) if menu.confirming(i) => {
                (trf("Press Delete again to erase slot {n} for good  (Esc: keep it)", &[("n", &(i + 1))]), pal::ERR)
            }
            _ => (tr("[Enter] Play   [Del] Erase   [Esc] Back").to_string(), pal::DIM),
        };
        ui::text_centered(&hint, sw / 2.0, last.y + last.h + 22.0, UI_FONT, color);
    }

    /// Help for installing or fixing Rust, shown over the title screen.
    fn draw_setup(&self) {
        let sw = ui::sw();
        let sh = ui::sh();
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.06, 0.8));
        let w = (sw - 80.0).min(860.0);
        let h = (sh - 80.0).min(560.0);
        let r = Rect::new(((sw - w) / 2.0).round(), ((sh - h) / 2.0).round(), w, h);
        ui::panel(r, pal::PANEL, pal::ACCENT);
        let tc = self.toolchain.lock().unwrap().clone();
        let (title, body) = setup_text(tc.as_ref());
        ui::text_at(title, r.x + 24.0, r.y + 18.0, 28, pal::ACCENT);
        let cols = ((w - 48.0) / ui::char_w(UI_FONT)) as usize;
        let lines = ui::layout_rich(&body, cols, pal::TEXT);
        ui::draw_rich(&lines, Rect::new(r.x + 24.0, r.y + 64.0, w - 48.0, h - 120.0), 0.0, UI_FONT);
        let keys = tr("[O] open rustup.rs   [R] check again   [Enter] play anyway   [Esc] back");
        ui::text_centered(keys, r.x + w / 2.0, r.y + h - 40.0, UI_FONT, pal::DIM);
    }
}

/// A globe: the widely recognised "language" symbol.
fn draw_globe(x: f32, y: f32, r: f32, color: Color) {
    draw_circle_lines(x, y, r, 2.0, color);
    draw_ellipse_lines(x, y, r * 0.42, r, 0.0, 1.5, color);
    draw_line(x - r, y, x + r, y, 1.5, color);
    draw_line(x, y - r, x, y + r, 1.5, color);
    // Two parallels, a little shorter than the equator.
    let k = r * 0.5;
    let half = (r * r - k * k).sqrt();
    draw_line(x - half, y - k, x + half, y - k, 1.5, color);
    draw_line(x - half, y + k, x + half, y + k, 1.5, color);
}

fn spawn_toolchain_check(slot: &Arc<Mutex<Option<runner::Toolchain>>>, recheck: bool) {
    let slot = slot.clone();
    std::thread::spawn(move || {
        // Debug hook (LF_TOOLCHAIN=missing|old|nolinker) to see the setup help screen.
        let t = match std::env::var("LF_TOOLCHAIN").as_deref() {
            Ok("missing") => runner::Toolchain::Missing,
            Ok("nodefault") => runner::Toolchain::NoDefault {
                detail: "error: rustup could not choose a version of rustc to run, because one wasn't specified explicitly, and no default is configured.\nhelp: run 'rustup default stable' to download the latest stable release of Rust and set it as your default toolchain.".into(),
            },
            Ok("old") => runner::Toolchain::TooOld { version: "rustc 1.70.0 (90c541806 2023-05-31)".into() },
            Ok("nolinker") => runner::Toolchain::NoLinker {
                version: "rustc 1.99.1".into(),
                detail: "error: linker `link.exe` not found
  |
  = note: program not found".into(),
            },
            _ => runner::check_toolchain(recheck),
        };
        log::info(&format!("toolchain: {t:?}"));
        *slot.lock().unwrap() = Some(t);
    });
}

/// Title and body (rich text) of the Rust setup help screen.
fn setup_text(tc: Option<&runner::Toolchain>) -> (&'static str, String) {
    let (maj, min) = runner::MIN_RUST;
    let linker_help = if cfg!(windows) {
        tr("On Windows, Rust uses Microsoft's C++ build tools to link programs. Run the rustup installer again and let it install them, or install **Visual Studio Build Tools** with the **Desktop development with C++** workload.")
    } else if cfg!(target_os = "macos") {
        tr("On macOS, install Apple's command line tools: run `xcode-select --install` in Terminal.")
    } else {
        tr("On Linux, install a C compiler and linker, e.g. `sudo apt install build-essential` (Debian/Ubuntu) or `sudo dnf install gcc` (Fedora).")
    };
    match tc {
        None => (tr("Checking the Rust forge..."), tr("Looking for `rustc` on this computer. One moment.").into()),
        Some(runner::Toolchain::Ready { version, rustfmt }) => (
            tr("The Rust forge is ready"),
            trf("Found **{version}**. Everything you need to play is installed.{extra}\n\nPress Enter to play.", &[
                ("version", version),
                ("extra", &if *rustfmt { "" } else { tr("\n\nOptional: the **Format** tool needs rustfmt. Run `rustup component add rustfmt` to add it.") }),
            ]),
        ),
        Some(runner::Toolchain::Missing) => (
            tr("Lanternfall needs Rust installed"),
            trf(
                "Every puzzle in Lanternfall is real Rust: the game compiles your code with the real Rust compiler, so it has to be installed on this computer. It's free and takes a few minutes.\n\n\
                 **1.** Open **https://rustup.rs** (press O) and follow its steps. The defaults are fine.\n\
                 **2.** Come back here and press R to check again. If it still isn't found, restart Lanternfall.\n\n\
                 Lanternfall needs Rust {maj}.{min} or newer. {linker_help}\n\n\
                 You can explore without Rust, but you won't be able to run your code.",
                &[("maj", &maj), ("min", &min), ("linker_help", &linker_help)],
            ),
        ),
        Some(runner::Toolchain::NoDefault { detail }) => (
            tr("Rust needs one more step"),
            // One line, so the translation check finds it (see i18n.rs).
            trf("rustup is installed, but it hasn't downloaded a Rust version to use yet.\n\nOpen a terminal (on Windows: Command Prompt or PowerShell) and run:\n\n```\nrustup default stable\n```\n\nWhen it finishes, press R to check again. What rustup said:\n\n```\n{detail}\n```", &[(
                "detail", detail,
            )]),
        ),
        Some(runner::Toolchain::TooOld { version }) => (
            tr("Your Rust is too old"),
            trf(
                "Found **{version}**, but the puzzles need Rust **{maj}.{min}** or newer (edition 2024).\n\n\
                 Run `rustup update` in a terminal, then press R to check again.",
                &[("version", version), ("maj", &maj), ("min", &min)],
            ),
        ),
        Some(runner::Toolchain::NoLinker { version, detail }) => (
            tr("Rust can't build programs yet"),
            trf(
                "Found **{version}**, but it couldn't link a test program - a C linker is missing.\n\n{linker_help}\n\n\
                 Then press R to check again. What the compiler said:\n\n```\n{detail}\n```",
                &[("version", version), ("linker_help", &linker_help), ("detail", detail)],
            ),
        ),
    }
}

/// Open a web page in the player's browser.
fn open_url(url: &str) {
    let r = if cfg!(windows) {
        // No console window: `cmd` would otherwise flash one.
        runner::command("cmd").args(["/C", "start", "", url]).spawn()
    } else if cfg!(target_os = "macos") {
        std::process::Command::new("open").arg(url).spawn()
    } else {
        std::process::Command::new("xdg-open").arg(url).spawn()
    };
    if let Err(e) = r {
        log::warn(&format!("couldn't open {url}: {e}"));
    }
}

fn draw_fatal(msg: &str) {
    clear_background(pal::BG);
    ui::text_at(tr("Lanternfall couldn't start"), 30.0, 30.0, 32, pal::ERR);
    let lines = ui::layout_rich(msg, ((ui::sw() - 60.0) / ui::char_w(UI_FONT)) as usize, pal::TEXT);
    ui::draw_rich(&lines, Rect::new(30.0, 80.0, ui::sw() - 60.0, ui::sh() - 100.0), 0.0, UI_FONT);
}

/// Debug hooks for automated screenshots. See DESIGN.md.
struct Debug {
    shot: Option<String>,
    frames: u32,
    wait_for_run: bool,
}

fn apply_debug_env(game: &mut Game) -> Debug {
    let env = |k: &str| std::env::var(k).ok();
    // Debug runs go straight to the title (or their scene) unless they ask for the splash.
    if env("LF_SCENE").as_deref() == Some("splash") {
        if let Some(t) = env("LF_SPLASH_T").and_then(|v| v.parse().ok()) {
            game.mode = Mode::Splash(t);
        }
    } else if ["LF_SCENE", "LF_ISLAND", "LF_SHOT"].iter().any(|k| env(k).is_some()) {
        game.mode = Mode::Title;
    }
    // Save slot: LF_SLOT=2.
    if let Some(n) = env("LF_SLOT").and_then(|v| v.parse().ok()) {
        save::set_slot(n);
    }
    // Code font: LF_CODE_FONT="JetBrains Mono", LF_CODE_FONT_WEIGHT=700, LF_CODE_FONT_SIZE=24.
    if let Some(l) = env("LF_LANG").and_then(|l| i18n::Lang::from_code(&l)) {
        game.progress.settings.language = l.code().into();
        game.sync_language();
    }
    if let Some(f) = env("LF_CODE_FONT") {
        game.progress.settings.code_font = f;
    }
    if let Some(w) = env("LF_CODE_FONT_WEIGHT").and_then(|v| v.parse().ok()) {
        game.progress.settings.code_font_weight = w;
    }
    if let Some(sz) = env("LF_CODE_FONT_SIZE").and_then(|v| v.parse().ok()) {
        game.progress.settings.code_font_size = sz;
    }
    if let Some(scale) = env("LF_UI_SCALE").and_then(|v| v.parse().ok()) {
        game.progress.settings.ui_scale = scale;
    }
    if env("LF_VIM").is_some() {
        game.progress.settings.vim = true;
    }
    if env("LF_MAXIMIZED").is_some() {
        game.progress.settings.editor_maximized = true;
    }
    if let Some(done) = env("LF_DONE") {
        for c in game.content.ordered_challenges() {
            if done == "all" || done.split(',').any(|d| d.trim() == c.id) {
                game.progress.completed.insert(c.id.clone());
            }
        }
    }
    let island = env("LF_ISLAND");
    let scene = env("LF_SCENE").unwrap_or_default();
    let mut wait_for_run = false;
    if !["title", "setup", "slots", "splash", "title_settings", "title_lang"].contains(&scene.as_str()) && (island.is_some() || !scene.is_empty()) {
        let id = island.unwrap_or_else(|| game.content.first_island().id.clone());
        // Skip intros unless explicitly testing dialogue.
        if scene != "dialogue" {
            game.progress.seen.insert(format!("island:{id}"));
        }
        game.load_island(&id);
        if let Some(pos) = env("LF_POS") {
            let v: Vec<f32> = pos.split(',').filter_map(|s| s.trim().parse().ok()).collect();
            if v.len() == 2 {
                game.player.pos = tile_center(v[0] as i32, v[1] as i32);
                game.ferrous.pos = game.ferrous_spot(game.player.pos);
            }
        }
    }
    if let Some(id) = scene.strip_prefix("coding:") {
        game.handle_after(After::OpenChallenge(id.to_string()));
        wait_for_run = env("LF_RUN").is_some();
    } else if scene == "codex" {
        game.mode = Mode::Codex(Codex::new());
    } else if let Some(id) = scene.strip_prefix("unlock:") {
        game.handle_after(After::Unlock(vec![id.to_string()], Box::new(After::Nothing)));
    } else if scene == "credits" {
        game.handle_after(After::Credits);
    } else if scene == "pause" {
        game.mode = Mode::Pause(PauseMenu::new());
    } else if scene == "setup" {
        game.setup = true;
    } else if scene == "slots" {
        game.slots = Some(SlotMenu::new());
    } else if scene == "title_settings" {
        game.title_settings = Some(PauseMenu::title_settings());
    } else if scene == "title_lang" {
        game.lang_menu = Some(0);
    } else if scene == "settings" {
        game.mode = Mode::Pause(PauseMenu::settings());
    }
    Debug { shot: env("LF_SHOT"), frames: 0, wait_for_run }
}

#[macroquad::main(window_conf)]
async fn main() {
    log::init();
    // Old build files (the build cache's old folder, challenges not built in weeks).
    std::thread::spawn(save::clean_build_cache);
    // The interface language must be set before the content (and any text) loads.
    let lang = i18n::Lang::from_code(&save::load_settings().language).unwrap_or(i18n::Lang::En);
    if let Some(root) = Content::find_root() {
        i18n::set_root(&root);
        i18n::set(lang, &root);
    }
    let content = match Content::load(lang).inspect_err(|e| log::error(&format!("content failed to load: {e}"))) {
        Ok(c) => c,
        Err(e) if std::env::var("LF_SHOT").is_ok() => {
            // Debug runs shouldn't hang on broken content.
            eprintln!("content failed to load: {e}");
            std::process::exit(1);
        }
        Err(e) => loop {
            draw_fatal(&e);
            next_frame().await;
        },
    };
    assets::init();
    let mut game = Game::new(content);
    audio::init(&game.progress.settings).await;
    let mut debug = apply_debug_env(&mut game);
    prevent_quit();

    loop {
        game.frame();

        if let Some(path) = &debug.shot {
            debug.frames += 1;
            let ready = if debug.wait_for_run {
                matches!(&game.mode, Mode::Coding(c) if c.has_result()) || debug.frames > 3000
            } else {
                debug.frames > std::env::var("LF_FRAMES").ok().and_then(|f| f.parse().ok()).unwrap_or(45)
            };
            if ready {
                get_screen_data().export_png(path);
                break;
            }
        }

        if is_quit_requested() || game.quit {
            // Keep the last few seconds of typing (the editor autosaves every 2 s).
            if let Mode::Coding(c) = &mut game.mode {
                c.save_now();
            }
            save::save_settings(&game.progress.settings);
            if !game.in_menus() {
                game.progress.save();
            }
            // Don't leave a player's program (or rustc) running after the game is gone.
            runner::shutdown();
            break;
        }
        next_frame().await;
    }
}
