//! The coding screen: lesson + task on the left, editor and console on the right.

use crate::audio;
use crate::content::{ChallengeDef, CheckMode, Content};
use crate::editor::{Editor, Features, Marker, Request};
use crate::input::FrameInput;
use crate::runner::{self, Diagnostic, Job, Outcome};
use crate::save::{self, Progress};
use crate::ui::{self, RichLine, UI_FONT, pal};
use macroquad::prelude::*;
use std::collections::BTreeSet;
use std::sync::mpsc::Receiver;

/// What the pending run is for.
#[derive(Clone, Copy, PartialEq)]
enum RunKind {
    /// Check the challenge (hidden tests or expected output).
    Challenge,
    /// The player's own `#[test]`s (Test Runner upgrade).
    MyTests,
}

pub enum CodingEvent {
    None,
    Close { solved: bool },
}

struct ConsoleEntry {
    text: String,
    color: Color,
    pre: bool,
    /// Blank line after this entry.
    gap: bool,
}

pub struct CodingScreen {
    pub id: String,
    def: ChallengeDef,
    chapter: String,
    editor: Editor,
    brief_scroll: f32,
    console: Vec<ConsoleEntry>,
    console_scroll: f32,
    console_follow_top: bool,
    pending: Option<Receiver<Outcome>>,
    pending_kind: RunKind,
    run_started: f64,
    solved: bool,
    was_solved_before: bool,
    reset_armed_at: f64,
    last_save: f64,
    auto_run: bool,
    /// Live check (Lantern Language Server) in flight, with the edit it checked.
    checking: Option<(Receiver<Vec<Diagnostic>>, u64)>,
    checked_seq: u64,
    lls_errors: Option<(usize, usize)>,
    settings_open: bool,
    debug_keys: Option<String>,
}

/// Which editor features are on: vim is a preference, the rest are unlocked by the story.
pub fn features_for(content: &Content, progress: &Progress) -> Features {
    let mut f = Features { vim: progress.settings.vim, ..Default::default() };
    for u in &content.upgrades {
        f.set(&u.id, progress.is_done(&u.after) && !progress.settings.disabled.contains(&u.id));
    }
    f
}

impl CodingScreen {
    pub fn open(def: &ChallengeDef, content: &Content, progress: &mut Progress) -> Self {
        let chapter = content.island_of(&def.id).map(|i| i.chapter.clone()).unwrap_or_default();
        let code = if std::env::var("LF_SOLVE").is_ok() && !def.solution.is_empty() {
            def.solution.clone()
        } else {
            save::load_code(&def.id).unwrap_or_else(|| def.starter.clone())
        };
        let was_solved_before = progress.is_done(&def.id);
        let mut s = CodingScreen {
            id: def.id.clone(),
            def: def.clone(),
            chapter,
            editor: Editor::new(&code),
            brief_scroll: 0.0,
            console: vec![],
            console_scroll: 0.0,
            console_follow_top: true,
            pending: None,
            pending_kind: RunKind::Challenge,
            run_started: 0.0,
            solved: was_solved_before,
            was_solved_before,
            reset_armed_at: -10.0,
            last_save: 0.0,
            auto_run: std::env::var("LF_RUN").is_ok(),
            checking: None,
            checked_seq: 0,
            lls_errors: None,
            settings_open: std::env::var("LF_SETTINGS").is_ok(),
            debug_keys: std::env::var("LF_KEYS").ok(),
        };
        s.editor.docs = content.docs.clone();
        s.editor.set_features(features_for(content, progress));
        s.say_intro();
        s.announce_upgrades(content, progress);
        s
    }

    /// Mention editor upgrades the player hasn't seen in action yet.
    fn announce_upgrades(&mut self, content: &Content, progress: &mut Progress) {
        let mut any = false;
        for u in &content.upgrades {
            let key = format!("upgrade:{}", u.id);
            if progress.is_done(&u.after) && !progress.seen.contains(&key) {
                progress.seen.insert(key);
                self.push(format!("New editor upgrade -- **{}**: {}", u.name, u.summary), pal::ACCENT, false);
                any = true;
            }
        }
        if any {
            self.push("Press F2 to see your editor upgrades or switch them off.".into(), pal::DIM, false);
            progress.save();
        }
    }

