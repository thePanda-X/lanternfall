//! The ending credits: a night sky over the sea with every island's beacon lit, the great
//! Lighthouse sweeping its beam, and the credits text (content/credits.toml) scrolling up.

use crate::i18n::tr;
use crate::assets;
use crate::ui::{self, UI_FONT, pal};
use macroquad::prelude::*;

const SCROLL_SPEED: f32 = 34.0;

pub struct Credits {
    t: f32,
    lines: Vec<String>,
    islands: Vec<String>,
}

impl Credits {
    pub fn new(lines: Vec<String>, islands: Vec<String>) -> Self {
        Credits { t: 0.0, lines, islands }
    }

    /// Draw a frame. Returns true when the player continues past the end (or skips).
    pub fn frame(&mut self, pressed: bool) -> bool {
        self.t += get_frame_time();
        let t = self.t;
        let sw = ui::sw();
        let sh = ui::sh();
        // Night sky fading to a dawn glow at the horizon.
        for i in 0..24 {
            let f = i as f32 / 24.0;
            let c = Color::new(0.04 + f * 0.10, 0.05 + f * 0.08, 0.13 + f * 0.10, 1.0);
            draw_rectangle(0.0, f * sh * 0.72, sw, sh * 0.72 / 24.0 + 1.0, c);
        }
        for i in 0..90u32 {
            let x = ((i * 7919) % 1000) as f32 / 1000.0 * sw;
            let y = ((i * 104_729) % 1000) as f32 / 1000.0 * sh * 0.65;
            let tw = ((t * 1.3 + i as f32).sin() * 0.5 + 0.5) * 0.8;
            draw_rectangle(x.round(), y.round(), 2.0, 2.0, Color::new(1.0, 1.0, 0.92, tw));
        }
        // Sea.
        let horizon = sh * 0.72;
        draw_rectangle(0.0, horizon, sw, sh - horizon, Color::from_hex(0x1b3550));
        for i in 0..40 {
            let y = horizon + 8.0 + (i % 12) as f32 * (sh - horizon) / 12.0;
            let x = ((i * 97) % 100) as f32 / 100.0 * sw + (t * 0.6 + i as f32).sin() * 12.0;
            draw_rectangle(x, y, 26.0, 3.0, Color::from_hex(0x2a5d8a));
        }
        // Every beacon in the archipelago, lit, along the horizon.
        let a = assets::get();
        // The island beacons on either side of the central Lighthouse (which is the last island's
        // light, so it isn't repeated here).
        let n = self.islands.len().saturating_sub(1).max(2);
        let left = n / 2;
        for i in 0..n {
            let x = if i < left {
                sw * (0.06 + 0.34 * i as f32 / (left.max(2) - 1) as f32)
            } else {
                let j = i - left;
                sw * (0.60 + 0.34 * j as f32 / ((n - left).max(2) - 1) as f32)
            };
            let y = horizon + 6.0;
            draw_ellipse(x, y + 2.0, 30.0, 7.0, 0.0, Color::from_hex(0x18241c));
            let glow = 0.18 + 0.06 * (t * 2.0 + i as f32).sin();
            if let Some(b) = a.sprite("beacon") {
                let l = vec2(x, y) - b.anchor * 2.0 + b.light.unwrap_or(vec2(8.0, 13.0)) * 2.0;
                let _ = (l, glow);
                b.draw(1 + ((t * 6.0) as u32 + i as u32) % 3, 0, x, y, 2.0, None);
            } else {
                draw_circle(x, y - 30.0, 6.0, pal::ACCENT);
            }
        }
        // The great Lighthouse in the middle, beam sweeping.
        let cx = sw * 0.5;
        if let Some(lh) = a.sprite("lighthouse") {
            let base = vec2(cx, horizon + 8.0);
            draw_ellipse(cx, base.y + 2.0, 54.0, 9.0, 0.0, Color::from_hex(0x18241c));
            let l = base - lh.anchor * 2.0 + lh.light.unwrap_or(vec2(16.0, 20.0)) * 2.0;
            // The beam sweeps out over the sea toward each island in turn.
            let ang = t * 0.9;
            let dir = vec2(ang.cos(), -0.04 + ang.sin() * 0.06).normalize();
            let perp = vec2(-dir.y, dir.x);
            for (len, w, al) in [(sw * 0.9, 60.0, 0.06), (sw * 0.6, 34.0, 0.08)] {
                let tip = l + dir * len;
                draw_triangle(l, tip + perp * w, tip - perp * w, Color::new(1.0, 0.9, 0.6, al));
            }
            lh.draw(1 + ((t * 6.0) as u32) % 3, 0, base.x, base.y, 2.0, None);
        }

        // Scrolling text.
        let lh = ui::line_h(UI_FONT) + 6.0;
        let total = self.lines.len() as f32 * lh;
        let start_y = sh - t * SCROLL_SPEED;
        let end_y = (sh * 0.22 - total).min(start_y);
        let y0 = start_y.max(end_y);
        // Keep the bottom strip for the prompt: lines fade out before they reach it.
        let strip = sh - 56.0;
        for (i, line) in self.lines.iter().enumerate() {
            let y = y0 + i as f32 * lh;
            if y < -lh || y > strip - lh {
                continue;
            }
            // Fade near the top of the screen.
            let a = (y / 80.0).clamp(0.0, 1.0);
            let (text, color) = if let Some(h) = line.strip_prefix("# ") {
                (h, pal::ACCENT)
            } else if let Some(h) = line.strip_prefix("## ") {
                (h, pal::STRONG)
            } else {
                (line.as_str(), pal::TEXT)
            };
            let a = a.min(((strip - lh - y) / 60.0).clamp(0.0, 1.0));
            // A soft dark band behind each line, so it reads over the lighthouse and the sea.
            if !text.is_empty() {
                let w = ui::measure(text, UI_FONT) + 28.0;
                draw_rectangle(sw / 2.0 - w / 2.0, y - 3.0, w, lh - 2.0, Color::new(0.02, 0.03, 0.07, 0.55 * a));
            }
            ui::text_centered(text, sw / 2.0, y, UI_FONT, Color::new(color.r, color.g, color.b, a));
        }
        let finished = start_y <= end_y;
        if finished || t > 4.0 {
            let blink = 0.5 + 0.5 * (t * 3.0).sin().abs();
            let prompt = if finished { tr("Press E / Enter to continue") } else { tr("Press E / Enter / Esc to skip") };
            draw_rectangle(0.0, sh - 46.0, sw, 46.0, Color::new(0.02, 0.03, 0.07, 0.7));
            ui::text_centered(prompt, sw / 2.0, sh - 34.0, UI_FONT, Color::new(pal::DIM.r, pal::DIM.g, pal::DIM.b, blink));
        }
        pressed && (finished || t > 4.0)
    }
}
