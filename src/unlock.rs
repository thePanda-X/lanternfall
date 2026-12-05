//! The "NEW ITEM UNLOCKED" card shown when the story unlocks an editor upgrade:
//! a fanfare, the item's icon popping in over golden rays, its name and what it does,
//! then the player presses a key to continue. Several unlocks are shown one after another.

use crate::i18n::tr;
use crate::assets;
use crate::audio;
use crate::content::UpgradeDef;
use crate::ui::{self, UI_FONT, pal};
use macroquad::prelude::*;

/// Input is ignored for this long after a card appears, so a held key doesn't skip it.
const INPUT_DELAY: f32 = 0.8;
const ICON_SCALE: f32 = 4.0;

pub struct UnlockCard {
    items: Vec<UpgradeDef>,
    idx: usize,
    t: f32,
    sounded: bool,
}

/// Overshooting ease-out for a satisfying pop.
fn ease_out_back(x: f32) -> f32 {
    let x = x.clamp(0.0, 1.0);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
}

/// Draw an upgrade's icon with its bottom-center at (x, y). Falls back to a simple
/// golden gem if the icon art is missing.
pub fn draw_icon(u: &UpgradeDef, x: f32, y: f32, scale: f32) {
    if let Some(sheet) = assets::get().sprite(&u.icon_name()) {
        sheet.draw(0, 0, x, y, scale, None);
        return;
    }
    let s = 12.0 * scale;
    let c = vec2(x, y - s - 2.0 * scale);
    draw_poly(c.x, c.y, 4, s, 0.0, Color::from_hex(0xd9a441));
    draw_poly(c.x, c.y, 4, s * 0.6, 0.0, Color::from_hex(0xffe28a));
    draw_poly_lines(c.x, c.y, 4, s, 0.0, scale.max(1.0), Color::from_hex(0x1d1b26));
}

impl UnlockCard {
    pub fn new(items: Vec<UpgradeDef>) -> Self {
        UnlockCard { items, idx: 0, t: 0.0, sounded: false }
    }