    fn say_intro(&mut self) {
        self.console.clear();
        let mode = match self.def.mode {
            CheckMode::Stdout => "Ferrous will run your program and compare what it prints.",
            CheckMode::Test => "Ferrous will run hidden checks against your functions.",
        };
        self.push(format!("Ferrous: Write your code on the right, then press Run (Ctrl+Enter). {mode}"), pal::STORY, false);
        if self.id == "voice_box" && !self.was_solved_before {
            self.push("(Prefer vim keybindings? Press F2 for editor settings.)".into(), pal::DIM, false);
        }
        if self.was_solved_before {
            self.push("You already solved this one. Feel free to experiment.".into(), pal::OK, false);
        }
    }

    fn push(&mut self, text: String, color: Color, pre: bool) {
        self.console.push(ConsoleEntry { text, color, pre, gap: true });
    }

    /// Push without a blank line after (for lists).
    fn push_tight(&mut self, text: String, color: Color, pre: bool) {
        self.console.push(ConsoleEntry { text, color, pre, gap: false });
    }

    fn save_code(&mut self) {
        save::save_code(&self.id, &self.editor.text());
        self.editor.dirty = false;
        self.last_save = get_time();
    }

    /// Run rustfmt over the code if the Format on Save upgrade is on.
    fn format_if_enabled(&mut self) {
        if !self.editor.features().format_on_save {
            return;
        }
        let text = self.editor.text();
        match runner::rustfmt(&text) {
            Some(formatted) if formatted != text => self.editor.replace_keep_cursor(&formatted),
            _ => {}
        }
    }

    fn start_run(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.format_if_enabled();
        self.save_code();
        audio::play("sfx_run");
        let job = Job::new(&self.def, self.editor.text(), &save::build_dir());
        self.pending = Some(runner::spawn(job));
        self.pending_kind = RunKind::Challenge;
        self.run_started = get_time();
        self.console.clear();
        self.console_scroll = 0.0;
        self.editor.markers.clear();
        // The run's own diagnostics replace any live-check results.
        self.checked_seq = self.editor.edit_seq;
    }

    fn start_my_tests(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.format_if_enabled();
        self.save_code();
        audio::play("sfx_run");
        self.pending = Some(runner::spawn_player_tests(&self.def, self.editor.text(), &save::build_dir()));
        self.pending_kind = RunKind::MyTests;
        self.run_started = get_time();
        self.console.clear();
        self.console_scroll = 0.0;
        self.editor.markers.clear();
        self.checked_seq = self.editor.edit_seq;
    }

    /// Show the result of running the player's own tests. Returns true if all passed.
    fn show_my_tests(&mut self, outcome: Outcome, content: &Content) -> bool {
        match outcome {
            Outcome::Ran { tests, warnings, timed_out, stdout, stderr, .. } => {
                self.set_markers(&warnings);
                self.console.clear();
                if timed_out {
                    self.push("[X] Your tests ran for more than 5 seconds and were stopped.".into(), pal::ERR, false);
                }
                if tests.is_empty() {
                    self.push(
                        "Your tests: none found. Add a `#[cfg(test)] mod tests { ... }` with `#[test]` functions, then press Ctrl+T.".into(),
                        pal::WARN,
                        false,
                    );
                    if !stderr.trim().is_empty() {
                        self.push(format!("{stdout}\n{stderr}"), pal::DIM, true);
                    }
                    return false;
                }
                let ok = tests.iter().filter(|t| t.passed).count();
                let all = ok == tests.len();
                self.push(
                    format!("Your tests: {ok}/{} passed. (These are your own tests -- press Run to check the challenge.)", tests.len()),
                    if all { pal::OK } else { pal::WARN },
                    false,
                );
                for t in tests.iter().filter(|t| !t.passed) {
                    self.push_tight(format!("[FAILED] {}", t.name), pal::ERR, false);
                    if !t.message.is_empty() {
                        self.push(indent(&t.message), pal::TEXT, true);
                    }
                }
                for t in tests.iter().filter(|t| t.passed) {
                    self.push_tight(format!("[ok] {}", t.name), pal::OK, false);
                }
                all
            }
            other => {
                // Compile errors etc. are shown exactly like a normal run.
                self.show_outcome(other, content);
                false
            }
        }
    }

