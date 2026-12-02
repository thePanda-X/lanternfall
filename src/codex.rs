//! The Codex: a journal of every lesson the player has completed.

use crate::content::Content;
use crate::save::Progress;
use crate::ui::{self, UI_FONT, pal};
use macroquad::prelude::*;

pub struct Codex {
    selected: usize,
    scroll: f32,
}

impl Codex {
    pub fn new() -> Self {
        Codex { selected: 0, scroll: 0.0 }
    }

    /// Returns true when the player closes the codex.
    pub fn frame(&mut self, content: &Content, progress: &Progress) -> bool {
        let sw = screen_width();
        let sh = screen_height();
        clear_background(pal::BG);
        let entries: Vec<_> = content.ordered_challenges().into_iter().filter(|c| progress.is_done(&c.id)).collect();

        ui::text_at("CODEX", 24.0, 16.0, 40, pal::ACCENT);
        ui::text_at("Everything you've learned so far.  [Up/Down] browse  [Esc/C] close", 24.0, 56.0, UI_FONT, pal::DIM);
        if ui::button(Rect::new(sw - 140.0, 16.0, 120.0, 36.0), "Close [Esc]", true, false)
            || is_key_pressed(KeyCode::Escape)
            || is_key_pressed(KeyCode::C)
        {
            return true;
        }

        let list = Rect::new(16.0, 90.0, 320.0, sh - 106.0);
        let body = Rect::new(list.x + list.w + 12.0, 90.0, sw - list.w - 44.0, sh - 106.0);
        ui::panel(list, pal::PANEL, pal::BORDER);
        ui::panel(body, pal::PANEL, pal::BORDER);

        if entries.is_empty() {
            ui::text_at("No entries yet. Help someone on the island!", body.x + 16.0, body.y + 16.0, UI_FONT, pal::DIM);
            return false;
        }
        if is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) {
            self.selected = (self.selected + 1).min(entries.len() - 1);
            self.scroll = 0.0;
        }
        if is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) {
            self.selected = self.selected.saturating_sub(1);
            self.scroll = 0.0;
        }
        self.selected = self.selected.min(entries.len() - 1);

        let lh = 30.0;
        let mut last_chapter = String::new();
        let mut y = list.y + 10.0;
        for (i, c) in entries.iter().enumerate() {
            let chapter = content.island_of(&c.id).map(|i| i.chapter.clone()).unwrap_or_default();
            if chapter != last_chapter {
                ui::text_at(&chapter, list.x + 12.0, y + 4.0, UI_FONT, pal::FAINT);
                y += lh;
                last_chapter = chapter;
            }
            let r = Rect::new(list.x + 6.0, y, list.w - 12.0, lh - 2.0);
            if i == self.selected {
                draw_rectangle(r.x, r.y, r.w, r.h, pal::PANEL_LIGHT);
                draw_rectangle(r.x, r.y, 3.0, r.h, pal::ACCENT);
            }
            if ui::mouse_in(r) && is_mouse_button_pressed(MouseButton::Left) {
                self.selected = i;
                self.scroll = 0.0;
            }
            let color = if i == self.selected { pal::TEXT } else { pal::DIM };
            ui::text_at(&c.title, r.x + 12.0, r.y + 4.0, UI_FONT, color);
            y += lh;
        }

        let c = entries[self.selected];
        let inner = Rect::new(body.x + 18.0, body.y + 14.0, body.w - 36.0, body.h - 28.0);
        let cols = (inner.w / ui::char_w(UI_FONT)) as usize;
        let md = format!("# {}\n{}", c.title, c.lesson);
        let lines = ui::layout_rich(&md, cols, pal::TEXT);
        let h = lines.len() as f32 * ui::line_h(UI_FONT);
        if ui::mouse_in(body) {
            self.scroll -= ui::wheel_notches() * ui::line_h(UI_FONT) * 3.0;
        }
        self.scroll = self.scroll.clamp(0.0, (h - inner.h + 10.0).max(0.0));
        ui::draw_rich(&lines, inner, self.scroll, UI_FONT);
        ui::draw_scrollbar(Rect::new(body.x, inner.y, body.w - 4.0, inner.h), self.scroll, h);
        false
    }
}