    /// Draws the card (over whatever is already on screen). Returns true when done.
    pub fn frame(&mut self, continue_pressed: bool) -> bool {
        let Some(item) = self.items.get(self.idx) else { return true };
        if !self.sounded {
            self.sounded = true;
            audio::play("sfx_item");
        }
        self.t += ui::frame_time();
        let t = self.t;
        let sw = ui::sw();
        let sh = ui::sh();

        // Dim the world.
        let fade = (t / 0.25).min(1.0);
        draw_rectangle(0.0, 0.0, sw, sh, Color::new(0.02, 0.03, 0.06, 0.78 * fade));

        // Card.
        let w = (sw - 80.0).min(620.0);
        let h = 420.0;
        let pop = ease_out_back(t / 0.35);
        let cw = w * (0.85 + 0.15 * pop);
        let ch = h * (0.85 + 0.15 * pop);
        let r = Rect::new((sw - cw) / 2.0, (sh - ch) / 2.0, cw, ch);
        ui::panel(r, pal::PANEL, pal::ACCENT);
        draw_rectangle_lines(r.x + 5.0, r.y + 5.0, r.w - 10.0, r.h - 10.0, 1.0, pal::ACCENT_DARK);

        let hx = r.x + r.w / 2.0;
        let cwid = ui::char_w(UI_FONT);
        // Rays + glow behind the icon.
        let icon_base = vec2(hx, r.y + 84.0 + 32.0 * ICON_SCALE);
        let center = icon_base - vec2(0.0, 16.0 * ICON_SCALE);
        let appear = ease_out_back((t - 0.1) / 0.45);
        if appear > 0.0 {
            let n = 12;
            for i in 0..n {
                let a = t * 0.5 + i as f32 * std::f32::consts::TAU / n as f32;
                let len = 92.0 * appear.min(1.0);
                let spread = 0.11;
                let p1 = center + vec2((a - spread).cos(), (a - spread).sin()) * len;
                let p2 = center + vec2((a + spread).cos(), (a + spread).sin()) * len;
                draw_triangle(center, p1, p2, Color::new(1.0, 0.72, 0.22, 0.13));
            }
            for i in 0..6 {
                let rad = (64.0 - i as f32 * 9.0) * appear.min(1.0);
                draw_circle(center.x, center.y, rad, Color::new(1.0, 0.886, 0.541, 0.05));
            }
        }

        // The icon pops in (overshoot), then floats gently.
        let scale = ICON_SCALE * appear;
        if scale > 0.05 {
            let float = if t > 0.6 { ((t - 0.6) * 2.2).sin() * 3.0 } else { 0.0 };
            // Whole pixels once it has settled, so the art stays crisp.
            let scale = if t > 0.6 { ICON_SCALE } else { scale };
            draw_icon(item, icon_base.x, (icon_base.y + float + (1.0 - scale / ICON_SCALE) * -16.0 * ICON_SCALE).round(), scale);
        }

        // Sparkles drifting around the icon.
        for i in 0..8 {
            let seed = i as f32 * 1.7;
            let life = (t * 0.8 + seed * 0.37) % 1.0;
            let ang = seed * 2.3 + t * 0.3;
            let dist = 60.0 + life * 50.0;
            let p = center + vec2(ang.cos(), ang.sin()) * dist;
            let a = (1.0 - (life - 0.5).abs() * 2.0) * appear.clamp(0.0, 1.0);
            let s = 2.0 + (1.0 - life) * 2.0;
            draw_rectangle(p.x - s / 2.0, p.y - 0.5, s, 1.0 + s / 3.0, Color::new(1.0, 0.95, 0.75, a));
            draw_rectangle(p.x - 0.5, p.y - s / 2.0, 1.0 + s / 3.0, s, Color::new(1.0, 0.95, 0.75, a));
        }

        // Header, with a little shimmer sweeping across.
        let header = tr("NEW ITEM UNLOCKED");
        let hy = r.y + 24.0;
        let start = hx - cwid * header.chars().count() as f32 / 2.0;
        let sweep = ((t * 0.9) % 2.0) * (header.chars().count() as f32 + 8.0) - 4.0;
        for (i, ch) in header.chars().enumerate() {
            let glow = (1.0 - ((i as f32 - sweep).abs() / 3.0)).max(0.0);
            let c = Color::new(
                pal::ACCENT.r + (1.0 - pal::ACCENT.r) * glow,
                pal::ACCENT.g + (1.0 - pal::ACCENT.g) * glow,
                pal::ACCENT.b + (0.85 - pal::ACCENT.b) * glow,
                1.0,
            );
            let bob = ((t * 6.0 - i as f32 * 0.5).sin() * 1.5).round();
            ui::text_at(&ch.to_string(), start + i as f32 * cwid, hy + bob, UI_FONT, c);
        }

        // Name and description, fading in under the icon.
        let text_a = ((t - 0.35) / 0.3).clamp(0.0, 1.0);
        let ty = icon_base.y + 34.0;
        let name_c = Color::new(pal::STRONG.r, pal::STRONG.g, pal::STRONG.b, text_a);
        ui::text_centered(&item.name, hx, ty, UI_FONT, name_c);
        let cols = ((r.w - 60.0) / cwid) as usize;
        let lines = ui::layout_rich(&item.summary, cols, Color::new(pal::DIM.r, pal::DIM.g, pal::DIM.b, text_a));
        for (i, l) in lines.iter().enumerate().take(3) {
            let len: usize = l.segs.iter().map(|(s, _)| s.chars().count()).sum();
            let lx = hx - len as f32 * cwid / 2.0;
            let mut x = lx;
            for (s, c) in &l.segs {
                ui::text_at(s, x, ty + 34.0 + i as f32 * ui::line_h(UI_FONT), UI_FONT, Color::new(c.r, c.g, c.b, text_a));
                x += s.chars().count() as f32 * cwid;
            }
        }

        // Continue prompt.
        let ready = t >= INPUT_DELAY;
        if ready {
            let blink = 0.55 + 0.45 * (t * 4.0).sin().abs();
            let prompt = if self.idx + 1 < self.items.len() { tr("Press E / Enter to continue  (next item)") } else { tr("Press E / Enter to continue") };
            ui::text_centered(prompt, hx, r.y + r.h - 40.0, UI_FONT, Color::new(pal::ACCENT.r, pal::ACCENT.g, pal::ACCENT.b, blink));
        }
        if ready && continue_pressed {
            audio::play("ui_select");
            self.idx += 1;
            self.t = 0.0;
            self.sounded = false;
        }
        self.idx >= self.items.len()
    }
}