    /// Draws the screen and handles input. Returns an event for the game.
    pub fn frame(&mut self, input: &FrameInput, content: &Content, progress: &mut Progress) -> CodingEvent {
        let sw = screen_width();
        let sh = screen_height();
        clear_background(pal::BG);

        // ---- layout ----
        let top = 52.0;
        let margin = 12.0;
        let left_w = (sw * 0.38).clamp(320.0, 640.0);
        let left = Rect::new(margin, top, left_w, sh - top - margin);
        let right_x = left.x + left.w + margin;
        let right_w = sw - right_x - margin;
        let editor_h = ((sh - top - margin) * 0.62).floor();
        let editor_rect = Rect::new(right_x, top + 26.0, right_w, editor_h - 26.0);
        let console_rect = Rect::new(right_x, top + editor_h + margin, right_w, sh - top - editor_h - margin * 2.0);

        // ---- poll runner ----
        let finished = self.pending.as_ref().and_then(|rx| rx.try_recv().ok());
        if let Some(outcome) = finished {
            self.pending = None;
            let compile_error = matches!(outcome, Outcome::CompileFailed { .. } | Outcome::ToolchainMissing(_));
            if self.pending_kind == RunKind::MyTests {
                let ok = self.show_my_tests(outcome, content);
                audio::play(if ok { "ui_select" } else if compile_error { "sfx_error" } else { "sfx_fail" });
            } else {
                let passed = self.show_outcome(outcome, content);
                audio::play(if passed {
                    "sfx_success"
                } else if compile_error {
                    "sfx_error"
                } else {
                    "sfx_fail"
                });
                if passed && !self.solved {
                    self.solved = true;
                    progress.completed.insert(self.id.clone());
                    progress.save();
                }
            }
        }

        // ---- live check results ----
        self.poll_live_check(content);

        // ---- shortcuts ----
        let f2 = input.keys.iter().any(|(k, _)| *k == KeyCode::F2);
        if f2 {
            self.settings_open = !self.settings_open;
            audio::play(if self.settings_open { "ui_pause" } else { "ui_resume" });
        }
        let overlay = self.settings_open;
        let run_key = !overlay && (input.ctrl(KeyCode::Enter) || input.ctrl(KeyCode::KpEnter) || input.keys.iter().any(|(k, _)| *k == KeyCode::F5));
        let hint_key = !overlay && input.keys.iter().any(|(k, _)| *k == KeyCode::F1);
        let tests_key = !overlay && self.editor.features().test_runner && input.ctrl(KeyCode::T);
        if tests_key {
            self.start_my_tests();
        }
        if !overlay && input.ctrl(KeyCode::S) {
            self.format_if_enabled();
            self.save_code();
            self.editor.set_status_public("Saved.");
        }
        let esc_pressed = input.keys.iter().any(|(k, _)| *k == KeyCode::Escape);
        if overlay && esc_pressed {
            self.settings_open = false;
            audio::play("ui_resume");
        }
        // In vim mode (or with a popup open) Esc belongs to the editor; use :q or Back.
        let esc = esc_pressed && !overlay && !self.editor.eats_escape();

        // ---- top bar ----
        ui::text_at(&self.chapter, margin + 4.0, 8.0, UI_FONT, pal::DIM);
        ui::text_at(&self.def.title, margin + 4.0, 28.0, UI_FONT, pal::ACCENT);
        let bw = 150.0;
        let bh = 36.0;
        let mut bx = sw - margin - bw;
        let by = 8.0;
        let solved_fresh = self.solved && !self.was_solved_before;
        let run_label = if self.pending.is_some() { "Running..." } else { "Run  [Ctrl+Enter]" };
        if solved_fresh {
            if ui::button(Rect::new(bx - 40.0, by, bw + 40.0, bh), "Continue  [Ctrl+Enter]", true, true) || run_key || esc {
                self.save_code();
                return CodingEvent::Close { solved: true };
            }
            bx -= bw + 40.0 + 8.0;
            if ui::button(Rect::new(bx, by, bw, bh), "Run again", self.pending.is_none(), false) {
                self.start_run();
            }
            bx -= bw + 8.0;
        } else {
            if ui::button(Rect::new(bx - 40.0, by, bw + 40.0, bh), run_label, self.pending.is_none(), true) || run_key {
                self.start_run();
            }
            bx -= bw + 40.0 + 8.0;
        }
        let hints_shown = progress.hints.get(&self.id).copied().unwrap_or(0);
        let hints_left = self.def.hints.len().saturating_sub(hints_shown);
        if !solved_fresh {
            let label = if hints_left > 0 { format!("Hint [F1] ({hints_left})") } else { "No more hints".into() };
            if (ui::button(Rect::new(bx, by, bw, bh), &label, hints_left > 0, false) || hint_key) && hints_left > 0 {
                audio::play("sfx_hint");
                progress.hints.insert(self.id.clone(), hints_shown + 1);
                progress.save();
                // Jump the brief to the bottom where hints are.
                self.brief_scroll = f32::MAX;
            }
            bx -= bw + 8.0;
        }
        let armed = get_time() - self.reset_armed_at < 2.5;
        if ui::button(Rect::new(bx, by, bw - 30.0, bh), if armed { "Sure?" } else { "Reset code" }, true, false) {
            if armed {
                self.editor.replace_all(&self.def.starter);
                self.reset_armed_at = -10.0;
                self.push("Code reset to the starting version. (Ctrl+Z to undo)".into(), pal::DIM, false);
            } else {
                self.reset_armed_at = get_time();
            }
        }
        // Right edge of the next button: 8 px left of the Reset button.
        let mut right = bx - 8.0;
        if self.editor.features().test_runner && !solved_fresh {
            let tw = 190.0;
            if ui::button(Rect::new(right - tw, by, tw, bh), "My tests [Ctrl+T]", self.pending.is_none(), false) {
                self.start_my_tests();
            }
            right -= tw + 8.0;
        }
        if ui::button(Rect::new(right - 110.0, by, 110.0, bh), "Back [Esc]", true, false) || (esc && !solved_fresh) {
            self.save_code();
            return CodingEvent::Close { solved: self.solved };
        }

        // ---- brief panel ----
        ui::panel(left, pal::PANEL, pal::BORDER);
        let inner = Rect::new(left.x + 16.0, left.y + 12.0, left.w - 32.0, left.h - 24.0);
        let cols = (inner.w / ui::char_w(UI_FONT)) as usize;
        let brief = self.brief_lines(cols, hints_shown);
        let content_h = brief.len() as f32 * ui::line_h(UI_FONT);
        if ui::mouse_in(left) {
            self.brief_scroll -= ui::wheel_notches() * ui::line_h(UI_FONT) * 3.0;
        }
        self.brief_scroll = self.brief_scroll.clamp(0.0, (content_h - inner.h + 20.0).max(0.0));
        ui::draw_rich(&brief, inner, self.brief_scroll, UI_FONT);
        ui::draw_scrollbar(Rect::new(left.x, inner.y, left.w - 4.0, inner.h), self.brief_scroll, content_h);

        // ---- editor ----
        let tab = Rect::new(editor_rect.x, top, 120.0, 26.0);
        draw_rectangle(editor_rect.x, top, editor_rect.w, 26.0, pal::PANEL);
        draw_rectangle(tab.x, tab.y, tab.w, tab.h, pal::CODE_BG);
        draw_rectangle(tab.x, tab.y, tab.w, 2.0, pal::ACCENT);
        let tab_label = if self.editor.dirty { "main.rs *" } else { "main.rs" };
        ui::text_at(tab_label, tab.x + 12.0, tab.y + 4.0, UI_FONT, pal::TEXT);
        let help = if self.editor.features().vim { ":w save  :q back  :run  F2 settings" } else { "Ctrl+Z undo  Ctrl+/ comment  F2 settings" };
        let help_w = ui::char_w(UI_FONT) * help.len() as f32;
        if editor_rect.w > help_w + 160.0 {
            ui::text_at(help, editor_rect.x + editor_rect.w - help_w - 10.0, top + 4.0, UI_FONT, pal::FAINT);
        }
        if !overlay && !(solved_fresh && (run_key || esc)) {
            let typed = input.events.iter().any(|e| match e {
                crate::input::Ev::Char(_) => true,
                crate::input::Ev::Key(k, _) => matches!(k, KeyCode::Backspace | KeyCode::Enter | KeyCode::Delete | KeyCode::Tab),
            });
            if typed && progress.settings.typing_sounds {
                audio::type_click();
            }
            self.editor.handle_keys(input);
            self.editor.handle_mouse(editor_rect);
        }
        self.editor.status_right = self.lls_status();
        self.editor.draw(editor_rect, !overlay);
        draw_rectangle_lines(editor_rect.x, top, editor_rect.w, editor_rect.h + 26.0, 2.0, pal::BORDER);

        // Requests from vim commands.
        for r in std::mem::take(&mut self.editor.requests) {
            match r {
                Request::Save => {
                    self.format_if_enabled();
                    self.save_code();
                }
                Request::Run => {
                    if solved_fresh {
                        self.save_code();
                        return CodingEvent::Close { solved: true };
                    }
                    self.start_run();
                }
                Request::Close => {
                    self.save_code();
                    return CodingEvent::Close { solved: self.solved };
                }
            }
        }
        self.maybe_live_check();

        // Autosave shortly after edits.
        if self.editor.dirty && get_time() - self.last_save > 2.0 {
            self.save_code();
        }

        // ---- console ----
        let border = if solved_fresh { pal::OK } else { pal::BORDER };
        ui::panel(console_rect, pal::PANEL, border);
        let cinner = Rect::new(console_rect.x + 14.0, console_rect.y + 10.0, console_rect.w - 28.0, console_rect.h - 20.0);
        let lines = self.console_lines((cinner.w / ui::char_w(UI_FONT)) as usize);
        let ch = lines.len() as f32 * ui::line_h(UI_FONT);
        if ui::mouse_in(console_rect) {
            self.console_scroll -= ui::wheel_notches() * ui::line_h(UI_FONT) * 3.0;
            self.console_follow_top = false;
        }
        self.console_scroll = self.console_scroll.clamp(0.0, (ch - cinner.h + 10.0).max(0.0));
        ui::draw_rich(&lines, cinner, self.console_scroll, UI_FONT);
        ui::draw_scrollbar(Rect::new(console_rect.x, cinner.y, console_rect.w - 4.0, cinner.h), self.console_scroll, ch);
        if self.pending.is_some() {
            let dots = ".".repeat(((get_time() - self.run_started) * 3.0) as usize % 4);
            ui::text_at(
                &format!("Ferrous is feeding your code to the forge{dots}"),
                cinner.x,
                cinner.y,
                UI_FONT,
                pal::ACCENT,
            );
        }

        if self.settings_open {
            self.draw_settings(content, progress);
        }

        if let Some(keys) = self.debug_keys.take() {
            // Debug hook (LF_KEYS): type a key sequence into the editor once.
            self.editor.feed_keys(&keys);
        }

        if self.auto_run {
            // Debug hook (LF_RUN): press Run once on open.
            self.auto_run = false;
            self.start_run();
        }
        CodingEvent::None
    }

