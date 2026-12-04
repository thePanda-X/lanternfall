//! Pause menu (Esc while exploring): resume, settings (audio, gameplay, editor tools),
//! codex, and save & quit. Keyboard (arrows/WASD, Enter, Esc) and mouse both work.

use crate::audio;
use crate::content::Content;
use crate::i18n::{Lang, n_, tr, trf};
use crate::input::FrameInput;
use crate::editor::VIM_ACTIONS;
use crate::input::Ev;
use crate::save::{Progress, Settings};
use crate::ui::{self, UI_FONT, pal};
use macroquad::prelude::*;

pub enum PauseEvent {
    None,
    Resume,
    Codex,
    Title,
    /// Settings changed: save them and apply them to audio.
    SettingsChanged,
}

#[derive(PartialEq)]
enum Page {
    Main,
    Settings,
}

pub struct PauseMenu {
    page: Page,
    sel: usize,
    scroll: f32,
    /// Opened straight on settings (the editor's F2): leaving settings closes the menu.
    settings_only: bool,
    /// Recording a new vim key: (action id or "leader", tokens typed so far).
    capture: Option<(String, Vec<String>)>,
    /// A short explanation shown in the header (e.g. why a choice can't change).
    note: Option<(String, f64)>,
    /// Opened from the title screen: no game is loaded, so the save's editor upgrades are hidden.
    from_title: bool,
}

#[derive(Clone, Copy, PartialEq)]
enum Volume {
    Master,
    Music,
    Ambience,
    Effects,
    Voices,
}

