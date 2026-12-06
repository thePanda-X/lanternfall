//! The coding screen: lesson + task on the left, editor and console on the right.

use crate::audio;
use crate::content::{ChallengeDef, CheckMode, Content};
use crate::editor::{Editor, Features, Keymap, Marker, Request};
use crate::i18n::{Lang, tr, trf};
use crate::input::FrameInput;
use crate::pause::{PauseEvent, PauseMenu};
use crate::runner::{self, Diagnostic, Finished, Job, Outcome, Task};
use crate::save::{self, Progress};
use crate::ui::{self, RichLine, UI_FONT, pal};
use macroquad::prelude::*;
use std::collections::BTreeSet;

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
    /// The challenge in the language being read.
    def: ChallengeDef,
    /// The language the code in the editor was started in. Its starter's strings and the
    /// expected output belong together, so runs are checked in this language.
    code_lang: Lang,
    /// `code_lang`'s hidden tests and expected output, when it isn't the reading language.
    checks: Option<(String, String)>,
    chapter: String,
    editor: Editor,
    brief_scroll: f32,
    console: Vec<ConsoleEntry>,
    console_scroll: f32,
    console_follow_top: bool,
    /// With the editor maximized, the console shows only once there's something to see (a
    /// run), until the player closes it.
    console_open: bool,
    pending: Option<Task<Finished>>,
    /// The editor's `edit_seq` when the pending run started: if it changed by the time the
    /// result is in, the result's line numbers no longer match the code.
    pending_seq: u64,
    /// The last result's error marks were left out because the code changed during the run.
    stale_marks: bool,
    /// Whether the result being shown matches the code in the editor (see `take_result`).
    marks_fresh: bool,
    /// rustfmt running in the background (Format on Save), with the edit it formatted and
    /// whether to say "Formatted." when done.
    formatting: Option<(Task<Option<String>>, u64, bool)>,
    /// The player asked to leave while a run was going: close as soon as it finishes
    /// (so a correct solution still counts).
    close_after_run: bool,
    pending_kind: RunKind,
    run_started: f64,
    solved: bool,
    was_solved_before: bool,
    reset_armed_at: f64,
    last_save: f64,
    auto_run: bool,
    /// Live check (Lantern Language Server) in flight, with the edit it checked.
    checking: Option<(Task<Vec<Diagnostic>>, u64)>,
    checked_seq: u64,
    lls_errors: Option<(usize, usize)>,
    /// The settings panel (F2), shared with the pause menu.
    settings: Option<PauseMenu>,
    debug_keys: Option<String>,
    /// Open/close "workbench unfolds" animation.
    anim_t: f32,
    closing: Option<(f32, bool)>,
    rt: Option<RenderTarget>,
    /// Screen point the workbench unfolds from (the player's position).
    origin: Vec2,
}

const OPEN_TIME: f32 = 0.45;
const CLOSE_TIME: f32 = 0.3;