    // ---- Lantern Language Server (live check) ----

    fn maybe_live_check(&mut self) {
        if !self.editor.features().live_check || self.checking.is_some() || self.pending.is_some() {
            return;
        }
        let seq = self.editor.edit_seq;
        if seq == self.checked_seq || get_time() - self.editor.last_edit() < 0.7 {
            return;
        }
        let build = save::build_dir();
        self.checking = Some((runner::spawn_check(&self.def, self.editor.text(), &build), seq));
    }

    fn poll_live_check(&mut self, _content: &Content) {
        let Some((rx, seq)) = &self.checking else { return };
        let Ok(diags) = rx.try_recv() else { return };
        let seq = *seq;
        self.checking = None;
        self.checked_seq = seq;
        if seq != self.editor.edit_seq || self.pending.is_some() {
            return; // the code changed meanwhile; check again later
        }
        let errors = diags.iter().filter(|d| d.error).count();
        let warnings = diags.len() - errors;
        self.lls_errors = Some((errors, warnings));
        // Errors win; warnings only when the code compiles.
        let shown: Vec<Diagnostic> = if errors > 0 { diags.into_iter().filter(|d| d.error).collect() } else { diags };
        self.set_markers(&shown);
    }

    fn lls_status(&self) -> String {
        if !self.editor.features().live_check {
            return String::new();
        }
        if self.checking.is_some() || self.editor.edit_seq != self.checked_seq {
            return "LLS: checking...".into();
        }
        match self.lls_errors {
            Some((0, 0)) => "LLS: all clear".into(),
            Some((0, w)) => format!("LLS: {w} warning{}", if w == 1 { "" } else { "s" }),
            Some((e, _)) => format!("LLS: {e} error{}", if e == 1 { "" } else { "s" }),
            None => "LLS: ready".into(),
        }
    }

