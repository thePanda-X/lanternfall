//! The Codex: a journal of every lesson the player has completed.

use crate::i18n::tr;
use crate::content::Content;
use crate::save::Progress;
use crate::ui::{self, UI_FONT, pal};
use macroquad::prelude::*;

pub struct Codex {
    selected: usize,
    /// Lesson text scroll.
    scroll: f32,
    /// Entry list scroll.
    list_scroll: f32,
    /// Scroll the list to the selected entry on the next frame.
    follow: bool,
    /// Opened from the pause menu (closing returns there).
    pub from_pause: bool,
}

impl Codex {
    pub fn new() -> Self {
        // Debug hook (LF_CODEX_SEL=n): open on the n-th entry, for screenshots.
        let selected = std::env::var("LF_CODEX_SEL").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
        Codex { selected, scroll: 0.0, list_scroll: 0.0, follow: true, from_pause: false }
    }

    /// Returns true when the player closes the codex.
    pub fn frame(&mut self, content: &Content, progress: &Progress) -> bool {
        let sw = ui::sw();
        let sh = ui::sh();
        clear_background(pal::BG);
        let entries: Vec<_> = content.ordered_challenges().into_iter().filter(|c| progress.is_done(&c.id)).collect();

        ui::text_at(tr("CODEX"), 24.0, 16.0, 40, pal::ACCENT);
        ui::text_at(tr("Everything you've learned so far.  [Up/Down] browse  [PgUp/PgDn] read  [Esc/C] close"), 24.0, 56.0, UI_FONT, pal::DIM);
        if ui::button(Rect::new(sw - 140.0, 16.0, 120.0, 36.0), tr("Close [Esc]"), true, false)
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
            ui::text_at(tr("No entries yet. Help someone on the island!"), body.x + 16.0, body.y + 16.0, UI_FONT, pal::DIM);
            return false;
        }
        // hjkl too, a small nod to vim users.
        let moved_down = is_key_pressed(KeyCode::Down) || is_key_pressed(KeyCode::S) || is_key_pressed(KeyCode::J);
        let moved_up = is_key_pressed(KeyCode::Up) || is_key_pressed(KeyCode::W) || is_key_pressed(KeyCode::Z) || is_key_pressed(KeyCode::K);
        if moved_down && self.selected + 1 < entries.len() {
            self.selected += 1;
            self.scroll = 0.0;
            crate::audio::play("ui_move");
        }
        if moved_up && self.selected > 0 {
            self.selected -= 1;
            self.scroll = 0.0;
            crate::audio::play("ui_move");
        }
        self.selected = self.selected.min(entries.len() - 1);

        // Lay out the list (chapter headings + entries) relative to its top.
        let lh = 30.0;
        let mut rows: Vec<(f32, Option<usize>, String)> = vec![]; // (y offset, entry index, text)
        let mut last_chapter = String::new();
        let mut y = 10.0;
        for (i, c) in entries.iter().enumerate() {
            let chapter = content.island_of(&c.id).map(|i| i.chapter.clone()).unwrap_or_default();
            if chapter != last_chapter {
                rows.push((y, None, chapter.clone()));
                y += lh;
                last_chapter = chapter;
            }
            rows.push((y, Some(i), c.title.clone()));
            y += lh;
        }
        let total = y + 6.0;
        let view = list.h - 4.0;
        // Keep the selected entry (and its chapter heading) in view when browsing by keyboard.
        if moved_up || moved_down || self.follow {
            self.follow = false;
            if let Some(pos) = rows.iter().position(|r| r.1 == Some(self.selected)) {
                let top = if pos > 0 && rows[pos - 1].1.is_none() { rows[pos - 1].0 } else { rows[pos].0 } - 6.0;
                let bottom = rows[pos].0 + lh + 6.0;
                if top < self.list_scroll {
                    self.list_scroll = top;
                } else if bottom > self.list_scroll + view {
                    self.list_scroll = bottom - view;
                }
            }
        }
        if ui::mouse_in(list) {
            self.list_scroll -= ui::wheel_notches() * lh * 2.0;
        }
        self.list_scroll = self.list_scroll.clamp(0.0, (total - view).max(0.0));

        ui::set_clip_bound(Some(Rect::new(list.x + 2.0, list.y + 2.0, list.w - 4.0, view)));
        for (ry, idx, text) in &rows {
            let y = list.y + ry - self.list_scroll;
            if y + lh < list.y || y > list.y + list.h {
                continue;
            }
            match idx {
                None => ui::text_at(text, list.x + 12.0, y + 4.0, UI_FONT, pal::FAINT),
                Some(i) => {
                    let r = Rect::new(list.x + 6.0, y, list.w - 12.0, lh - 2.0);
                    let selected = *i == self.selected;
                    if selected {
                        draw_rectangle(r.x, r.y, r.w, r.h, pal::PANEL_LIGHT);
                        draw_rectangle(r.x, r.y, 3.0, r.h, pal::ACCENT);
                    }
                    if ui::mouse_in(r) && ui::mouse_in(list) && is_mouse_button_pressed(MouseButton::Left) && self.selected != *i {
                        crate::audio::play("ui_move");
                        self.selected = *i;
                        self.scroll = 0.0;
                    }
                    ui::text_at(text, r.x + 12.0, r.y + 4.0, UI_FONT, if selected { pal::TEXT } else { pal::DIM });
                }
            }
        }
        ui::set_clip_bound(None);
        ui::draw_scrollbar(Rect::new(list.x, list.y + 2.0, list.w - 4.0, view), self.list_scroll, total);

        let c = entries[self.selected];
        let inner = Rect::new(body.x + 18.0, body.y + 14.0, body.w - 36.0, body.h - 28.0);
        let cols = (inner.w / ui::char_w(UI_FONT)) as usize;
        let md = format!("# {}\n{}", c.title, c.lesson);
        let lines = ui::layout_rich(&md, cols, pal::TEXT);
        let h = lines.len() as f32 * ui::line_h(UI_FONT);
        if ui::mouse_in(body) {
            self.scroll -= ui::wheel_notches() * ui::line_h(UI_FONT) * 3.0;
        }
        // Keyboard reading: PgUp/PgDn a page, Home/End to the ends.
        let page = (inner.h - ui::line_h(UI_FONT) * 2.0).max(40.0);
        if is_key_pressed(KeyCode::PageDown) {
            self.scroll += page;
        }
        if is_key_pressed(KeyCode::PageUp) {
            self.scroll -= page;
        }
        if is_key_pressed(KeyCode::Home) {
            self.scroll = 0.0;
        }
        if is_key_pressed(KeyCode::End) {
            self.scroll = f32::MAX;
        }
        self.scroll = self.scroll.clamp(0.0, (h - inner.h + 10.0).max(0.0));
        ui::draw_rich(&lines, inner, self.scroll, UI_FONT);
        ui::draw_scrollbar(Rect::new(body.x, inner.y, body.w - 4.0, inner.h), self.scroll, h);
        false
    }
}