fn ease_out_back(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let c1 = 1.4;
    1.0 + (c1 + 1.0) * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

/// The vim keymap for the player's settings and unlocked features.
pub fn keymap_for(content: &Content, progress: &Progress) -> Keymap {
    let f = features_for(content, progress);
    Keymap::new(&progress.settings.vim_leader, &progress.settings.vim_keys, &|id| f.get(id))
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
        let (code, code_lang) = if std::env::var("LF_SOLVE").is_ok() && !def.solution.is_empty() {
            (def.solution.clone(), content.lang)
        } else {
            match save::load_code(&def.id) {
                Some(code) => (code, save::code_lang(&def.id)),
                None => (def.starter.clone(), content.lang),
            }
        };
        let was_solved_before = progress.is_done(&def.id);
        let mut s = CodingScreen {
            id: def.id.clone(),
            def: def.clone(),
            code_lang,
            checks: None,
            chapter,
            editor: Editor::new(&code),
            brief_scroll: std::env::var("LF_BRIEF_SCROLL").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            console: vec![],
            console_scroll: 0.0,
            console_follow_top: true,
            console_open: false,
            pending: None,
            pending_seq: 0,
            stale_marks: false,
            marks_fresh: true,
            formatting: None,
            close_after_run: false,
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
            settings: std::env::var("LF_SETTINGS").is_ok().then(PauseMenu::settings_only),
            debug_keys: std::env::var("LF_KEYS").ok(),
            anim_t: 0.0,
            closing: None,
            rt: None,
            origin: vec2(ui::sw() / 2.0, ui::sh() * 0.6),
        };
        s.editor.docs = content.docs.clone();
        s.editor.set_features(features_for(content, progress));
        s.editor.set_keymap(keymap_for(content, progress));
        s.say_intro();
        s.load_checks(content);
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
                self.push(trf("New editor upgrade -- **{name}**: {summary}", &[("name", &u.name), ("summary", &u.summary)]), pal::ACCENT, false);
                any = true;
            }
        }
        if any {
            // News worth showing even with the editor maximized.
            self.console_open = true;
            self.push(tr("Press F2 to see your editor upgrades or switch them off.").into(), pal::DIM, false);
            progress.save();
        }
    }

    fn say_intro(&mut self) {
        self.console.clear();
        let mode = match self.def.mode {
            CheckMode::Stdout => tr("Ferrous will run your program and compare what it prints."),
            CheckMode::Test => tr("Ferrous will run hidden checks against your functions."),
        };
        self.push(trf("Ferrous: Write your code on the right, then press Run (Ctrl+Enter). {mode}", &[("mode", &mode)]), pal::STORY, false);
        if self.id == "voice_box" && !self.was_solved_before {
            self.push(tr("(Prefer vim keybindings? Press F2 for editor settings.)").into(), pal::DIM, false);
        }
        if self.was_solved_before {
            self.push(tr("You already solved this one. Feel free to experiment.").into(), pal::OK, false);
        }
    }

    fn push(&mut self, text: String, color: Color, pre: bool) {
        self.console.push(ConsoleEntry { text, color, pre, gap: true });
    }

    /// Push without a blank line after (for lists).
    fn push_tight(&mut self, text: String, color: Color, pre: bool) {
        self.console.push(ConsoleEntry { text, color, pre, gap: false });
    }

    /// Show the challenge in another language (the player switched languages). The code
    /// keeps being checked in the language it was started in.
    pub fn relocalize(&mut self, content: &Content) {
        if let Some(def) = content.challenges.get(&self.id) {
            self.def = def.clone();
            self.chapter = content.island_of(&def.id).map(|i| i.chapter.clone()).unwrap_or_default();
        }
        self.load_checks(content);
    }

    /// Fetch the hidden tests and expected output for `code_lang` if it isn't the reading language.
    fn load_checks(&mut self, content: &Content) {
        self.checks = None;
        if self.code_lang == content.lang {
            return;
        }
        match checks_in(self.code_lang, &self.id) {
            Some(checks) => {
                self.checks = Some(checks);
                self.push(
                    trf(
                        "Your code was started in {lang}, so it's checked against the {lang} version of this challenge. Reset code to start over in this language.",
                        &[("lang", &self.code_lang.native_name())],
                    ),
                    pal::DIM,
                    false,
                );
            }
            // Can't load it: check in the reading language instead.
            None => self.code_lang = content.lang,
        }
    }

    /// The challenge as runs check it (see `code_lang`).
    fn job_def(&self) -> ChallengeDef {
        let mut def = self.def.clone();
        if let Some((tests, expected)) = &self.checks {
            def.tests = tests.clone();
            def.expected_stdout = expected.clone();
        }
        def
    }

    fn save_code(&mut self) {
        save::save_code(&self.id, &self.editor.text(), self.code_lang);
        self.editor.dirty = false;
        self.last_save = get_time();
    }

    /// Save the code now (e.g. the game is quitting).
    pub fn save_now(&mut self) {
        self.save_code();
    }

    /// Start rustfmt over the code if the Format on Save upgrade is on. It runs in the
    /// background; the result replaces the code only if it wasn't edited meanwhile.
    fn format_if_enabled(&mut self, announce: bool) {
        if !self.editor.features().format_on_save {
            return;
        }
        self.formatting = Some((runner::spawn_format(self.editor.text()), self.editor.edit_seq, announce));
    }

    fn poll_format(&mut self) {
        let Some((task, seq, announce)) = &self.formatting else { return };
        let Some(result) = task.try_recv() else { return };
        let (seq, announce) = (*seq, *announce);
        self.formatting = None;
        if seq != self.editor.edit_seq || self.pending.is_some() {
            return; // edited meanwhile (or a run is formatting it anyway)
        }
        if let Some(formatted) = result.filter(|f| *f != self.editor.text()) {
            self.editor.replace_keep_cursor(&formatted);
            self.save_code();
        }
        if announce {
            self.editor.set_status_public(tr("Formatted."));
        }
    }

    /// Bookkeeping shared by Run and My Tests, once the job is started.
    fn begin_run(&mut self, task: Task<Finished>, kind: RunKind) {
        // The run formats the code itself.
        self.formatting = None;
        self.pending = Some(task);
        self.pending_kind = kind;
        self.pending_seq = self.editor.edit_seq;
        self.run_started = get_time();
        self.console.clear();
        self.console_scroll = 0.0;
        self.console_open = true;
        self.editor.markers.clear();
        // The run's own diagnostics replace any live-check results.
        self.checking = None;
        self.checked_seq = self.editor.edit_seq;
    }

    fn start_run(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.save_code();
        audio::play("sfx_run");
        let mut job = Job::new(&self.job_def(), self.editor.text(), &save::build_dir());
        job.format = self.editor.features().format_on_save;
        self.begin_run(runner::spawn(job), RunKind::Challenge);
    }

    /// A finished run: apply its formatting, and work out whether its line numbers still match
    /// the code (they don't if the player typed during the run).
    fn take_result(&mut self, finished: Finished) -> Outcome {
        let unchanged = self.editor.edit_seq == self.pending_seq;
        if let (Some(formatted), true) = (&finished.formatted, unchanged) {
            self.editor.replace_keep_cursor(formatted);
            self.save_code();
            // The run checked exactly this text: no live check needed.
            self.checked_seq = self.editor.edit_seq;
        }
        self.stale_marks = false;
        self.marks_fresh = unchanged;
        finished.outcome
    }

    /// Leave the bench, or (while the code is still running) leave once the result is in.
    fn request_close(&mut self) -> Option<CodingEvent> {
        self.save_code();
        if self.pending.is_some() && self.pending_kind == RunKind::Challenge {
            if !self.close_after_run {
                self.close_after_run = true;
                self.push(tr("Finishing your run first -- Ferrous will close the bench when it's done.").into(), pal::DIM, false);
            }
            return None;
        }
        Some(CodingEvent::Close { solved: self.solved })
    }

    fn start_my_tests(&mut self) {
        if self.pending.is_some() {
            return;
        }
        self.save_code();
        audio::play("sfx_run");
        let format = self.editor.features().format_on_save;
        let task = runner::spawn_player_tests(&self.job_def(), self.editor.text(), &save::build_dir(), format);
        self.begin_run(task, RunKind::MyTests);
    }

    /// Show the result of running the player's own tests. Returns true if all passed.
    fn show_my_tests(&mut self, outcome: Outcome, content: &Content) -> bool {
        match outcome {
            Outcome::Ran { tests, warnings, timed_out, stdout, stderr, .. } => {
                self.console.clear();
                self.run_markers(&warnings);
                if timed_out {
                    let secs = runner::run_timeout(CheckMode::Test).as_secs();
                    self.push(trf("[X] Your tests ran for more than {secs} seconds and were stopped.", &[("secs", &secs)]), pal::ERR, false);
                }
                if tests.is_empty() {
                    self.push(
                        tr("Your tests: none found. Add a `#[cfg(test)] mod tests { ... }` with `#[test]` functions, then press Ctrl+T.").into(),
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
                    trf("Your tests: {ok}/{total} passed. (These are your own tests -- press Run to check the challenge.)", &[("ok", &ok), ("total", &tests.len())]),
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

    /// Where on screen the workbench unfolds from (and folds back to).
    pub fn set_origin(&mut self, p: Vec2) {
        self.origin = p;
    }

    /// True while the open/close animation plays (the world should be drawn behind it).
    pub fn animating(&self) -> bool {
        self.anim_t < OPEN_TIME || self.closing.is_some()
    }

    /// Draws the screen (with its open/close animation) and handles input.
    pub fn frame(&mut self, input: &FrameInput, content: &Content, progress: &mut Progress) -> CodingEvent {
        let dt = ui::frame_time().min(0.05);
        if self.anim_t == 0.0 {
            audio::play("ui_editor_open");
        }
        self.anim_t += dt;
        let opening = self.anim_t < OPEN_TIME;
        if let Some((t, _)) = self.closing.as_mut() {
            *t += dt;
        }
        let animating = opening || self.closing.is_some();
        let sw = ui::sw();
        let sh = ui::sh();
        if animating {
            // The bench renders off-screen at full resolution, laid out in UI pixels.
            // In real pixels (more than UI pixels on high-DPI screens), so the text is sharp and
            // the editor's clipping (in real pixels) lines up.
            let dpi = macroquad::miniquad::window::dpi_scale();
            let (pw, ph) = ((screen_width() * dpi).round(), (screen_height() * dpi).round());
            let fresh = self.rt.as_ref().is_none_or(|rt| rt.texture.width() != pw || rt.texture.height() != ph);
            if fresh {
                let rt = render_target(pw as u32, ph as u32);
                rt.texture.set_filter(FilterMode::Linear);
                self.rt = Some(rt);
            }
            let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, sw, sh));
            cam.render_target = self.rt.clone();
            set_camera(&cam);
        }
        // No input while the bench is still unfolding or folding away.
        let none = FrameInput::default();
        let ev = self.frame_inner(if animating { &none } else { input }, content, progress);
        if animating {
            ui::ui_camera();
            let p = match self.closing {
                Some((t, _)) => 1.0 - (t / CLOSE_TIME).min(1.0),
                None => (self.anim_t / OPEN_TIME).min(1.0),
            };
            self.composite(p, opening && self.closing.is_none());
        }
        if let CodingEvent::Close { solved } = ev {
            if self.closing.is_none() {
                self.closing = Some((0.0, solved));
                audio::play("ui_editor_close");
            }
        }
        match self.closing {
            Some((t, solved)) if t >= CLOSE_TIME => CodingEvent::Close { solved },
            _ => CodingEvent::None,
        }
    }

    /// Draw the off-screen workbench scaled between the origin point (p = 0) and full screen (p = 1).
    fn composite(&self, p: f32, opening: bool) {
        let Some(rt) = &self.rt else { return };
        let sw = ui::sw();
        let sh = ui::sh();
        let e = if opening { ease_out_back(p) } else { p * p * (3.0 - 2.0 * p) };
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.06, 0.7 * p.min(1.0)));
        let s = 0.06 + 0.94 * e;
        let center = self.origin.lerp(vec2(sw / 2.0, sh / 2.0), e.clamp(0.0, 1.0));
        let (w, h) = (sw * s, sh * s);
        let (x, y) = (center.x - w / 2.0, center.y - h / 2.0);
        // A lantern-gold frame around the unfolding bench.
        let glow = (1.0 - (p - 0.8).abs() * 2.0).clamp(0.0, 1.0);
        for i in 1..=4 {
            let g = i as f32 * 3.0;
            draw_rectangle_lines(x - g, y - g, w + g * 2.0, h + g * 2.0, 2.0, Color::new(1.0, 0.8, 0.35, 0.18 * glow / i as f32));
        }
        draw_texture_ex(
            &rt.texture,
            x,
            y,
            // Only a very short fade at the very start/end; the bench is solid otherwise.
            Color::new(1.0, 1.0, 1.0, (p * 5.0).min(1.0)),
            DrawTextureParams { dest_size: Some(vec2(w, h)), flip_y: true, ..Default::default() },
        );
        draw_rectangle_lines(x, y, w, h, 2.0, Color::new(pal::ACCENT.r, pal::ACCENT.g, pal::ACCENT.b, 0.8 * (1.0 - p * 0.6)));
    }

    fn frame_inner(&mut self, input: &FrameInput, content: &Content, progress: &mut Progress) -> CodingEvent {
        let sw = ui::sw();
        let sh = ui::sh();
        clear_background(pal::BG);

        // ---- layout ----
        let top = 52.0;
        let margin = 12.0;
        // Maximized: the lesson panel steps aside and the editor takes the whole bench. The
        // console comes back (shorter) when the code runs, and can be closed again.
        let maximized = progress.settings.editor_maximized;
        let show_console = !maximized || self.console_open;
        let left_w = (sw * 0.38).clamp(320.0, 640.0);
        let left = Rect::new(margin, top, left_w, sh - top - margin);
        let right_x = if maximized { margin } else { left.x + left.w + margin };
        let right_w = sw - right_x - margin;
        let editor_share = if !show_console { 1.0 } else if maximized { 0.72 } else { 0.62 };
        let editor_h = ((sh - top - margin) * editor_share).floor();
        let editor_rect = Rect::new(right_x, top + 26.0, right_w, editor_h - 26.0);
        let console_rect = Rect::new(right_x, top + editor_h + margin, right_w, sh - top - editor_h - margin * 2.0);

        // ---- poll runner ----
        let finished = self.pending.as_ref().and_then(|task| task.try_recv());
        if let Some(finished) = finished {
            self.pending = None;
            let outcome = self.take_result(finished);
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
            self.note_stale_marks();
            if self.close_after_run {
                self.close_after_run = false;
                self.save_code();
                return CodingEvent::Close { solved: self.solved };
            }
        }

        // ---- live check and formatting results ----
        self.poll_live_check(content);
        self.poll_format();

        // ---- shortcuts ----
        let f2 = input.keys.iter().any(|(k, _)| *k == KeyCode::F2);
        if f2 {
            self.settings = if self.settings.is_some() { None } else { Some(PauseMenu::settings_only()) };
            audio::play(if self.settings.is_some() { "ui_pause" } else { "ui_resume" });
        }
        let overlay = self.settings.is_some();
        let run_key = !overlay && (input.ctrl(KeyCode::Enter) || input.ctrl(KeyCode::KpEnter) || input.keys.iter().any(|(k, _)| *k == KeyCode::F5));
        let hint_key = !overlay && input.keys.iter().any(|(k, _)| *k == KeyCode::F1);
        let maximize_key = !overlay && input.keys.iter().any(|(k, _)| *k == KeyCode::F4);
        // Show/hide the console while the editor is maximized (Ctrl+J, as in VS Code).
        let console_key = !overlay && input.ctrl(KeyCode::J);
        let tests_key = !overlay && self.editor.features().test_runner && input.ctrl(KeyCode::T);
        if tests_key {
            self.start_my_tests();
        }
        if !overlay && input.ctrl(KeyCode::S) {
            self.save_code();
            self.format_if_enabled(false);
            self.editor.set_status_public(tr("Saved."));
        }
        let esc_pressed = input.keys.iter().any(|(k, _)| *k == KeyCode::Escape);
        // In vim mode (or with a popup open) Esc belongs to the editor; use :q or Back.
        let esc = esc_pressed && !overlay && !self.editor.eats_escape();

        // ---- top bar ----
        // Buttons are laid out right to left, each wide enough for its (translated) label.
        let bh = 36.0;
        let by = 8.0;
        let width = |label: &str, min: f32| (ui::measure(label, UI_FONT) + 28.0).max(min).round();
        let mut right = sw - margin;
        let solved_fresh = self.solved && !self.was_solved_before;
        let run_label = if self.pending.is_some() { tr("Running...") } else { tr("Run  [Ctrl+Enter]") };
        if solved_fresh {
            let label = tr("Continue  [Ctrl+Enter]");
            let w = width(label, 190.0);
            if ui::button(Rect::new(right - w, by, w, bh), label, true, true) || run_key || esc {
                self.save_code();
                return CodingEvent::Close { solved: true };
            }
            right -= w + 8.0;
            let label = tr("Run again");
            let w = width(label, 150.0);
            if ui::button(Rect::new(right - w, by, w, bh), label, self.pending.is_none(), false) {
                self.start_run();
            }
            right -= w + 8.0;
        } else {
            let w = width(tr("Run  [Ctrl+Enter]"), 190.0).max(width(tr("Running..."), 0.0));
            if ui::button(Rect::new(right - w, by, w, bh), run_label, self.pending.is_none(), true) || run_key {
                self.start_run();
            }
            right -= w + 8.0;
        }
        let hints_shown = progress.hints.get(&self.id).copied().unwrap_or(0);
        let hints_left = self.def.hints.len().saturating_sub(hints_shown);
        if !solved_fresh {
            let label = if hints_left > 0 { trf("Hint [F1] ({n})", &[("n", &hints_left)]) } else { tr("No more hints").into() };
            let w = width(&label, 150.0);
            if (ui::button(Rect::new(right - w, by, w, bh), &label, hints_left > 0, false) || hint_key) && hints_left > 0 {
                audio::play("sfx_hint");
                progress.hints.insert(self.id.clone(), hints_shown + 1);
                // The hint shows in the lesson panel: bring it back.
                progress.settings.editor_maximized = false;
                progress.save();
                // Jump the brief to the bottom where hints are.
                self.brief_scroll = f32::MAX;
            }
            right -= w + 8.0;
        }
        let armed = get_time() - self.reset_armed_at < 2.5;
        let w = width(tr("Reset code"), 120.0).max(width(tr("Sure?"), 0.0));
        if ui::button(Rect::new(right - w, by, w, bh), if armed { tr("Sure?") } else { tr("Reset code") }, true, false) {
            if armed {
                self.editor.replace_all(&self.def.starter);
                // The new starter is in the reading language.
                self.code_lang = crate::i18n::current();
                self.checks = None;
                self.reset_armed_at = -10.0;
                self.push(tr("Code reset to the starting version. (Ctrl+Z to undo)").into(), pal::DIM, false);
            } else {
                self.reset_armed_at = get_time();
            }
        }
        right -= w + 8.0;
        if self.editor.features().test_runner && !solved_fresh {
            let label = tr("My tests [Ctrl+T]");
            let w = width(label, 190.0);
            if ui::button(Rect::new(right - w, by, w, bh), label, self.pending.is_none(), false) {
                self.start_my_tests();
            }
            right -= w + 8.0;
        }
        let back_w = width(tr("Back [Esc]"), 110.0);
        if ui::button(Rect::new(right - back_w, by, back_w, bh), tr("Back [Esc]"), true, false) || (esc && !solved_fresh) {
            if let Some(ev) = self.request_close() {
                return ev;
            }
        }
        let right = right - back_w + 110.0;
        // Chapter and title, shortened if the buttons leave too little room (big UI scales).
        let room = ((right - 110.0 - 12.0 - (margin + 4.0)) / ui::char_w(UI_FONT)).max(4.0) as usize;
        let fit = |s: &str| if s.chars().count() > room { format!("{}...", s.chars().take(room.saturating_sub(3)).collect::<String>()) } else { s.to_string() };
        ui::text_at(&fit(&self.chapter), margin + 4.0, 8.0, UI_FONT, pal::DIM);
        ui::text_at(&fit(&self.def.title), margin + 4.0, 28.0, UI_FONT, pal::ACCENT);

        // ---- brief panel ----
        if !maximized {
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
        }

        // ---- editor ----
        let tab = Rect::new(editor_rect.x, top, 120.0, 26.0);
        draw_rectangle(editor_rect.x, top, editor_rect.w, 26.0, pal::PANEL);
        draw_rectangle(tab.x, tab.y, tab.w, tab.h, pal::CODE_BG);
        draw_rectangle(tab.x, tab.y, tab.w, 2.0, pal::ACCENT);
        let tab_label = if self.editor.dirty { "main.rs *" } else { "main.rs" };
        ui::text_at(tab_label, tab.x + 12.0, tab.y + 4.0, UI_FONT, pal::TEXT);
        // Maximize / restore, at the right end of the tab bar.
        let max_label = if maximized { tr("Restore [F4]") } else { tr("Maximize [F4]") };
        let max_w = width(tr("Restore [F4]"), 0.0).max(width(tr("Maximize [F4]"), 0.0));
        let max_rect = Rect::new(editor_rect.x + editor_rect.w - max_w - 2.0, top + 2.0, max_w, 22.0);
        if ui::button(max_rect, max_label, !overlay, false) || maximize_key {
            progress.settings.editor_maximized = !maximized;
            self.console_open = false;
            progress.save();
            audio::play("ui_select");
        }
        // Maximized with the console closed: a button to bring the last results back.
        let mut buttons_x = max_rect.x;
        if maximized && !self.console_open {
            let label = tr("Console [Ctrl+J]");
            let w = width(label, 0.0);
            buttons_x -= w + 6.0;
            if ui::button(Rect::new(buttons_x, top + 2.0, w, 22.0), label, !overlay, false) {
                self.console_open = true;
                audio::play("ui_select");
            }
        }
        if maximized && console_key {
            self.console_open = !self.console_open;
            audio::play("ui_select");
        }
        let help = if self.editor.features().vim { tr(":w save  :q back  :run  F2 settings") } else { tr("F8 next todo/error  Ctrl+/ comment  F2 settings") };
        let help_w = ui::measure(help, UI_FONT);
        if buttons_x - editor_rect.x > help_w + 160.0 {
            ui::text_at(help, buttons_x - help_w - 12.0, top + 4.0, UI_FONT, pal::FAINT);
        }
        if !overlay && !(solved_fresh && (run_key || esc)) {
            let typed = input.events.iter().any(|e| match e {
                crate::input::Ev::Char(_) => true,
                crate::input::Ev::Key(k, _) => matches!(k, KeyCode::Backspace | KeyCode::Enter | KeyCode::Delete | KeyCode::Tab),
            });
            if typed && progress.settings.typing_sounds {
                audio::type_click();
            }
            self.editor.tick();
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
                    self.save_code();
                    self.format_if_enabled(false);
                }
                Request::Run => {
                    if solved_fresh {
                        self.save_code();
                        return CodingEvent::Close { solved: true };
                    }
                    self.start_run();
                }
                Request::RunTests => {
                    if self.editor.features().test_runner {
                        self.start_my_tests();
                    }
                }
                Request::Format => {
                    if self.editor.features().format_on_save && self.pending.is_none() {
                        self.format_if_enabled(true);
                    }
                }
                Request::Zoom(step) => {
                    // The main loop applies the new size (`fonts::apply`) next frame.
                    let (lo, hi) = (*crate::fonts::SIZES.start(), *crate::fonts::SIZES.end());
                    let size = &mut progress.settings.code_font_size;
                    *size = match step {
                        0 => crate::save::Settings::default().code_font_size,
                        s => (*size as i32 + s as i32).clamp(lo as i32, hi as i32) as u16,
                    };
                    let msg = trf("Code size: {n} px  (Ctrl+0 resets)", &[("n", size)]);
                    progress.save();
                    self.editor.set_status_public(&msg);
                }
                Request::Close => {
                    if let Some(ev) = self.request_close() {
                        return ev;
                    }
                }
            }
        }
        self.maybe_live_check();

        // Autosave shortly after edits.
        if self.editor.dirty && get_time() - self.last_save > 2.0 {
            self.save_code();
        }

        // ---- console ----
        if show_console {
            self.draw_console(console_rect, solved_fresh, maximized && !overlay);
        }

        if let Some(mut pm) = self.settings.take() {
            // F2 opens/closes the panel; don't let that same key press reach it.
            let none = FrameInput::default();
            match pm.frame(if f2 { &none } else { input }, content, progress) {
                PauseEvent::SettingsChanged => {
                    progress.save();
                    audio::set_settings(&progress.settings);
                    self.editor.set_features(features_for(content, progress));
                    self.editor.set_keymap(keymap_for(content, progress));
                    self.settings = Some(pm);
                }
                PauseEvent::None => self.settings = Some(pm),
                _ => {}
            }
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

    /// The console under the editor. With the editor maximized it has a Close button.
    fn draw_console(&mut self, console_rect: Rect, solved_fresh: bool, closable: bool) {
        let border = if solved_fresh { pal::OK } else { pal::BORDER };
        ui::panel(console_rect, pal::PANEL, border);
        let mut cinner = Rect::new(console_rect.x + 14.0, console_rect.y + 10.0, console_rect.w - 28.0, console_rect.h - 20.0);
        if closable {
            let label = tr("Close [Ctrl+J]");
            let w = (ui::measure(label, UI_FONT) + 24.0).round();
            let r = Rect::new(console_rect.x + console_rect.w - w - 8.0, console_rect.y + 8.0, w, 24.0);
            // The text wraps short of the button.
            cinner.w -= w + 12.0;
            if ui::button(r, label, true, false) {
                self.console_open = false;
                audio::play("ui_select");
            }
        }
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
                &trf("Ferrous is feeding your code to the forge{dots}", &[("dots", &dots)]),
                cinner.x,
                cinner.y,
                UI_FONT,
                pal::ACCENT,
            );
        }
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
        self.checking = Some((runner::spawn_check(&self.job_def(), self.editor.text(), &build), seq));
    }

    fn poll_live_check(&mut self, _content: &Content) {
        let Some((task, seq)) = &self.checking else { return };
        let Some(diags) = task.try_recv() else { return };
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
            return tr("LLS: checking...").into();
        }
        match self.lls_errors {
            Some((0, 0)) => tr("LLS: all clear").into(),
            Some((0, 1)) => tr("LLS: 1 warning").into(),
            Some((0, w)) => trf("LLS: {n} warnings", &[("n", &w)]),
            Some((1, _)) => tr("LLS: 1 error").into(),
            Some((e, _)) => trf("LLS: {n} errors", &[("n", &e)]),
            None => tr("LLS: ready").into(),
        }
    }

    /// Debug: whether a run finished and produced output.
    pub fn has_result(&self) -> bool {
        self.pending.is_none() && !self.auto_run && self.console.len() > 2
    }

    fn brief_lines(&self, cols: usize, hints_shown: usize) -> Vec<RichLine> {
        let mut md = String::new();
        md.push_str(&format!("# {}\n", tr("Lesson")));
        md.push_str(self.def.lesson.trim());
        md.push_str(&format!("\n\n# {}\n", tr("Your task")));
        md.push_str(self.def.task.trim());
        md.push('\n');
        if !self.def.examples.trim().is_empty() {
            md.push_str(&format!("\n# {}\n", tr("Examples")));
            md.push_str(self.def.examples.trim());
            md.push('\n');
        }
        if !self.def.hints.is_empty() {
            md.push_str(&format!("\n# {} ({}/{})\n", tr("Hints"), hints_shown.min(self.def.hints.len()), self.def.hints.len()));
            if hints_shown == 0 {
                md.push_str(tr("Stuck? Press F1 to ask Ferrous for a hint."));
                md.push('\n');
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
                    tr("Ferrous: The forge is cold! I can't find `rustc` on this machine. Install Rust from rustup.rs, then restart the game.").into(),
                    pal::ERR,
                    false,
                );
                self.push(e, pal::DIM, true);
                false
            }
            Outcome::Rejected(why) => {
                self.push(trf("Ferrous: {why}", &[("why", &why)]), pal::WARN, false);
                false
            }
            Outcome::CompileFailed { diags } => {
                // The run is the freshest check: keep the LLS status in step with it.
                let errs = diags.iter().filter(|d| d.error && !d.in_hidden_tests).count();
                self.lls_errors = Some((errs, diags.len() - diags.iter().filter(|d| d.error).count()));
                let all_errors: Vec<&Diagnostic> = diags.iter().filter(|d| d.error).collect();
                // When the player's own code has errors, errors inside the hidden checks are
                // almost always knock-on effects of them; hide those until the code compiles.
                let own_errors = all_errors.iter().any(|d| !d.in_hidden_tests);
                let hidden_count = all_errors.iter().filter(|d| d.in_hidden_tests).count();
                let errors: Vec<&Diagnostic> =
                    all_errors.iter().copied().filter(|d| !own_errors || !d.in_hidden_tests).collect();
                let n = errors.len();
                self.push(
                    if n == 1 { tr("[X] The forge rejected your code: 1 error.").into() } else { trf("[X] The forge rejected your code: {n} errors.", &[("n", &n)]) },
                    pal::ERR,
                    false,
                );
                let error_diags: Vec<Diagnostic> = diags.iter().filter(|d| d.error).cloned().collect();
                self.run_markers(&error_diags);
                let mut advised: BTreeSet<String> = BTreeSet::new();
                let mut hidden_noted = false;
                for d in &errors {
                    if let Some(code) = &d.code {
                        if advised.insert(code.clone()) {
                            if let Some(advice) = content.error_advice.get(code) {
                                self.push(trf("Ferrous ({code}): {advice}", &[("code", code), ("advice", advice)]), pal::STORY, false);
                            }
                        }
                    }
                    if d.in_hidden_tests && !hidden_noted {
                        hidden_noted = true;
                        self.push(
                            tr("Ferrous: This error is inside the hidden checks, not your code. The checks call your functions exactly as the task describes -- compare your function names, parameter types and return types with the task.").into(),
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
                        trf("({n} more error(s) in the hidden checks are hidden -- they usually disappear once your own code compiles.)", &[("n", &hidden_count)]),
                        pal::FAINT,
                        false,
                    );
                }
                let warns: Vec<&Diagnostic> = diags.iter().filter(|d| !d.error).collect();
                if !warns.is_empty() {
                    self.push(trf("(+{n} warning(s) not shown until the errors are fixed)", &[("n", &warns.len())]), pal::FAINT, false);
                }
                false
            }
            Outcome::Ran { warnings, passed, timed_out, stdout, stderr, exit_ok, tests, expected } => {
                self.lls_errors = Some((0, warnings.len()));
                self.run_markers(&warnings);
                if timed_out {
                    let secs = runner::run_timeout(self.def.mode).as_secs();
                    let msg = match self.def.mode {
                        CheckMode::Stdout => {
                            trf("[X] Your program ran for more than {secs} seconds, so Ferrous pulled the plug. Is there a loop that never ends?", &[("secs", &secs)])
                        }
                        CheckMode::Test => trf(
                            "[X] The checks ran for more than {secs} seconds, so Ferrous pulled the plug. The check marked [TIMED OUT] is the one that never finished.",
                            &[("secs", &secs)],
                        ),
                    };
                    self.push(msg, pal::ERR, false);
                }
                match self.def.mode {
                    CheckMode::Stdout => {
                        if passed {
                            self.push(tr("[OK] Perfect -- that's exactly the right output!").into(), pal::OK, false);
                        } else if !exit_ok && !timed_out {
                            self.push(tr("[X] Your program crashed (it panicked):").into(), pal::ERR, false);
                            self.push(clean_panic(&stderr), pal::ERR, true);
                        } else if !timed_out {
                            self.push(tr("[X] It compiles and runs, but the output isn't right yet.").into(), pal::WARN, false);
                        }
                        self.push(tr("Your program printed:").into(), pal::DIM, false);
                        let shown = if stdout.trim().is_empty() { tr("(nothing)").to_string() } else { stdout.clone() };
                        self.push(shown, pal::TEXT, true);
                        if !passed {
                            self.push(tr("Expected:").into(), pal::DIM, false);
                            self.push(expected.trim_end().to_string(), pal::OK, true);
                            if let Some(line) = first_difference(&stdout, &expected) {
                                self.push(trf("The first difference is on line {line}.", &[("line", &line)]), pal::WARN, false);
                            }
                        }
                    }
                    CheckMode::Test => {
                        let ok = tests.iter().filter(|t| t.passed).count();
                        if passed {
                            self.push(trf("[OK] All {ok} checks passed!", &[("ok", &ok)]), pal::OK, false);
                        } else if !tests.is_empty() {
                            self.push(trf("[X] {ok}/{total} checks passed.", &[("ok", &ok), ("total", &tests.len())]), pal::WARN, false);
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
                            self.push(tr("The checks didn't run. Output:").into(), pal::ERR, false);
                            self.push(format!("{stdout}\n{stderr}"), pal::TEXT, true);
                        }
                    }
                }
                if !warnings.is_empty() {
                    self.push(
                        if passed {
                            trf("Warnings ({n}): your code works, but the compiler has some advice. Hover the yellow squiggles.", &[("n", &warnings.len())])
                        } else {
                            trf("Warnings ({n}): the compiler also has some advice. Hover the yellow squiggles.", &[("n", &warnings.len())])
                        },
                        pal::WARN,
                        false,
                    );
                }
                if passed {
                    self.push(tr("Press Continue (Ctrl+Enter) to return to the island.").into(), pal::ACCENT, false);
                }
                passed
            }
        }
    }

    /// Mark a run's diagnostics in the editor, unless the code changed since the run started
    /// (the marks and quick fixes would land on the wrong text).
    fn run_markers(&mut self, diags: &[Diagnostic]) {
        if self.marks_fresh {
            self.set_markers(diags);
        } else {
            self.editor.markers.clear();
            self.stale_marks |= diags.iter().any(|d| d.line.is_some());
        }
    }

    /// After showing a result: say why its marks are missing, if they are.
    fn note_stale_marks(&mut self) {
        if self.stale_marks {
            self.stale_marks = false;
            self.push(tr("(You edited the code while it ran, so these results aren't marked in the editor. Run again to see them there.)").into(), pal::FAINT, false);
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

/// The hidden tests and expected output of challenge `id` in `lang`. Each language's content
/// is loaded once (it's a full parse of the content folder) and kept.
fn checks_in(lang: Lang, id: &str) -> Option<(String, String)> {
    type Checks = std::collections::HashMap<String, (String, String)>;
    static CACHE: std::sync::Mutex<Vec<(Lang, Option<Checks>)>> = std::sync::Mutex::new(Vec::new());
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if !cache.iter().any(|(l, _)| *l == lang) {
        let loaded = crate::i18n::root().and_then(|root| Content::load_from(root, lang).ok()).map(|c| {
            c.challenges.into_iter().map(|(id, c)| (id, (c.tests, c.expected_stdout))).collect::<Checks>()
        });
        cache.push((lang, loaded));
    }
    cache.iter().find(|(l, _)| *l == lang).and_then(|(_, c)| c.as_ref()?.get(id).cloned())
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

/// Make rustc's panic report friendlier: "thread 'main' (1234) panicked at main.rs:3:17:"
/// becomes "Your program crashed (panicked) on line 3:".
fn clean_panic(stderr: &str) -> String {
    stderr
        .lines()
        .filter(|l| !l.starts_with("note: run with"))
        .map(|l| match panic_line(l) {
            Some(Some(line)) => trf("Your program crashed (panicked) on line {line}:", &[("line", &line)]),
            Some(None) => tr("Your program crashed (panicked):").to_string(),
            None => l.to_string(),
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// For a "thread '...' panicked at FILE:LINE:COL:" line: Some(the line, if it's in main.rs).
pub fn panic_line(l: &str) -> Option<Option<usize>> {
    if !l.starts_with("thread '") {
        return None;
    }
    let at = l.split("panicked at ").nth(1)?;
    let mut parts = at.trim_end_matches(':').split(':');
    let file = parts.next()?;
    let line = parts.next().and_then(|n| n.parse().ok());
    Some(if file.ends_with("main.rs") { line } else { None })
}

fn clean_todo(msg: &str) -> String {
    if msg.contains("not yet implemented") {
        format!("{msg}\n{}", tr("(That's a `todo!()` -- replace it with your code.)"))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn panics_are_cleaned_up() {
        let raw = "\nthread 'main' (85956) panicked at main.rs:3:17:\nindex out of bounds\nnote: run with `RUST_BACKTRACE=1`";
        assert_eq!(clean_panic(raw), "Your program crashed (panicked) on line 3:\nindex out of bounds");
        assert_eq!(panic_line("thread 'main' panicked at src/lib.rs:9:1:"), Some(None));
        assert_eq!(panic_line("hello"), None);
    }
}