    // ---- settings overlay (F2) ----

    fn draw_settings(&mut self, content: &Content, progress: &mut Progress) {
        let sw = screen_width();
        let sh = screen_height();
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.0, 0.0, 0.0, 0.6));
        let lh = ui::line_h(UI_FONT);
        let w = (sw - 80.0).min(980.0);
        let desc_w = w - 240.0;
        let cols = (desc_w / ui::char_w(UI_FONT)) as usize;

        // (name, description, unlocked, on, id) per row; vim first.
        let mut rows: Vec<(String, String, bool, bool, String)> = vec![(
            "Vim mode".into(),
            "Normal / insert / visual modes, operators, text objects, counts, `.` repeat, `/` search, `:w` `:q` `:run`.".into(),
            true,
            progress.settings.vim,
            "vim".into(),
        )];
        for u in &content.upgrades {
            let unlocked = progress.is_done(&u.after);
            let on = unlocked && !progress.settings.disabled.contains(&u.id);
            if unlocked {
                rows.push((u.name.clone(), u.summary.clone(), true, on, u.id.clone()));
            } else {
                rows.push(("???".into(), "Locked. Keep relighting beacons -- Ferrous will find a way to upgrade your workbench.".into(), false, false, u.id.clone()));
            }
        }
        let layouts: Vec<_> = rows.iter().map(|r| ui::layout_rich(&r.1, cols, if r.2 { pal::DIM } else { pal::FAINT })).collect();
        let heights: Vec<f32> = layouts.iter().map(|l| lh * (1 + l.len()) as f32 + 16.0).collect();
        let h = 64.0 + heights.iter().sum::<f32>();
        let r = Rect::new((sw - w) / 2.0, ((sh - h) / 2.0).max(6.0), w, h);
        ui::panel(r, pal::PANEL, pal::ACCENT);
        ui::text_at("Editor settings & upgrades", r.x + 20.0, r.y + 14.0, UI_FONT, pal::ACCENT);
        let close = "F2 or Esc to close";
        ui::text_at(close, r.x + r.w - 20.0 - ui::char_w(UI_FONT) * close.len() as f32, r.y + 14.0, UI_FONT, pal::FAINT);
        let mut y = r.y + 50.0;
        let mut toggled: Option<String> = None;
        for (i, (name, _, unlocked, on, id)) in rows.iter().enumerate() {
            if i > 0 {
                draw_line(r.x + 16.0, y - 8.0, r.x + r.w - 16.0, y - 8.0, 1.0, pal::BORDER);
            }
            let mut tx = r.x + 20.0;
            if *unlocked {
                if let Some(u) = content.upgrades.iter().find(|u| &u.id == id) {
                    crate::unlock::draw_icon(u, r.x + 38.0, (y + heights[i] / 2.0 + 8.0).round(), 1.0);
                    tx += 50.0;
                }
            }
            ui::text_at(name, tx, y, UI_FONT, if *unlocked { pal::TEXT } else { pal::FAINT });
            ui::draw_rich(&layouts[i], Rect::new(tx, y + lh + 2.0, desc_w, heights[i]), 0.0, UI_FONT);
            if *unlocked {
                if ui::button(Rect::new(r.x + w - 130.0, y + 2.0, 110.0, 34.0), if *on { "ON" } else { "OFF" }, true, *on) {
                    toggled = Some(id.clone());
                }
            } else {
                ui::text_at("locked", r.x + w - 108.0, y + 10.0, UI_FONT, pal::FAINT);
            }
            y += heights[i];
        }
        if let Some(id) = toggled {
            audio::play("ui_toggle");
            if id == "vim" {
                progress.settings.vim = !progress.settings.vim;
            } else if !progress.settings.disabled.remove(&id) {
                progress.settings.disabled.insert(id);
            }
            progress.save();
            self.editor.set_features(features_for(content, progress));
        }
    }

    /// Debug: whether a run finished and produced output.
    pub fn has_result(&self) -> bool {
        self.pending.is_none() && !self.auto_run && self.console.len() > 2
    }

    fn brief_lines(&self, cols: usize, hints_shown: usize) -> Vec<RichLine> {
        let mut md = String::new();
        md.push_str("# Lesson\n");
        md.push_str(self.def.lesson.trim());
        md.push_str("\n\n# Your task\n");
        md.push_str(self.def.task.trim());
        md.push('\n');
        if !self.def.hints.is_empty() {
            md.push_str(&format!("\n# Hints ({}/{})\n", hints_shown.min(self.def.hints.len()), self.def.hints.len()));
            if hints_shown == 0 {
                md.push_str("Stuck? Press F1 to ask Ferrous for a hint.\n");
            }
            for h in self.def.hints.iter().take(hints_shown) {
                md.push_str(&format!("- {}\n", h.trim()));
            }
        }
        ui::layout_rich(&md, cols, pal::TEXT)
    }

    fn console_lines(&self, cols: usize) -> Vec<RichLine> {
        let mut out = Vec::new();
        for e in &self.console {
            if e.pre {
                for line in e.text.lines() {
                    let chars: Vec<char> = line.chars().collect();
                    let color = pre_line_color(line, e.color);
                    if chars.is_empty() {
                        out.push(RichLine { segs: vec![], code: false });
                    }
                    for chunk in chars.chunks(cols.max(10)) {
                        out.push(RichLine { segs: vec![(chunk.iter().collect(), color)], code: false });
                    }
                }
            } else {
                out.extend(ui::layout_rich(&e.text, cols, e.color));
            }
            if e.gap {
                out.push(RichLine { segs: vec![], code: false });
            }
        }
        out
    }

    /// Fill the console from a run outcome. Returns true if the challenge passed.
    fn show_outcome(&mut self, outcome: Outcome, content: &Content) -> bool {
        self.console.clear();
        self.console_scroll = 0.0;
        match outcome {
            Outcome::ToolchainMissing(e) => {
                self.push(
                    "Ferrous: The forge is cold! I can't find `rustc` on this machine. Install Rust from rustup.rs, then restart the game.".into(),
                    pal::ERR,
                    false,
                );
                self.push(e, pal::DIM, true);
                false
            }
            Outcome::Rejected(why) => {
                self.push(format!("Ferrous: {why}"), pal::WARN, false);
                false
            }
            Outcome::CompileFailed { diags } => {
                let all_errors: Vec<&Diagnostic> = diags.iter().filter(|d| d.error).collect();
                // When the player's own code has errors, errors inside the hidden checks are
                // almost always knock-on effects of them; hide those until the code compiles.
                let own_errors = all_errors.iter().any(|d| !d.in_hidden_tests);
                let hidden_count = all_errors.iter().filter(|d| d.in_hidden_tests).count();
                let errors: Vec<&Diagnostic> =
                    all_errors.iter().copied().filter(|d| !own_errors || !d.in_hidden_tests).collect();
                let n = errors.len();
                self.push(
                    format!("[X] The forge rejected your code: {n} error{}.", if n == 1 { "" } else { "s" }),
                    pal::ERR,
                    false,
                );
                let error_diags: Vec<Diagnostic> = diags.iter().filter(|d| d.error).cloned().collect();
                self.set_markers(&error_diags);
                let mut advised: BTreeSet<String> = BTreeSet::new();
                let mut hidden_noted = false;
                for d in &errors {
                    if let Some(code) = &d.code {
                        if advised.insert(code.clone()) {
                            if let Some(advice) = content.error_advice.get(code) {
                                self.push(format!("Ferrous ({code}): {advice}"), pal::STORY, false);
                            }
                        }
                    }
                    if d.in_hidden_tests && !hidden_noted {
                        hidden_noted = true;
                        self.push(
                            "Ferrous: This error is inside the hidden checks, not your code. The checks call your functions exactly as the task describes -- compare your function names, parameter types and return types with the task.".into(),
                            pal::STORY,
                            false,
                        );
                    }
                }
                for d in &errors {
                    self.push(d.rendered.clone(), pal::TEXT, true);
                }
                if own_errors && hidden_count > 0 {
                    self.push(
                        format!("({hidden_count} more error(s) in the hidden checks are hidden -- they usually disappear once your own code compiles.)"),
                        pal::FAINT,
                        false,
                    );
                }
                let warns: Vec<&Diagnostic> = diags.iter().filter(|d| !d.error).collect();
                if !warns.is_empty() {
                    self.push(format!("(+{} warning(s) not shown until the errors are fixed)", warns.len()), pal::FAINT, false);
                }
                false
            }
            Outcome::Ran { warnings, passed, timed_out, stdout, stderr, exit_ok, tests, expected } => {
                self.set_markers(&warnings);
                if timed_out {
                    self.push(
                        "[X] Your program ran for more than 5 seconds, so Ferrous pulled the plug. Is there a loop that never ends?".into(),
                        pal::ERR,
                        false,
                    );
                }
                match self.def.mode {
                    CheckMode::Stdout => {
                        if passed {
                            self.push("[OK] Perfect -- that's exactly the right output!".into(), pal::OK, false);
                        } else if !exit_ok && !timed_out {
                            self.push("[X] Your program crashed (it panicked):".into(), pal::ERR, false);
                            self.push(clean_panic(&stderr), pal::ERR, true);
                        } else if !timed_out {
                            self.push("[X] It compiles and runs, but the output isn't right yet.".into(), pal::WARN, false);
                        }
                        self.push("Your program printed:".into(), pal::DIM, false);
                        let shown = if stdout.trim().is_empty() { "(nothing)".to_string() } else { stdout.clone() };
                        self.push(shown, pal::TEXT, true);
                        if !passed {
                            self.push("Expected:".into(), pal::DIM, false);
                            self.push(expected.trim_end().to_string(), pal::OK, true);
                            if let Some(line) = first_difference(&stdout, &expected) {
                                self.push(format!("The first difference is on line {line}."), pal::WARN, false);
                            }
                        }
                    }
                    CheckMode::Test => {
                        let ok = tests.iter().filter(|t| t.passed).count();
                        if passed {
                            self.push(format!("[OK] All {ok} checks passed!"), pal::OK, false);
                        } else if !tests.is_empty() {
                            self.push(format!("[X] {ok}/{} checks passed.", tests.len()), pal::WARN, false);
                        }
                        // Failures first: they're what the player needs to read.
                        for t in tests.iter().filter(|t| !t.passed) {
                            self.push_tight(format!("[FAILED] {}", t.name), pal::ERR, false);
                            if !t.message.is_empty() {
                                self.push(indent(&clean_todo(&t.message)), pal::TEXT, true);
                            }
                        }
                        for t in tests.iter().filter(|t| t.passed) {
                            self.push_tight(format!("[ok] {}", t.name), pal::OK, false);
                        }
                        if !tests.is_empty() {
                            self.push_tight(String::new(), pal::TEXT, false);
                        }
                        if tests.is_empty() && !timed_out {
                            self.push("The checks didn't run. Output:".into(), pal::ERR, false);
                            self.push(format!("{stdout}\n{stderr}"), pal::TEXT, true);
                        }
                    }
                }
                if !warnings.is_empty() {
                    self.push(
                        format!("Warnings ({}): your code works, but the compiler has some advice. Hover the yellow squiggles.", warnings.len()),
                        pal::WARN,
                        false,
                    );
                }
                if passed {
                    self.push("Press Continue (Ctrl+Enter) to return to the island.".into(), pal::ACCENT, false);
                }
                passed
            }
        }
    }

    fn set_markers(&mut self, diags: &[Diagnostic]) {
        self.editor.markers = diags
            .iter()
            .filter_map(|d| {
                let line = d.line?;
                let msg = match &d.code {
                    Some(c) => format!("{} [{c}]", d.message),
                    None => d.message.clone(),
                };
                Some(Marker {
                    row: line - 1,
                    col_start: d.col_start,
                    col_end: d.col_end,
                    error: d.error,
                    message: msg,
                    fixes: d.fixes.clone(),
                })
            })
            .collect();
    }
}

