//! Navigation and refactoring tools unlocked later in the story (all text-based, working on
//! the single file in the editor):
//!
//! - Go to Definition (F12 / Ctrl+click, Alt+Left to jump back)
//! - Symbol Outline (Ctrl+O: a filterable list of fns, structs, enums, traits, impls, mods)
//! - Rename Symbol (Ctrl+Shift+R: whole-word rename outside strings and comments)
//! - Signature hints (inside a call's parentheses, the function's signature with the current
//!   parameter highlighted)
//! - The Lighthouse theme (an alternate warm color scheme)

use crate::i18n::{tr, trf};
use super::{EditKind, Editor, FindBar, Pos, fold, is_ident};
use crate::input::{Ev, is_ctrl};
use crate::highlight::{Tok, highlight_line};
use crate::ui::{self, CODE_FONT, pal};
use macroquad::prelude::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Symbol {
    pub kind: &'static str,
    pub name: String,
    pub row: usize,
    pub col: usize,
    /// The declaration line without its `{` (shown in lists and signature hints).
    pub sig: String,
}

pub struct Picker {
    pub query: String,
    pub sel: usize,
}

/// Colors for the code area, so the editor can switch themes.
pub struct Theme {
    pub bg: Color,
    pub gutter: Color,
    pub line: Color,
    pub selection: Color,
    pub cursor: Color,
    /// Indent guides.
    pub guide: Color,
}

pub const DEFAULT_THEME: Theme =
    Theme { bg: pal::CODE_BG, gutter: pal::PANEL, line: pal::CODE_LINE, selection: pal::SELECTION, cursor: pal::ACCENT, guide: Color::new(1.0, 1.0, 1.0, 0.07) };

/// "Lighthouse" theme: warm night colors, lantern-gold highlights.
pub const LANTERN_THEME: Theme = Theme {
    bg: Color::from_hex(0x15110c),
    gutter: Color::from_hex(0x1f1912),
    line: Color::from_hex(0x221b12),
    selection: Color::from_hex(0x4a3a1c),
    cursor: Color::from_hex(0xffe28a),
    guide: Color::new(1.0, 0.85, 0.55, 0.08),
};

pub fn lantern_tok_color(t: Tok) -> Color {
    Color::from_hex(match t {
        Tok::Plain => 0xf3e6c8,
        Tok::Keyword => 0xffb454,
        Tok::Type => 0x8fd1c7,
        Tok::Str => 0xc3d88c,
        Tok::Num => 0xf08c6c,
        Tok::Comment => 0x8a7d66,
        Tok::Macro => 0xe39ac9,
        Tok::Func => 0xffe28a,
        Tok::Lifetime => 0xf5bde6,
        Tok::Attr => 0xa69b85,
    })
}

const ITEM_KEYWORDS: [(&str, &str); 9] = [
    ("fn ", "fn"),
    ("struct ", "struct"),
    ("enum ", "enum"),
    ("trait ", "trait"),
    ("type ", "type"),
    ("const ", "const"),
    ("static ", "static"),
    ("mod ", "mod"),
    ("impl", "impl"),
];

fn ident_at(s: &str) -> String {
    s.chars().take_while(|c| is_ident(*c)).collect()
}