enum Row {
    Header(&'static str),
    Slider(&'static str, Volume),
    Toggle(String, String, String), // label, setting id, description
    Language,
    TextSpeed,
    UiScale,
    /// Code font family / weight / size, and a sample of it.
    FontFamily,
    FontWeight,
    FontSize,
    FontPreview,
    Locked,
    /// The vim leader key.
    Leader,
    /// A vim mapping: (action id, label).
    Binding(&'static str, &'static str),
    Back,
}

const MAIN_ITEMS: [&str; 4] = [n_("Resume"), n_("Settings"), n_("Codex"), n_("Save & quit to title")];
const SPEEDS: [&str; 4] = [n_("Slow"), n_("Normal"), n_("Fast"), n_("Instant")];
/// UI scale choices in percent (0 = automatic).
const SCALES: [u16; 7] = [0, 75, 100, 125, 150, 175, 200];

fn volume_mut(s: &mut Settings, v: Volume) -> &mut f32 {
    match v {
        Volume::Master => &mut s.master_volume,
        Volume::Music => &mut s.music_volume,
        Volume::Ambience => &mut s.ambience_volume,
        Volume::Effects => &mut s.sfx_volume,
        Volume::Voices => &mut s.voice_volume,
    }
}

fn toggle_on(progress: &Progress, id: &str) -> bool {
    match id {
        "vim" => progress.settings.vim,
        "typing_sounds" => progress.settings.typing_sounds,
        "fullscreen" => progress.settings.fullscreen,
        "check_updates" => progress.settings.check_updates,
        _ => !progress.settings.disabled.contains(id),
    }
}

fn flip(progress: &mut Progress, id: &str) {
    match id {
        "vim" => progress.settings.vim = !progress.settings.vim,
        "typing_sounds" => progress.settings.typing_sounds = !progress.settings.typing_sounds,
        "check_updates" => progress.settings.check_updates = !progress.settings.check_updates,
        "fullscreen" => {
            progress.settings.fullscreen = !progress.settings.fullscreen;
            set_fullscreen(progress.settings.fullscreen);
        }
        _ => {
            if !progress.settings.disabled.remove(id) {
                progress.settings.disabled.insert(id.to_string());
            }
        }
    }
}

/// The effective mapping for an action (the player's, or the default).
fn binding_of(progress: &Progress, id: &str) -> String {
    progress
        .settings
        .vim_keys
        .get(id)
        .cloned()
        .or_else(|| VIM_ACTIONS.iter().find(|a| a.0 == id).map(|a| a.3.to_string()))
        .unwrap_or_default()
}

/// Whether another action's mapping is the same, or one is the start of the other
/// (`<leader>g` would always fire before `<leader>gd` could be typed).
fn binding_clash(progress: &Progress, id: &str) -> bool {
    let leader = &progress.settings.vim_leader;
    let mine = crate::editor::key_tokens(&binding_of(progress, id), leader);
    !mine.is_empty()
        && VIM_ACTIONS.iter().any(|a| {
            let other = crate::editor::key_tokens(&binding_of(progress, a.0), leader);
            a.0 != id && !other.is_empty() && (mine.starts_with(&other) || other.starts_with(&mine))
        })
}

/// Step through `n` choices from `i`: arrows stop at the ends, Enter (delta 0) wraps around.
/// None when nothing changes.
fn step(i: usize, n: usize, delta: i32) -> Option<usize> {
    if n == 0 {
        return None;
    }
    let next = if delta == 0 { (i + 1) % n } else { (i as i32 + delta).clamp(0, n as i32 - 1) as usize };
    (next != i).then_some(next)
}

/// Split `text` into lines no wider than `width` at `size`: at spaces, and inside words that
/// are too long on their own (such as a folder path).
fn wrap_text(text: &str, width: f32, size: u16) -> Vec<String> {
    let fits = |s: &str| ui::measure(s, size) <= width;
    let mut lines = vec![];
    let mut line = String::new();
    for word in text.split(' ') {
        let candidate = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if fits(&candidate) {
            line = candidate;
            continue;
        }
        if !line.is_empty() {
            lines.push(std::mem::take(&mut line));
        }
        // Break a word that's too wide by itself, preferring path separators.
        let mut rest = word.to_string();
        while !fits(&rest) {
            let chars: Vec<char> = rest.chars().collect();
            let mut cut = (1..chars.len()).rev().find(|&i| fits(&chars[..i].iter().collect::<String>())).unwrap_or(1);
            if let Some(sep) = (1..cut).rev().find(|&i| matches!(chars[i - 1], '\\' | '/')) {
                cut = sep;
            }
            lines.push(chars[..cut].iter().collect());
            rest = chars[cut..].iter().collect();
        }
        line = rest;
    }
    if !line.is_empty() {
        lines.push(line);
    }
    lines
}

/// Where a stepped choice is (index, count); None when it wraps around (always movable).
fn choice_bounds(row: &Row, progress: &Progress) -> Option<(usize, usize)> {
    let s = &progress.settings;
    match row {
        Row::TextSpeed => Some((s.text_speed.min(3) as usize, SPEEDS.len())),
        Row::UiScale => Some((SCALES.iter().position(|&v| v == s.ui_scale).unwrap_or(0), SCALES.len())),
        Row::FontFamily => {
            let faces = crate::fonts::faces()?;
            let mut names = vec![String::new()];
            names.extend(crate::fonts::families(&faces));
            Some((names.iter().position(|n| *n == s.code_font).unwrap_or(0), names.len()))
        }
        Row::FontWeight => {
            let faces = crate::fonts::faces().unwrap_or_default();
            let ws = crate::fonts::weights(&faces, &s.code_font);
            let cur = crate::fonts::pick(&faces, &s.code_font, s.code_font_weight).map_or(400, |f| f.weight);
            Some((ws.iter().position(|w| *w == cur).unwrap_or(0), ws.len().max(1)))
        }
        Row::FontSize => {
            let (lo, hi) = (*crate::fonts::SIZES.start(), *crate::fonts::SIZES.end());
            Some(((s.code_font_size.clamp(lo, hi) - lo) as usize, (hi - lo + 1) as usize))
        }
        _ => None,
    }
}

/// A `<  value  >` choice: draws it in `area` and returns -1 / +1 when an arrow was clicked.
/// Arrows that can't move (at either end of the list) are dimmed and ignore clicks.
fn chooser(area: Rect, label: &str, selected: bool, bounds: Option<(usize, usize)>, mouse: Vec2, clicked: bool) -> i32 {
    let (can_l, can_r) = match bounds {
        Some((i, n)) => (i > 0, i + 1 < n),
        None => (true, true),
    };
    let aw = 30.0;
    let left = Rect::new(area.x, area.y, aw, area.h);
    let right = Rect::new(area.x + area.w - aw, area.y, aw, area.h);
    let mut delta = 0;
    for (r, can, dir) in [(left, can_l, -1), (right, can_r, 1)] {
        let hot = can && r.contains(mouse);
        if hot {
            draw_rectangle(r.x, r.y, r.w, r.h, pal::PANEL_LIGHT);
        }
        let color = if !can { pal::FAINT } else if hot || selected { pal::ACCENT } else { pal::DIM };
        let (cx, cy, s) = (r.x + r.w / 2.0, r.y + r.h / 2.0, 6.0);
        let d = dir as f32;
        draw_triangle(vec2(cx + d * s, cy), vec2(cx - d * s * 0.6, cy - s), vec2(cx - d * s * 0.6, cy + s), color);
        if hot && clicked {
            delta = dir;
        }
    }
    // The value, centered between the arrows and cut to fit.
    let room = area.w - 2.0 * aw - 8.0;
    let mut text: String = label.to_string();
    while !text.is_empty() && ui::measure(&text, UI_FONT) > room {
        text.pop();
    }
    let ty = area.y + (area.h - ui::line_h(UI_FONT)) / 2.0;
    ui::text_centered(&text, area.x + area.w / 2.0, ty, UI_FONT, if selected { pal::ACCENT } else { pal::DIM });
    delta
}

impl PauseMenu {
    /// Record keys for a vim mapping (or the leader). Returns true when a setting changed.
    fn capture_keys(&mut self, input: &FrameInput, progress: &mut Progress) -> bool {
        let Some((target, toks)) = self.capture.as_mut() else { return false };
        let leader = progress.settings.vim_leader.clone();
        for &ev in &input.events {
            match ev {
                Ev::Key(KeyCode::Escape, _) => {
                    self.capture = None;
                    audio::play("ui_back");
                    return false;
                }
                Ev::Key(KeyCode::Backspace, _) => {
                    toks.pop();
                }
                Ev::Key(KeyCode::Enter | KeyCode::KpEnter, _) if target != "leader" => {
                    let seq = toks.concat();
                    let id = target.clone();
                    self.capture = None;
                    if seq.is_empty() {
                        return false;
                    }
                    let default = VIM_ACTIONS.iter().find(|a| a.0 == id).map(|a| a.3).unwrap_or("");
                    if seq == default {
                        progress.settings.vim_keys.remove(&id);
                    } else {
                        progress.settings.vim_keys.insert(id, seq);
                    }
                    audio::play("ui_toggle");
                    return true;
                }
                Ev::Char(c) if target == "leader" => {
                    progress.settings.vim_leader = c.to_string();
                    self.capture = None;
                    audio::play("ui_toggle");
                    return true;
                }
                Ev::Char(c) => toks.push(if c.to_string() == leader {
                    "<leader>".to_string()
                } else if c == ' ' {
                    "<Space>".to_string()
                } else {
                    c.to_string()
                }),
                Ev::Key(..) => {
                    if let Some(t) = crate::editor::key_token(ev) {
                        if t.starts_with("<C-") {
                            toks.push(t);
                        }
                    }
                }
            }
        }
        false
    }

    /// The main page with item `sel` selected (e.g. back from the codex).
    pub fn at(sel: usize) -> Self {
        PauseMenu { sel, ..Self::new() }
    }

    pub fn new() -> Self {
        PauseMenu { page: Page::Main, sel: 0, scroll: 0.0, settings_only: false, capture: None, note: None, from_title: false }
    }

    /// Open directly on the settings page.
    pub fn settings() -> Self {
        // Debug hook (LF_SETTINGS_END): open scrolled to the bottom, for screenshots.
        let scroll = std::env::var("LF_SETTINGS_END").map(|v| v.parse().unwrap_or(1e6)).unwrap_or(0.0);
        crate::fonts::rescan();
        PauseMenu { page: Page::Settings, sel: 1, scroll, settings_only: false, capture: None, note: None, from_title: false }
    }

    /// Settings only (from the code editor): Back/Esc closes the panel.
    pub fn settings_only() -> Self {
        PauseMenu { settings_only: true, ..Self::settings() }
    }

    /// Settings from the title screen: Back/Esc closes the panel, and the upgrades (which
    /// belong to a save) aren't listed.
    pub fn title_settings() -> Self {
        PauseMenu { from_title: true, ..Self::settings_only() }
    }

    fn rows(&self, content: &Content, progress: &Progress) -> Vec<Row> {
        crate::fonts::start_scan();
        let mut rows = vec![
            Row::Header(n_("Language")),
            Row::Language,
            Row::Header(n_("Audio")),
            Row::Slider(n_("Master volume"), Volume::Master),
            Row::Slider(n_("Music"), Volume::Music),
            Row::Slider(n_("Ambience (sea)"), Volume::Ambience),
            Row::Slider(n_("Effects"), Volume::Effects),
            Row::Slider(n_("Voices"), Volume::Voices),
            Row::Toggle(tr("Typing sounds").into(), "typing_sounds".into(), tr("Soft clicks while you type in the editor.").into()),
            Row::Header(n_("Display")),
            Row::UiScale,
            Row::Toggle(tr("Fullscreen").into(), "fullscreen".into(), tr("Fill the whole screen. F11 toggles it anywhere.").into()),
            Row::Header(n_("Gameplay")),
            Row::TextSpeed,
            Row::Toggle(
                tr("Check for updates").into(),
                "check_updates".into(),
                tr("When the game starts, ask GitHub whether a newer version is out. Nothing about you or your saves is sent.").into(),
            ),
            Row::Header(n_("Editor font")),
            Row::FontFamily,
            Row::FontWeight,
            Row::FontSize,
            Row::FontPreview,
            Row::Header(n_("Editor tools")),
            Row::Toggle(tr("Vim mode").into(), "vim".into(), tr("Vim keybindings in the code editor.").into()),
        ];
        for u in content.upgrades.iter().filter(|_| !self.from_title) {
            if progress.is_done(&u.after) {
                rows.push(Row::Toggle(u.name.clone(), u.id.clone(), u.summary.clone()));
            } else {
                rows.push(Row::Locked);
            }
        }
        if progress.settings.vim {
            // Mappings for the editor actions the player has unlocked.
            rows.push(Row::Header(n_("Vim keybindings")));
            rows.push(Row::Leader);
            let unlocked = |feature: &str| content.upgrades.iter().any(|u| u.id == feature && progress.is_done(&u.after));
            for (id, label, feature, _) in VIM_ACTIONS {
                if feature.is_none_or(unlocked) {
                    rows.push(Row::Binding(id, label));
                }
            }
        }
        rows.push(Row::Back);
        rows
    }

    pub fn frame(&mut self, input: &FrameInput, content: &Content, progress: &mut Progress) -> PauseEvent {
        let sw = ui::sw();
        let sh = ui::sh();
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.06, 0.72));
        if self.capture.is_some() {
            let changed = self.capture_keys(input, progress);
            // Draw the page without letting the keys navigate it.
            let none = FrameInput::default();
            self.settings_page(false, false, false, false, false, false, content, progress, &none);
            return if changed { PauseEvent::SettingsChanged } else { PauseEvent::None };
        }
        let pressed = |k: KeyCode| input.keys.iter().any(|(kk, _)| *kk == k);
        // Arrows, WASD/ZQSD, and hjkl for vim users.
        let up = pressed(KeyCode::Up) || pressed(KeyCode::W) || pressed(KeyCode::Z) || pressed(KeyCode::K);
        let down = pressed(KeyCode::Down) || pressed(KeyCode::S) || pressed(KeyCode::J);
        let left = pressed(KeyCode::Left) || pressed(KeyCode::A) || pressed(KeyCode::Q) || pressed(KeyCode::H);
        let right = pressed(KeyCode::Right) || pressed(KeyCode::D) || pressed(KeyCode::L);
        let enter = pressed(KeyCode::Enter) || pressed(KeyCode::KpEnter) || pressed(KeyCode::Space) || pressed(KeyCode::E);
        let back = pressed(KeyCode::Escape);
        match self.page {
            Page::Main => self.main_page(up, down, enter, back, progress, content),
            Page::Settings => self.settings_page(up, down, left, right, enter, back, content, progress, input),
        }
    }