fn pre_line_color(line: &str, base: Color) -> Color {
    let t = line.trim_start();
    if t.starts_with("error") {
        pal::ERR
    } else if t.starts_with("warning") {
        pal::WARN
    } else if t.starts_with("help") || t.starts_with("= help") || t.contains("+ ") && t.starts_with(|c: char| c.is_ascii_digit()) {
        pal::OK
    } else if t.contains('^') && t.trim_start_matches(|c: char| c.is_ascii_digit() || c == ' ' || c == '|').starts_with('^') {
        pal::ERR
    } else if t.starts_with("-->") || t.starts_with('|') || t.starts_with("= note") {
        pal::DIM
    } else {
        base
    }
}

fn indent(s: &str) -> String {
    s.lines().map(|l| format!("    {l}")).collect::<Vec<_>>().join("\n")
}

fn clean_panic(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|l| !l.starts_with("note: run with"))
        .map(|l| {
            if l.starts_with("thread 'main' panicked at") { "Your program panicked at:" } else { l }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn clean_todo(msg: &str) -> String {
    if msg.contains("not yet implemented") {
        format!("{msg}\n(That's a `todo!()` -- replace it with your code.)")
    } else {
        msg.to_string()
    }
}

fn first_difference(got: &str, expected: &str) -> Option<usize> {
    let g = runner::normalize(got);
    let e = runner::normalize(expected);
    let gl: Vec<&str> = g.lines().collect();
    let el: Vec<&str> = e.lines().collect();
    (0..gl.len().max(el.len())).find(|&i| gl.get(i) != el.get(i)).map(|i| i + 1)
}
