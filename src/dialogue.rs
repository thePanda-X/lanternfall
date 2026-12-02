//! Typewriter dialogue box with speaker portraits.

use crate::audio;
use crate::content::Line;
use crate::sprites::{self, SpriteKind, SpriteParams};
use crate::ui::{self, UI_FONT, pal};
use macroquad::prelude::*;

/// What should happen after the dialogue finishes.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    Nothing,
    OpenChallenge(String),
    Sail(String),
    IslandComplete,
    /// Show the "new item unlocked" card for these upgrade ids, then continue.
    Unlock(Vec<String>, Box<After>),
    /// Roll the ending credits.
    Credits,
}

/// A speaker's look and voice.
pub struct Speaker {
    pub portrait: Option<(SpriteKind, Option<Color>)>,
    /// Voice sound name (e.g. "voice_fisher"), played as babble while text types out.
    pub voice: Option<String>,
    /// Sound when this speaker starts talking after someone else (e.g. the Static's crackle).
    pub entrance: Option<String>,
}

pub struct Dialogue {
    lines: Vec<(Line, Speaker)>,
    idx: usize,
    shown: f32,
    chars_per_sec: f32,
    /// Letters typed since the last voice blip.
    letters: u32,
    last_blip: f64,
    line_started: bool,
    pub after: After,
}

/// Play a voice blip every this many letters.
const LETTERS_PER_BLIP: u32 = 3;

impl Dialogue {
    /// `speaker` maps a speaker name to their portrait and voice.
    pub fn new(lines: Vec<Line>, after: After, speaker: &dyn Fn(&str) -> Speaker, chars_per_sec: f32) -> Self {
        let lines = lines.into_iter().map(|l| {
            let sp = speaker(&l.who);
            (l, sp)
        });
        Dialogue {
            lines: lines.collect(),
            idx: 0,
            shown: 0.0,
            chars_per_sec,
            letters: LETTERS_PER_BLIP - 1,
            last_blip: -1.0,
            line_started: false,
            after,
        }
    }

    /// Returns true when the dialogue is finished.
    pub fn update(&mut self, advance: bool) -> bool {
        let Some((line, speaker)) = self.lines.get(self.idx) else { return true };
        if !self.line_started {
            self.line_started = true;
            if let Some(s) = &line.sound {
                audio::play(s);
            }
            let prev = if self.idx > 0 { self.lines.get(self.idx - 1).map(|(l, _)| l.who.as_str()) } else { None };
            // A line with its own sound replaces the entrance sting (never both).
            if let (Some(e), None) = (&speaker.entrance, &line.sound) {
                if prev != Some(line.who.as_str()) {
                    audio::play(e);
                }
            }
        }
        let chars: Vec<char> = line.say.chars().collect();
        let total = chars.len() as f32;
        let before = self.shown as usize;
        self.shown = (self.shown + get_frame_time() * self.chars_per_sec).min(total);
        // Voice babble for the letters that just appeared.
        if let Some(voice) = &speaker.voice {
            let new_letters = chars[before.min(chars.len())..(self.shown as usize).min(chars.len())]
                .iter()
                .filter(|c| c.is_alphanumeric())
                .count() as u32;
            self.letters += new_letters;
            let now = get_time();
            if new_letters > 0 && self.letters >= LETTERS_PER_BLIP && now - self.last_blip > 0.09 {
                self.letters = 0;
                self.last_blip = now;
                audio::play(voice);
            }
        }
        if advance {
            if self.shown < total {
                self.shown = total;
            } else {
                self.idx += 1;
                self.shown = 0.0;
                self.letters = LETTERS_PER_BLIP - 1;
                self.line_started = false;
                if self.idx < self.lines.len() {
                    audio::play("ui_next");
                }
            }
        }
        self.idx >= self.lines.len()
    }

    pub fn draw(&self) {
        let Some((line, speaker)) = self.lines.get(self.idx) else { return };
        let portrait = &speaker.portrait;
        let sw = screen_width();
        let sh = screen_height();
        let w = (sw - 80.0).min(980.0);
        let h = 170.0;
        let x = (sw - w) / 2.0;
        let y = sh - h - 24.0;
        ui::panel(Rect::new(x, y, w, h), Color::new(0.07, 0.08, 0.12, 1.0), pal::ACCENT);

        let mut text_x = x + 22.0;
        if let Some((kind, tint)) = portrait {
            let pr = Rect::new(x + 16.0, y + 16.0, 120.0, h - 32.0);
            ui::panel(pr, pal::PANEL_LIGHT, pal::BORDER);
            // Largest whole-number scale that fits the frame (keeps pixels crisp).
            let scale = match sprites::frame_size(*kind) {
                Some(f) => ((pr.w - 12.0) / f.x).min((pr.h - 12.0) / f.y).floor().clamp(1.0, 5.0),
                None => 5.0,
            };
            let params = SpriteParams { t: get_time() as f32, tint: *tint, scale, active: true, ..Default::default() };
            let foot_y = match sprites::frame_size(*kind) {
                // Center the sprite's visible height vertically in the portrait box.
                Some(_) => (pr.y + pr.h / 2.0 + sprites::height(*kind) * scale / 2.0).round(),
                None if matches!(kind, SpriteKind::Boat) => pr.y + pr.h - 4.0,
                None => pr.y + pr.h - 14.0,
            };
            sprites::draw_sprite(*kind, pr.x + pr.w / 2.0, foot_y, &params);
            text_x = pr.x + pr.w + 20.0;
        }

        // Name tag.
        let name_w = ui::char_w(UI_FONT) * line.who.chars().count() as f32 + 24.0;
        ui::panel(Rect::new(text_x - 8.0, y - 16.0, name_w, 30.0), pal::ACCENT_DARK, pal::ACCENT);
        ui::text_at(&line.who, text_x + 4.0, y - 11.0, UI_FONT, pal::TEXT);

        let shown: String = line.say.chars().take(self.shown as usize).collect();
        let cols = ((x + w - 22.0 - text_x) / ui::char_w(UI_FONT)) as usize;
        let rich = ui::layout_rich(&shown, cols, pal::TEXT);
        ui::draw_rich(&rich, Rect::new(text_x, y + 26.0, x + w - text_x - 16.0, h - 40.0), 0.0, UI_FONT);

        let total = line.say.chars().count();
        if self.shown as usize >= total {
            let blink = (get_time() * 3.0) as i64 % 2 == 0;
            if blink {
                let ax = x + w - 30.0;
                let ay = y + h - 26.0;
                draw_triangle(vec2(ax, ay), vec2(ax + 12.0, ay), vec2(ax + 6.0, ay + 7.0), pal::ACCENT);
            }
        }
        ui::text_at(
            &format!("{}/{}", self.idx + 1, self.lines.len()),
            x + w - 70.0,
            y + 8.0,
            UI_FONT,
            pal::FAINT,
        );
    }
}