    fn main_page(&mut self, up: bool, down: bool, enter: bool, back: bool, progress: &Progress, content: &Content) -> PauseEvent {
        let sw = ui::sw();
        let sh = ui::sh();
        let w = 420.0;
        let item_h = 48.0;
        let h = 96.0 + item_h * MAIN_ITEMS.len() as f32;
        let r = Rect::new((sw - w) / 2.0, (sh - h) / 2.0, w, h);
        ui::panel(r, pal::PANEL, pal::ACCENT);
        ui::text_centered(tr("Paused"), r.x + w / 2.0, r.y + 18.0, UI_FONT, pal::ACCENT);
        let island = content.island(&progress.island).map(|i| i.name.clone()).unwrap_or_default();
        let lit = content.islands.iter().filter(|i| i.challenges.iter().all(|c| progress.is_done(c))).count();
        let sub = trf("{island}  -  beacons lit: {lit}/{total}", &[("island", &island), ("lit", &lit), ("total", &content.islands.len())]);
        ui::text_centered(&sub, r.x + w / 2.0, r.y + 46.0, UI_FONT, pal::DIM);

        if up {
            self.sel = (self.sel + MAIN_ITEMS.len() - 1) % MAIN_ITEMS.len();
            audio::play("ui_move");
        }
        if down {
            self.sel = (self.sel + 1) % MAIN_ITEMS.len();
            audio::play("ui_move");
        }
        let mut chosen = if enter { Some(self.sel) } else { None };
        for (i, label) in MAIN_ITEMS.iter().enumerate() {
            let b = Rect::new(r.x + 40.0, r.y + 84.0 + i as f32 * item_h, w - 80.0, item_h - 10.0);
            if ui::mouse_in(b) && mouse_delta_position() != Vec2::ZERO && self.sel != i {
                self.sel = i;
            }
            if ui::button(b, tr(label), true, i == self.sel) {
                chosen = Some(i);
            }
        }
        if back {
            audio::play("ui_resume");
            return PauseEvent::Resume;
        }
        match chosen {
            Some(0) => {
                audio::play("ui_resume");
                PauseEvent::Resume
            }
            Some(1) => {
                audio::play("ui_select");
                crate::fonts::rescan();
                self.page = Page::Settings;
                self.sel = 1;
                self.scroll = 0.0;
                PauseEvent::None
            }
            Some(2) => {
                audio::play("ui_select");
                PauseEvent::Codex
            }
            Some(3) => {
                audio::play("ui_back");
                PauseEvent::Title
            }
            _ => PauseEvent::None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn settings_page(
        &mut self,
        up: bool,
        down: bool,
        left: bool,
        right: bool,
        enter: bool,
        back: bool,
        content: &Content,
        progress: &mut Progress,
        input: &FrameInput,
    ) -> PauseEvent {
        let delete = input.keys.iter().any(|(k, _)| *k == KeyCode::Delete);
        let rows = self.rows(content, progress);
        let selectable: Vec<usize> =
            rows.iter().enumerate().filter(|(_, r)| !matches!(r, Row::Header(_) | Row::Locked | Row::FontPreview)).map(|(i, _)| i).collect();
        let mut pos = selectable.iter().position(|&i| i == self.sel).unwrap_or(0);
        if up && pos > 0 {
            pos -= 1;
            audio::play("ui_move");
        }
        if down && pos + 1 < selectable.len() {
            pos += 1;
            audio::play("ui_move");
        }
        self.sel = selectable[pos];

        let sw = ui::sw();
        let sh = ui::sh();
        let w = (sw - 80.0).min(860.0);
        let r = Rect::new((sw - w) / 2.0, 30.0, w, sh - 60.0);
        ui::panel(r, pal::PANEL, pal::ACCENT);
        ui::text_at(tr("Settings"), r.x + 24.0, r.y + 16.0, UI_FONT, pal::ACCENT);
        let hint = if self.capture.is_some() {
            tr("Type the keys, then Enter.  Backspace: undo  Esc: cancel")
        } else {
            tr("Arrows: choose/adjust   Enter: toggle/rebind   Esc: back")
        };
        ui::text_at(hint, r.x + w - 24.0 - ui::measure(hint, UI_FONT), r.y + 16.0, UI_FONT, pal::FAINT);

        let lh = ui::line_h(UI_FONT);
        let list = Rect::new(r.x + 16.0, r.y + 52.0, w - 32.0, r.h - 64.0);
        // Leave room for an item icon on upgrade rows.
        let desc_cols = ((list.w - 90.0) / ui::char_w(UI_FONT)) as usize;
        let descs: Vec<Vec<ui::RichLine>> = rows
            .iter()
            .map(|row| match row {
                Row::Toggle(_, _, d) => ui::layout_rich(d, desc_cols, pal::DIM),
                Row::Locked => ui::layout_rich(tr("Locked -- keep relighting beacons."), desc_cols, pal::FAINT),
                _ => vec![],
            })
            .collect();
        // The "add fonts" note under the font preview, wrapped to the preview box (the folder
        // path can be long).
        let note_size = 16;
        let note_lines = {
            let dir = crate::fonts::font_dirs()[0].display().to_string();
            let dir = if cfg!(windows) { dir.replace('/', "\\") } else { dir };
            let note = trf("Add fonts: put .ttf/.otf files in {dir} (they show up next time you open Settings)", &[("dir", &dir)]);
            wrap_text(&note, list.w - 32.0 - 24.0, note_size)
        };
        let heights: Vec<f32> = rows
            .iter()
            .zip(&descs)
            .map(|(row, d)| match row {
                Row::Toggle(..) | Row::Locked => lh * (1 + d.len()) as f32 + 18.0,
                Row::FontPreview => ui::line_h(ui::CODE_FONT) * 2.0 + ui::line_h(note_size) * note_lines.len() as f32 + 34.0,
                _ => lh + 22.0,
            })
            .collect();
        let total: f32 = heights.iter().sum();
        // Keep the selected row in view.
        let sel_top: f32 = heights.iter().take(self.sel).sum();
        let sel_h = heights[self.sel];
        if up || down {
            if sel_top < self.scroll {
                self.scroll = sel_top - 8.0;
            } else if sel_top + sel_h > self.scroll + list.h {
                self.scroll = sel_top + sel_h - list.h + 8.0;
            }
        }
        let wheel = if ui::mouse_in(list) { ui::wheel_notches() } else { 0.0 };
        self.scroll -= wheel * 40.0;
        self.scroll = self.scroll.clamp(0.0, (total - list.h + 8.0).max(0.0));
        if wheel != 0.0 {
            // Keep the selection on screen, so the next arrow key continues from what's visible.
            let tops: Vec<f32> = heights.iter().scan(0.0, |acc, h| { let t = *acc; *acc += h; Some(t) }).collect();
            let on_screen = |i: usize| tops[i] >= self.scroll && tops[i] + heights[i] <= self.scroll + list.h;
            if !on_screen(self.sel) {
                if let Some(&i) = selectable.iter().find(|&&i| on_screen(i)) {
                    self.sel = if tops[self.sel] > self.scroll { *selectable.iter().rev().find(|&&i| on_screen(i)).unwrap_or(&i) } else { i };
                }
            }
        }

        let mut changed = false;
        let mut leave = back;
        let mut y = list.y - self.scroll;
        // While recording a key binding, the mouse can't change anything else.
        let (mx, my) = if self.capture.is_some() { (-1e6, -1e6) } else { ui::mouse() };
        let clicked = is_mouse_button_pressed(MouseButton::Left) && self.capture.is_none();
        let value_x = list.x + list.w - 300.0;
        // Rows scrolled half out of the list are cut at its edges.
        ui::set_clip_bound(Some(list));
        for (i, row) in rows.iter().enumerate() {
            let h = heights[i];
            let rect = Rect::new(list.x, y, list.w, h - 6.0);
            let visible = y + h > list.y && y < list.y + list.h;
            let selected = i == self.sel;
            // An arrow of a `<  value  >` choice clicked this frame: -1 / +1.
            let mut arrow = 0;
            let hovered = visible && rect.contains(vec2(mx, my)) && !matches!(row, Row::Header(_) | Row::Locked | Row::FontPreview);
            if hovered && mouse_delta_position() != Vec2::ZERO {
                self.sel = i;
            }
            if visible {
                if selected {
                    draw_rectangle(rect.x, rect.y, rect.w, rect.h, pal::PANEL_LIGHT);
                    draw_rectangle(rect.x, rect.y, 3.0, rect.h, pal::ACCENT);
                }
                let ty = y + 10.0;
                let choice = Rect::new(value_x, ty - 4.0, list.x + list.w - 12.0 - value_x, lh + 8.0);
                let bounds = choice_bounds(row, progress);
                let pick = |label: &str| chooser(choice, label, selected, bounds, vec2(mx, my), clicked);
                match row {
                    Row::Header(t) => {
                        ui::text_at(tr(t), rect.x + 8.0, ty + 6.0, UI_FONT, pal::ACCENT);
                        draw_line(rect.x + 8.0, y + h - 6.0, rect.x + rect.w - 8.0, y + h - 6.0, 1.0, pal::BORDER);
                    }
                    Row::Slider(label, v) => {
                        ui::text_at(tr(label), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let value = *volume_mut(&mut progress.settings, *v);
                        let bar = Rect::new(value_x, ty + 4.0, 220.0, lh - 8.0);
                        draw_rectangle(bar.x, bar.y, bar.w, bar.h, pal::CODE_BG);
                        draw_rectangle(bar.x, bar.y, bar.w * value, bar.h, if selected { pal::ACCENT } else { pal::ACCENT_DARK });
                        draw_rectangle_lines(bar.x, bar.y, bar.w, bar.h, 1.0, pal::BORDER);
                        ui::text_at(&format!("{:>3}%", (value * 100.0).round()), bar.x + bar.w + 12.0, ty, UI_FONT, pal::DIM);
                        let grab = Rect::new(bar.x - 6.0, bar.y - 6.0, bar.w + 12.0, bar.h + 12.0);
                        if is_mouse_button_down(MouseButton::Left) && self.capture.is_none() && grab.contains(vec2(mx, my)) {
                            let nv = ((mx - bar.x) / bar.w).clamp(0.0, 1.0);
                            let nv = (nv * 20.0).round() / 20.0;
                            if (nv - value).abs() > 0.001 {
                                *volume_mut(&mut progress.settings, *v) = nv;
                                changed = true;
                                self.sel = i;
                            }
                        }
                    }
                    Row::Toggle(label, id, desc) => {
                        let _ = desc;
                        let mut tx = rect.x + 16.0;
                        if let Some(u) = content.upgrades.iter().find(|u| &u.id == id) {
                            crate::unlock::draw_icon(u, rect.x + 34.0, (rect.y + rect.h / 2.0 + 16.0).round(), 1.0);
                            tx += 50.0;
                        }
                        ui::text_at(label, tx, ty, UI_FONT, pal::TEXT);
                        ui::draw_rich(&descs[i], Rect::new(tx, ty + lh + 2.0, list.w - 32.0, h), 0.0, UI_FONT);
                        let on = toggle_on(progress, id);
                        let pill = Rect::new(value_x, ty, 110.0, lh + 4.0);
                        ui::panel(pill, if on { pal::ACCENT_DARK } else { pal::CODE_BG }, if on { pal::ACCENT } else { pal::BORDER });
                        ui::text_centered(if on { tr("ON") } else { tr("OFF") }, pill.x + pill.w / 2.0, ty + 2.0, UI_FONT, if on { pal::TEXT } else { pal::DIM });
                    }
                    Row::Language => {
                        ui::text_at(tr("Language"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let cur = Lang::from_code(&progress.settings.language).unwrap_or(Lang::En);
                        arrow = pick(cur.native_name());
                    }
                    Row::TextSpeed => {
                        ui::text_at(tr("Dialogue text speed"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let cur = progress.settings.text_speed.min(3) as usize;
                        arrow = pick(tr(SPEEDS[cur]));
                    }
                    Row::UiScale => {
                        ui::text_at(tr("Interface size"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let cur = progress.settings.ui_scale;
                        // Show what's really used: big sizes are capped so the screens still fit.
                        let used = (ui::scale() * 100.0).round() as u16;
                        let label = if cur == 0 {
                            trf("Auto ({used}%)", &[("used", &used)])
                        } else if used != cur {
                            trf("{cur}% (fits {used}%)", &[("cur", &cur), ("used", &used)])
                        } else {
                            format!("{cur}%")
                        };
                        arrow = pick(&label);
                    }
                    Row::FontFamily => {
                        ui::text_at(tr("Font"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let s = &progress.settings;
                        let label = match crate::fonts::faces() {
                            _ if s.code_font.is_empty() => tr("Built-in").to_string(),
                            None => trf("{font} (looking...)", &[("font", &s.code_font)]),
                            Some(f) if crate::fonts::pick(&f, &s.code_font, 400).is_none() => trf("{font} (not found)", &[("font", &s.code_font)]),
                            Some(_) => s.code_font.clone(),
                        };
                        arrow = pick(&label);
                    }
                    Row::FontWeight => {
                        ui::text_at(tr("Font weight"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let s = &progress.settings;
                        let label = match crate::fonts::faces().as_deref().and_then(|f| crate::fonts::pick(f, &s.code_font, s.code_font_weight).cloned()) {
                            Some(face) if !s.code_font.is_empty() => {
                                let n = crate::fonts::weights(&crate::fonts::faces().unwrap_or_default(), &face.family).len();
                                let extra = if face.variable { tr(" (variable)") } else if n == 1 { tr(" (only one)") } else { "" };
                                format!("{} {}{extra}", tr(crate::fonts::weight_name(face.weight)), face.weight)
                            }
                            _ => tr("Regular").to_string(),
                        };
                        arrow = pick(&label);
                    }
                    Row::FontSize => {
                        ui::text_at(tr("Font size"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let label = format!("{} px", progress.settings.code_font_size);
                        arrow = pick(&label);
                    }
                    Row::FontPreview => {
                        let box_ = Rect::new(rect.x + 16.0, rect.y + 4.0, rect.w - 32.0, rect.h - 8.0);
                        draw_rectangle(box_.x, box_.y, box_.w, box_.h, pal::CODE_BG);
                        let clh = ui::line_h(ui::CODE_FONT);
                        let sample = [
                            "fn main() { let beacons = vec![1, 2, 3]; }",
                            "    // 0O 1lI |  -> => != <= {} [] ()",
                        ];
                        let cw = ui::char_w(ui::CODE_FONT);
                        for (k, line) in sample.iter().enumerate() {
                            let chars: Vec<char> = line.chars().collect();
                            let mut colors = vec![pal::TEXT; chars.len()];
                            for (from, to, tok) in crate::highlight::highlight_line(&chars, &mut false) {
                                for c in colors.iter_mut().take(to.min(chars.len())).skip(from) {
                                    *c = ui::tok_color(tok);
                                }
                            }
                            // Draw runs of one color, on the character grid.
                            let mut start = 0;
                            while start < chars.len() {
                                let end = (start..chars.len()).find(|&j| colors[j] != colors[start]).unwrap_or(chars.len());
                                let run: String = chars[start..end].iter().collect();
                                ui::text_at(&run, box_.x + 12.0 + cw * start as f32, box_.y + 8.0 + k as f32 * clh, ui::CODE_FONT, colors[start]);
                                start = end;
                            }
                        }
                        let nlh = ui::line_h(note_size);
                        for (k, line) in note_lines.iter().enumerate() {
                            ui::text_at(line, box_.x + 12.0, box_.y + 8.0 + 2.0 * clh + 4.0 + k as f32 * nlh, note_size, pal::FAINT);
                        }
                    }
                    Row::Locked => {
                        ui::text_at("???", rect.x + 16.0, ty, UI_FONT, pal::FAINT);
                        ui::draw_rich(&descs[i], Rect::new(rect.x + 16.0, ty + lh + 2.0, list.w - 32.0, h), 0.0, UI_FONT);
                    }
                    Row::Back => {
                        ui::text_at(tr("Back"), rect.x + 16.0, ty, UI_FONT, if selected { pal::ACCENT } else { pal::TEXT });
                    }
                    Row::Leader => {
                        ui::text_at(tr("Leader key"), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let cur = if self.capture.as_ref().is_some_and(|c| c.0 == "leader") {
                            tr("press a key...").to_string()
                        } else if progress.settings.vim_leader == " " {
                            tr("Space").to_string()
                        } else {
                            progress.settings.vim_leader.clone()
                        };
                        ui::text_at(&cur, value_x, ty, UI_FONT, if selected { pal::ACCENT } else { pal::DIM });
                        // Space, comma and backslash do nothing much in vim; other keys lose their vim meaning.
                        let shadows = !matches!(progress.settings.vim_leader.as_str(), " " | "," | "\\");
                        if shadows && self.capture.is_none() {
                            ui::text_at(tr("(hides a vim key)"), value_x + 120.0, ty, UI_FONT, pal::WARN);
                        } else if selected && self.capture.is_none() {
                            ui::text_at(tr("Del: default"), value_x + 200.0, ty, UI_FONT, pal::FAINT);
                        }
                    }
                    Row::Binding(id, label) => {
                        ui::text_at(tr(label), rect.x + 16.0, ty, UI_FONT, pal::TEXT);
                        let seq = match &self.capture {
                            Some((target, toks)) if target == id => format!("{}_", toks.concat()),
                            _ => binding_of(progress, id),
                        };
                        let clash = self.capture.is_none() && binding_clash(progress, id);
                        let color = if clash { pal::ERR } else if selected { pal::ACCENT } else { pal::DIM };
                        ui::text_at(&seq, value_x, ty, UI_FONT, color);
                        if clash {
                            ui::text_at(tr("(clash)"), value_x + 200.0, ty, UI_FONT, pal::ERR);
                        } else if selected && self.capture.is_none() {
                            ui::text_at(tr("Del: default"), value_x + 200.0, ty, UI_FONT, pal::FAINT);
                        }
                    }
                }
            }
            // Activation: keyboard on the selected row, or a click on a row.
            // A click on an arrow steps that way; a click elsewhere on the row acts like Enter.
            let click_here = clicked && hovered && arrow == 0 && !matches!(row, Row::Slider(..));
            let act = (selected && enter) || click_here;
            let delta = if arrow != 0 {
                self.sel = i;
                arrow
            } else if selected {
                (right as i32) - (left as i32)
            } else {
                0
            };
            match row {
                Row::Slider(_, v) if delta != 0 => {
                    let val = volume_mut(&mut progress.settings, *v);
                    *val = ((*val + delta as f32 * 0.05) * 20.0).round().clamp(0.0, 20.0) / 20.0;
                    changed = true;
                }
                Row::Toggle(_, id, _) if act || (delta != 0 && (delta > 0) != toggle_on(progress, id)) => {
                    // Enter/click flips; Right turns on, Left turns off.
                    flip(progress, id);
                    changed = true;
                    audio::play("ui_toggle");
                }
                Row::Language if act || delta != 0 => {
                    let cur = Lang::from_code(&progress.settings.language).unwrap_or(Lang::En);
                    progress.settings.language = cur.cycle(if delta == 0 { 1 } else { delta }).code().into();
                    changed = true;
                    audio::play("ui_toggle");
                }
                Row::TextSpeed if act || delta != 0 => {
                    if let Some(i) = step(progress.settings.text_speed.min(3) as usize, SPEEDS.len(), delta) {
                        progress.settings.text_speed = i as u8;
                        changed = true;
                        audio::play("ui_toggle");
                    }
                }
                Row::UiScale if act || delta != 0 => {
                    let cur = SCALES.iter().position(|&v| v == progress.settings.ui_scale).unwrap_or(0);
                    if let Some(i) = step(cur, SCALES.len(), delta) {
                        progress.settings.ui_scale = SCALES[i];
                        changed = true;
                        audio::play("ui_toggle");
                    }
                }
                Row::FontFamily if act || delta != 0 => {
                    if let Some(faces) = crate::fonts::faces() {
                        let mut names = vec![String::new()];
                        names.extend(crate::fonts::families(&faces));
                        let cur = names.iter().position(|n| *n == progress.settings.code_font).unwrap_or(0);
                        if let Some(i) = step(cur, names.len(), delta) {
                            let s = &mut progress.settings;
                            s.code_font = names[i].clone();
                            // Start each family at its Regular weight (or the nearest it has).
                            s.code_font_weight = crate::fonts::pick(&faces, &s.code_font, 400).map_or(400, |f| f.weight);
                            changed = true;
                            audio::play("ui_toggle");
                        }
                    } else {
                        self.note = Some((tr("Still looking for your fonts - one moment.").into(), get_time()));
                    }
                }
                Row::FontWeight if act || delta != 0 => {
                    let faces = crate::fonts::faces().unwrap_or_default();
                    let s = &mut progress.settings;
                    let ws = crate::fonts::weights(&faces, &s.code_font);
                    let cur = crate::fonts::pick(&faces, &s.code_font, s.code_font_weight).map_or(400, |f| f.weight);
                    let i = ws.iter().position(|w| *w == cur).unwrap_or(0);
                    if let Some(i) = step(i, ws.len(), delta) {
                        s.code_font_weight = ws[i];
                        changed = true;
                        audio::play("ui_toggle");
                    } else if ws.len() <= 1 {
                        let why = if s.code_font.is_empty() { tr("The built-in font has one weight.") } else { tr("Only one weight of this font is installed.") };
                        self.note = Some((why.into(), get_time()));
                    }
                }
                Row::FontSize if act || delta != 0 => {
                    let (lo, hi) = (*crate::fonts::SIZES.start(), *crate::fonts::SIZES.end());
                    let cur = (progress.settings.code_font_size.clamp(lo, hi) - lo) as usize;
                    if let Some(i) = step(cur, (hi - lo + 1) as usize, delta) {
                        progress.settings.code_font_size = lo + i as u16;
                        changed = true;
                        audio::play("ui_toggle");
                    }
                }
                Row::Back if act => leave = true,
                Row::Leader if act => {
                    self.capture = Some(("leader".into(), vec![]));
                    audio::play("ui_select");
                }
                Row::Binding(id, _) if act => {
                    self.capture = Some((id.to_string(), vec![]));
                    audio::play("ui_select");
                }
                Row::Binding(id, _) if selected && delete => {
                    progress.settings.vim_keys.remove(*id);
                    changed = true;
                    audio::play("ui_toggle");
                }
                Row::Leader if selected && delete => {
                    progress.settings.vim_leader = " ".into();
                    changed = true;
                    audio::play("ui_toggle");
                }
                _ => {}
            }
            if changed {
                if let Row::Slider(_, v) = row {
                    if selected || hovered {
                        audio::set_settings(&progress.settings);
                        // Let the player hear the new level.
                        match v {
                            Volume::Voices => audio::play("voice_keeper"),
                            Volume::Music | Volume::Ambience => {}
                            _ => audio::play("ui_slider"),
                        }
                    }
                }
            }
            y += h;
        }
        ui::set_clip_bound(None);
        // Mask rows scrolled past the list edges, then redraw the frame and title on top.
        draw_rectangle(r.x, r.y, r.w, list.y - r.y, pal::PANEL);
        draw_rectangle(r.x, list.y + list.h, r.w, r.y + r.h - list.y - list.h, pal::PANEL);
        draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, pal::ACCENT);
        ui::text_at(tr("Settings"), r.x + 24.0, r.y + 16.0, UI_FONT, pal::ACCENT);
        match &self.note {
            Some((msg, t)) if get_time() - t < 3.0 => {
                ui::text_at(msg, r.x + w - 24.0 - ui::measure(msg, UI_FONT), r.y + 16.0, UI_FONT, pal::WARN);
            }
            _ => ui::text_at(hint, r.x + w - 24.0 - ui::measure(hint, UI_FONT), r.y + 16.0, UI_FONT, pal::FAINT),
        }
        ui::draw_scrollbar(Rect::new(r.x, list.y, r.w - 6.0, list.h), self.scroll, total);
        if leave {
            audio::play("ui_back");
            if self.settings_only {
                return PauseEvent::Resume;
            }
            self.page = Page::Main;
            self.sel = 1;
        }
        if changed { PauseEvent::SettingsChanged } else { PauseEvent::None }
    }
}