/// Split a parameter list at top-level commas.
fn split_params(params: &str) -> Vec<String> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut cur = String::new();
    for c in params.chars() {
        match c {
            '(' | '<' | '[' | '{' => depth += 1,
            ')' | '>' | ']' | '}' => depth -= 1,
            ',' if depth == 0 => {
                out.push(cur.trim().to_string());
                cur.clear();
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

impl Editor {
    fn line_str(&self, row: usize) -> String {
        self.lines[row].iter().collect()
    }

    /// Items declared in the file (fns, types, traits, impls, modules, consts). Cached per
    /// text version: signature hints ask for them every frame.
    pub fn symbols(&self) -> Vec<Symbol> {
        if let Some((seq, syms)) = &*self.symbol_cache.borrow()
            && *seq == self.edit_seq
        {
            return syms.clone();
        }
        let syms = self.parse_symbols();
        *self.symbol_cache.borrow_mut() = Some((self.edit_seq, syms.clone()));
        syms
    }

    fn parse_symbols(&self) -> Vec<Symbol> {
        let mut out = vec![];
        let mut in_block = false;
        for row in 0..self.lines.len() {
            let spans = highlight_line(&self.lines[row], &mut in_block);
            let line = self.line_str(row);
            // In chars (span columns are char indices), not bytes.
            let indent = line.chars().take_while(|c| c.is_whitespace()).count();
            let mut rest = line.trim_start();
            if rest.starts_with("//") || spans.first().is_some_and(|s| s.2 == Tok::Comment && s.0 <= indent) {
                continue;
            }
            for prefix in ["pub(crate) ", "pub(super) ", "pub ", "async ", "unsafe ", "const fn "] {
                if let Some(r) = rest.strip_prefix(prefix) {
                    rest = if prefix == "const fn " { &rest[6..] } else { r };
                }
            }
            for (kw, kind) in ITEM_KEYWORDS {
                let Some(after) = rest.strip_prefix(kw) else { continue };
                if kind == "impl" && !(after.starts_with(' ') || after.starts_with('<')) {
                    continue;
                }
                let after = after.trim_start();
                let name = if kind == "impl" {
                    after.trim().trim_end_matches('{').trim().to_string()
                } else {
                    ident_at(after)
                };
                if name.is_empty() {
                    continue;
                }
                // The name starts where `after` (a suffix of `line`) starts; as a column in
                // chars. Searching the line for the name would hit `fn n` on the `n` of `fn`.
                let byte = line.len() - after.len();
                let col = line[..byte].chars().count();
                let sig = line.trim().trim_end_matches('{').trim().to_string();
                out.push(Symbol { kind, name, row, col, sig });
                break;
            }
        }
        out
    }

    /// Where `name` is defined, searching items first, then local bindings above `from_row`.
    pub fn find_definition(&self, name: &str, from_row: usize) -> Option<Pos> {
        if let Some(s) = self.symbols().into_iter().find(|s| s.kind != "impl" && s.name == name) {
            return Some(Pos::new(s.row, s.col));
        }
        let is_word_at = |line: &str, i: usize| {
            let before = line[..i].chars().last();
            let after = line[i + name.len()..].chars().next();
            !before.is_some_and(is_ident) && !after.is_some_and(is_ident)
        };
        for row in (0..=from_row.min(self.lines.len() - 1)).rev() {
            let line = self.line_str(row);
            let t = line.trim_start();
            // let / for / closure params / fn params
            for pat in [format!("let {name}"), format!("let mut {name}"), format!("for {name}"), format!("|{name}"), format!("{name}:")] {
                let mut start = 0;
                while let Some(i) = line[start..].find(&pat) {
                    let i = start + i;
                    let at = i + pat.len() - name.len() - usize::from(pat.ends_with(':'));
                    let ok = is_word_at(&line, at)
                        && (!pat.ends_with(':') || t.starts_with("fn ") || t.starts_with("pub fn ") || line.contains("|"))
                        && !line[at + name.len()..].starts_with("::");
                    if ok {
                        return Some(Pos::new(row, line[..at].chars().count()));
                    }
                    // Step over the matched character (whole, it may be multi-byte: `índice`).
                    start = i + line[i..].chars().next().map_or(1, char::len_utf8);
                }
            }
            // Stop at the start of the enclosing function.
            if row < from_row && (t.starts_with("fn ") || t.starts_with("pub fn ")) {
                break;
            }
        }
        None
    }

    fn word_at_pos(&self, p: Pos) -> Option<String> {
        let line = self.lines.get(p.row)?;
        let mut c = p.col.min(line.len());
        if c == line.len() || !is_ident(line[c]) {
            if c > 0 && is_ident(line[c - 1]) {
                c -= 1;
            } else {
                return None;
            }
        }
        let mut s = c;
        while s > 0 && is_ident(line[s - 1]) {
            s -= 1;
        }
        let mut e = c;
        while e < line.len() && is_ident(line[e]) {
            e += 1;
        }
        Some(line[s..e].iter().collect())
    }

    pub(super) fn goto_definition_at(&mut self, p: Pos) {
        let Some(word) = self.word_at_pos(p) else { return };
        match self.find_definition(&word, p.row) {
            Some(target) if target.row != p.row || p.col < target.col || p.col > target.col + word.chars().count() => {
                self.jump_stack.push(self.cur);
                self.cur = target;
                self.anchor = None;
                self.want_col = target.col;
                self.scroll_row = target.row.saturating_sub(self.vis_rows / 3);
                self.set_status(trf("Definition of `{word}` (Alt+Left to jump back)", &[("word", &word)]));
            }
            Some(_) => self.set_status(trf("You're on the definition of `{word}`.", &[("word", &word)])),
            None => {
                let msg = if self.docs.contains_key(&word) {
                    trf("`{word}` comes from the standard library -- hover it to read about it.", &[("word", &word)])
                } else {
                    trf("No definition of `{word}` in this file.", &[("word", &word)])
                };
                self.set_status(msg);
            }
        }
    }

    pub(super) fn jump_back(&mut self) {
        if let Some(p) = self.jump_stack.pop() {
            self.cur = self.clamp(p);
            self.anchor = None;
            self.ensure_visible();
        }
    }

    // ----- symbol outline (Ctrl+O) ---------------------------------------------

    fn picker_items(&self) -> Vec<Symbol> {
        let q = self.picker.as_ref().map(|p| p.query.to_lowercase()).unwrap_or_default();
        self.symbols().into_iter().filter(|s| q.is_empty() || s.name.to_lowercase().contains(&q)).collect()
    }

    /// Returns true if the picker consumed the event.
    pub(super) fn picker_event(&mut self, ev: Ev) -> bool {
        let Some(p) = self.picker.as_mut() else { return false };
        match ev {
            Ev::Char(c) => {
                p.query.push(c);
                p.sel = 0;
            }
            Ev::Key(KeyCode::Backspace, _) => {
                p.query.pop();
                p.sel = 0;
            }
            Ev::Key(KeyCode::Down, _) => p.sel += 1,
            Ev::Key(KeyCode::Up, _) => p.sel = p.sel.saturating_sub(1),
            Ev::Key(KeyCode::Escape, _) => self.picker = None,
            Ev::Key(KeyCode::Enter | KeyCode::KpEnter, _) => {
                let items = self.picker_items();
                let sel = self.picker.as_ref().map(|p| p.sel).unwrap_or(0);
                if let Some(s) = items.get(sel.min(items.len().saturating_sub(1))) {
                    self.jump_stack.push(self.cur);
                    self.cur = Pos::new(s.row, s.col);
                    self.want_col = s.col;
                    self.scroll_row = s.row.saturating_sub(self.vis_rows / 3);
                }
                self.picker = None;
            }
            _ => {}
        }
        let n = self.picker_items().len();
        if let Some(p) = self.picker.as_mut() {
            p.sel = p.sel.min(n.saturating_sub(1));
        }
        true
    }

    pub(super) fn draw_picker(&self, area: Rect) {
        let Some(p) = &self.picker else { return };
        let items = self.picker_items();
        let lh = ui::line_h(CODE_FONT);
        let w = (area.w - 40.0).min(560.0);
        let shown = items.len().clamp(1, 12);
        let h = lh * (shown as f32 + 2.0) + 16.0;
        let r = Rect::new(area.x + (area.w - w) / 2.0, area.y + 12.0, w, h);
        ui::panel(r, pal::PANEL_LIGHT, pal::ACCENT);
        ui::text_at(&trf("Go to symbol: {query}_", &[("query", &p.query)]), r.x + 10.0, r.y + 8.0, CODE_FONT, pal::TEXT);
        if items.is_empty() {
            ui::text_at(tr("no matching symbols"), r.x + 10.0, r.y + 8.0 + lh * 1.3, CODE_FONT, pal::FAINT);
            return;
        }
        let sel = p.sel.min(items.len() - 1);
        let first = sel.saturating_sub(shown - 1);
        for (i, s) in items.iter().enumerate().skip(first).take(shown) {
            let y = r.y + 8.0 + lh * (1.3 + (i - first) as f32);
            if i == sel {
                draw_rectangle(r.x + 4.0, y - 1.0, r.w - 8.0, lh, pal::SELECTION);
            }
            ui::text_at(&format!("{:<7}", s.kind), r.x + 10.0, y, CODE_FONT, pal::SYN_KEYWORD);
            let cw = ui::char_w(CODE_FONT);
            let max = ((r.w - 120.0) / cw) as usize;
            let label: String = if s.kind == "fn" { s.sig.clone() } else { s.name.clone() };
            let label: String = label.chars().take(max).collect();
            ui::text_at(&label, r.x + 10.0 + cw * 8.0, y, CODE_FONT, pal::TEXT);
            let ln = format!("{}", s.row + 1);
            ui::text_at(&ln, r.x + r.w - 12.0 - cw * ln.len() as f32, y, CODE_FONT, pal::FAINT);
        }
    }

    // ----- find (Ctrl+F) and go to line (Ctrl+G) --------------------------------

    pub(super) fn open_find(&mut self, goto_line: bool) {
        self.completion = None;
        let origin = self.selection().map_or(self.cur, |(a, _)| a);
        let query = match (goto_line, self.selected_text()) {
            (true, _) => String::new(),
            (false, Some(sel)) if !sel.contains('\n') => sel,
            (false, _) => self.last_find.clone(),
        };
        let has_query = !query.is_empty();
        self.find = Some(FindBar { goto_line, query, origin, matches: vec![] });
        if !goto_line && has_query {
            self.find_incremental();
        }
    }

    /// Case-insensitive, non-overlapping matches of `q` in the whole text.
    pub(super) fn find_all(&self, q: &str) -> Vec<Pos> {
        let q: Vec<char> = q.chars().map(fold).collect();
        let mut out = vec![];
        if q.is_empty() {
            return out;
        }
        for (r, line) in self.lines.iter().enumerate() {
            let mut c = 0;
            while c + q.len() <= line.len() {
                if line[c..c + q.len()].iter().zip(&q).all(|(a, b)| fold(*a) == *b) {
                    out.push(Pos::new(r, c));
                    c += q.len();
                } else {
                    c += 1;
                }
            }
        }
        out
    }

    fn select_match(&mut self, m: Pos, len: usize) {
        self.anchor = Some(m);
        self.cur = Pos::new(m.row, m.col + len);
        self.want_col = self.cur.col;
        self.blink_reset = super::now();
    }

    /// The query changed: select the first match at or after where the search started.
    fn find_incremental(&mut self) {
        let Some(fb) = self.find.as_ref() else { return };
        let (query, origin) = (fb.query.clone(), fb.origin);
        let matches = self.find_all(&query);
        self.last_find = query.clone();
        let len = query.chars().count();
        match matches.iter().find(|m| **m >= origin).or(matches.first()) {
            Some(&m) => self.select_match(m, len),
            None => {
                self.anchor = None;
                self.cur = self.clamp(origin);
            }
        }
        if let Some(fb) = self.find.as_mut() {
            fb.matches = matches;
        }
    }

    /// Enter / F3: the next match (wrapping around); Shift: the previous one.
    pub(super) fn find_next(&mut self, forward: bool) {
        let query = self.find.as_ref().map_or(self.last_find.clone(), |f| f.query.clone());
        let matches = self.find_all(&query);
        let len = query.chars().count();
        let here = self.selection().map_or(self.cur, |(a, _)| a);
        let on_match = self.selection().is_some();
        let next = if forward {
            matches.iter().find(|m| if on_match { **m > here } else { **m >= here }).or(matches.first())
        } else {
            matches.iter().rev().find(|m| **m < here).or(matches.last())
        };
        match next {
            Some(&m) => self.select_match(m, len),
            None if !query.is_empty() => self.set_status(trf("Pattern not found: {pattern}", &[("pattern", &query)])),
            None => {}
        }
        if let Some(fb) = self.find.as_mut() {
            fb.matches = matches;
        }
    }

    /// Returns true if the Find / Go to line bar consumed the event (it takes every key
    /// while open). F3 also works with the bar closed.
    pub(super) fn find_event(&mut self, ev: Ev) -> bool {
        let Some(fb) = self.find.as_mut() else {
            if let Ev::Key(KeyCode::F3, m) = ev
                && !self.features.vim
                && !self.last_find.is_empty()
            {
                self.find_next(!m.shift);
                return true;
            }
            return false;
        };
        let goto = fb.goto_line;
        match ev {
            Ev::Char(c) => {
                if !goto {
                    fb.query.push(c);
                    self.find_incremental();
                } else if c.is_ascii_digit() && fb.query.len() < 7 {
                    fb.query.push(c);
                }
            }
            Ev::Key(KeyCode::Backspace, _) => {
                fb.query.pop();
                if !goto {
                    self.find_incremental();
                }
            }
            Ev::Key(KeyCode::Escape, _) => self.find = None,
            Ev::Key(KeyCode::Enter | KeyCode::KpEnter, m) => {
                if goto {
                    if let Ok(n) = fb.query.parse::<usize>() {
                        let row = n.saturating_sub(1).min(self.lines.len() - 1);
                        self.jump_stack.push(self.cur);
                        self.anchor = None;
                        self.cur = Pos::new(row, self.indent_of(row));
                        self.want_col = self.cur.col;
                        self.scroll_row = row.saturating_sub(self.vis_rows / 3);
                    }
                    self.find = None;
                } else {
                    self.find_next(!m.shift);
                }
            }
            Ev::Key(KeyCode::F3, m) if !goto => self.find_next(!m.shift),
            Ev::Key(KeyCode::F, m) if is_ctrl(m) => {
                if goto {
                    fb.goto_line = false;
                    fb.query = self.last_find.clone();
                    self.find_incremental();
                }
            }
            Ev::Key(KeyCode::G, m) if is_ctrl(m) => {
                fb.goto_line = true;
                fb.query.clear();
                fb.matches.clear();
            }
            Ev::Key(KeyCode::V, m) if is_ctrl(m) => {
                if let crate::clipboard::Clip::Text(t) = super::get_clipboard() {
                    let line = t.lines().next().unwrap_or("").to_string();
                    if goto {
                        fb.query.extend(line.chars().filter(char::is_ascii_digit).take(7));
                    } else {
                        fb.query.push_str(&line);
                        self.find_incremental();
                    }
                }
            }
            _ => {}
        }
        true
    }

    /// The bar's text for the status line.
    pub(super) fn find_bar_text(&self) -> Option<String> {
        let fb = self.find.as_ref()?;
        if fb.goto_line {
            let n = self.lines.len();
            return Some(trf("Go to line: {line}_   (1 to {n}, Enter to go, Esc to cancel)", &[("line", &fb.query), ("n", &n)]));
        }
        let count = if fb.query.is_empty() {
            String::new()
        } else if fb.matches.is_empty() {
            tr("no matches").to_string()
        } else {
            let here = self.selection().map_or(self.cur, |(a, _)| a);
            let i = fb.matches.iter().position(|m| *m == here).map_or(0, |i| i + 1);
            trf("{i} of {n}", &[("i", &i), ("n", &fb.matches.len())])
        };
        Some(trf("Find: {query}_  {count}   (Enter: next, Shift+Enter: previous, Esc: close)", &[("query", &fb.query), ("count", &count)]))
    }

    // ----- rename (Ctrl+Shift+R) ------------------------------------------------

    pub(super) fn start_rename(&mut self) {
        match self.word_at_pos(self.cur) {
            Some(w) if !w.chars().next().is_some_and(|c| c.is_ascii_digit()) => {
                self.rename = Some((w.clone(), w));
            }
            _ => self.set_status(tr("Put the cursor on a name to rename it.").into()),
        }
    }

    /// Returns true if the rename prompt consumed the event.
    pub(super) fn rename_event(&mut self, ev: Ev) -> bool {
        let Some((_, new)) = self.rename.as_mut() else { return false };
        match ev {
            Ev::Char(c) if is_ident(c) => new.push(c),
            Ev::Char(_) => {}
            Ev::Key(KeyCode::Backspace, _) => {
                new.pop();
            }
            Ev::Key(KeyCode::Escape, _) => self.rename = None,
            Ev::Key(KeyCode::Enter | KeyCode::KpEnter, _) => {
                let (old, new) = self.rename.take().unwrap();
                let n = self.rename_symbol(&old, &new);
                self.set_status(if n == 1 { trf("Renamed 1 occurrence of `{old}` to `{new}`.", &[("old", &old), ("new", &new)]) } else { trf("Renamed {n} occurrences of `{old}` to `{new}`.", &[("n", &n), ("old", &old), ("new", &new)]) });
            }
            _ => {}
        }
        true
    }

    /// Whole-word rename outside strings and comments. Returns the number of replacements.
    pub fn rename_symbol(&mut self, old: &str, new: &str) -> usize {
        if old == new || new.is_empty() || !new.chars().all(is_ident) {
            return 0;
        }
        let old_c: Vec<char> = old.chars().collect();
        let mut hits: Vec<(usize, usize)> = vec![];
        let mut in_block = false;
        for row in 0..self.lines.len() {
            let spans = highlight_line(&self.lines[row], &mut in_block);
            let line = &self.lines[row];
            let code_at = |i: usize| !spans.iter().any(|(s, e, t)| i >= *s && i < *e && matches!(t, Tok::Str | Tok::Comment));
            let mut i = 0;
            while i + old_c.len() <= line.len() {
                let whole = line[i..i + old_c.len()] == old_c[..]
                    && (i == 0 || !is_ident(line[i - 1]))
                    && line.get(i + old_c.len()).is_none_or(|c| !is_ident(*c));
                if whole && code_at(i) {
                    hits.push((row, i));
                    i += old_c.len();
                } else {
                    i += 1;
                }
            }
        }
        if hits.is_empty() {
            return 0;
        }
        self.snapshot(EditKind::Other);
        let new_c: Vec<char> = new.chars().collect();
        for &(row, col) in hits.iter().rev() {
            self.lines[row].splice(col..col + old_c.len(), new_c.iter().copied());
            if self.cur.row == row && self.cur.col > col {
                let delta = new_c.len() as isize - old_c.len() as isize;
                self.cur.col = (self.cur.col as isize + delta).max(col as isize) as usize;
            }
        }
        self.cur = self.clamp(self.cur);
        self.last_kind = EditKind::None;
        hits.len()
    }

    // ----- signature hints ------------------------------------------------------

    /// If the cursor is inside a call's parentheses: (signature, params, current param index).
    pub fn signature_at_cursor(&self) -> Option<(String, Vec<String>, usize)> {
        let line = &self.lines[self.cur.row];
        let col = self.cur.col.min(line.len());
        let mut depth = 0i32;
        let mut arg = 0;
        let mut open = None;
        for i in (0..col).rev() {
            match line[i] {
                ')' | ']' | '}' => depth += 1,
                '(' | '[' | '{' if depth > 0 => depth -= 1,
                '(' => {
                    open = Some(i);
                    break;
                }
                '[' | '{' => return None,
                ',' if depth == 0 => arg += 1,
                _ => {}
            }
        }
        let open = open?;
        let mut s = open;
        while s > 0 && is_ident(line[s - 1]) {
            s -= 1;
        }
        let name: String = line[s..open].iter().collect();
        if name.is_empty() {
            return None;
        }
        let method = s > 0 && line[s - 1] == '.';
        let sym = self.symbols().into_iter().find(|x| x.kind == "fn" && x.name == name)?;
        if sym.row == self.cur.row {
            return None; // that's the definition itself
        }
        let a = sym.sig.find('(')?;
        let b = sym.sig.rfind(')')?;
        let mut params = split_params(&sym.sig[a + 1..b]);
        if method || params.first().is_some_and(|p| p.ends_with("self")) {
            params.retain(|p| !p.ends_with("self"));
        }
        Some((sym.sig.clone(), params, arg))
    }

    pub(super) fn draw_signature(&self, area: Rect) {
        let Some((sig, params, arg)) = self.signature_at_cursor() else { return };
        if self.cur.row < self.scroll_row || self.cur.row >= self.scroll_row + self.vis_rows {
            return;
        }
        let lh = ui::line_h(CODE_FONT);
        let cw = ui::char_w(CODE_FONT);
        // Rebuild the signature with the current parameter emphasized.
        let head = sig.split('(').next().unwrap_or("").to_string();
        let tail = sig.rsplit_once(')').map(|(_, t)| t.to_string()).unwrap_or_default();
        let mut segs: Vec<(String, Color)> = vec![(format!("{head}("), pal::DIM)];
        for (i, p) in params.iter().enumerate() {
            if i > 0 {
                segs.push((", ".into(), pal::DIM));
            }
            segs.push((p.clone(), if i == arg { pal::STRONG } else { pal::DIM }));
        }
        segs.push((format!("){tail}"), pal::DIM));
        let len: usize = segs.iter().map(|(s, _)| s.chars().count()).sum();
        let w = len as f32 * cw + 16.0;
        let row_y = area.y + super::PAD + (self.cur.row - self.scroll_row) as f32 * lh;
        let y = if row_y - lh - 10.0 > area.y { row_y - lh - 8.0 } else { row_y + lh + 4.0 };
        let x = (area.x + self.gutter_w() + 4.0).min(area.x + area.w - w - 4.0).max(area.x);
        ui::panel(Rect::new(x, y, w, lh + 6.0), pal::PANEL_LIGHT, pal::BORDER);
        let mut tx = x + 8.0;
        for (s, c) in segs {
            ui::text_at(&s, tx, y + 3.0, CODE_FONT, c);
            tx += s.chars().count() as f32 * cw;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Editor, Features};
    use super::*;

    fn ed(text: &str) -> Editor {
        let mut e = Editor::blank_for_test();
        e.set_text(text);
        e.set_features(Features { goto_def: true, outline: true, rename: true, inlay_hints: true, ..Default::default() });
        e
    }

    const SRC: &str = "struct Tide { level: u32 }\n\nfn rise(tide: &mut Tide, by: u32) -> u32 {\n    let total = tide.level + by;\n    total\n}\n\nfn main() {\n    let mut t = Tide { level: 1 };\n    let x = rise(&mut t, 2);\n    println!(\"rise {x}\");\n}\n";

    #[test]
    fn finds_symbols_and_definitions() {
        let e = ed(SRC);
        let names: Vec<String> = e.symbols().iter().map(|s| format!("{} {}", s.kind, s.name)).collect();
        assert_eq!(names, ["struct Tide", "fn rise", "fn main"]);
        assert_eq!(e.find_definition("rise", 9), Some(Pos::new(2, 3)));
        assert_eq!(e.find_definition("x", 10), Some(Pos::new(9, 8)));
        assert_eq!(e.find_definition("by", 3), Some(Pos::new(2, 25)));
        assert_eq!(e.find_definition("nothing", 10), None);
    }

    #[test]
    fn definitions_with_non_ascii_names_dont_crash() {
        let e = ed("fn main() {\n    let índice = 1;\n    let x = índice + 1;\n    for ñ in 0..3 {}\n}\n");
        assert_eq!(e.find_definition("índice", 2), Some(Pos::new(1, 8)));
        // `índice:` would also be scanned for (fn params); a miss must step over `í` whole.
        // (`índice::X` matches the `índice:` pattern but is rejected).
        let e = ed("fn f(índice: u32, b: u32) {\n    let a = índice::X;\n}\n");
        assert_eq!(e.find_definition("índice", 1), Some(Pos::new(0, 5)));
        assert_eq!(e.find_definition("b", 1), Some(Pos::new(0, 18)));
    }

    #[test]
    fn symbol_columns_point_at_the_name() {
        let e = ed("fn n() {}\nmod m {}\npub struct Café;\n  fn ñu() {}\nimpl Café {\n}\n");
        let cols: Vec<(String, usize)> = e.symbols().into_iter().map(|s| (s.name, s.col)).collect();
        assert_eq!(cols, [("n".into(), 3), ("m".into(), 4), ("Café".into(), 11), ("ñu".into(), 5), ("Café".into(), 5)]);
        let mut e = ed("/// é\nfn n() {}\nfn main() { n(); }\n");
        e.cur = Pos::new(2, 12);
        e.goto_definition_at(e.cur);
        assert_eq!(e.cur, Pos::new(1, 3));
    }

    #[test]
    fn symbols_are_cached_per_edit() {
        let mut e = ed("fn a() {}\n");
        assert_eq!(e.symbols().len(), 1);
        e.cur = Pos::new(1, 0);
        e.insert_str("fn b() {}");
        e.edit_seq += 1;
        assert_eq!(e.symbols().len(), 2, "a new edit_seq re-parses");
    }

    #[test]
    fn rename_skips_strings() {
        let mut e = ed(SRC);
        let n = e.rename_symbol("rise", "lift");
        assert_eq!(n, 2);
        assert!(e.text().contains("fn lift(") && e.text().contains("let x = lift(") && e.text().contains("\"rise {x}\""));
    }

    #[test]
    fn signature_hint_tracks_argument() {
        let mut e = ed(SRC);
        e.cur = Pos::new(9, 24); // after the comma in rise(&mut t, 2)
        let (_, params, arg) = e.signature_at_cursor().expect("inside a call");
        assert_eq!(params, ["tide: &mut Tide", "by: u32"]);
        assert_eq!(arg, 1);
    }
}
