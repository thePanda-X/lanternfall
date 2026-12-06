//! Vim emulation for the editor: normal / insert / visual / visual-line modes, operators
//! (`d c y > <`) with motions and text objects, counts, a yank register, `f/t` finds,
//! `/` search, `.` repeat, and a few `:` commands (`:w :q :wq :run :<line>`).

use crate::i18n::{tr, trf};
use super::{Batch, EditKind, Editor, Pos, Request, char_class, set_clipboard};
use crate::input::{Ev, is_ctrl};
use macroquad::prelude::KeyCode;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum VimMode {
    #[default]
    Normal,
    Insert,
    Visual,
    VisualLine,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Pending {
    G,
    Find(char),
    Replace,
    Object(char),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Exclusive,
    Inclusive,
    Linewise,
}

#[derive(Default)]
pub struct Vim {
    pub mode: VimMode,
    count: usize,
    op: Option<(char, usize)>,
    pending: Option<Pending>,
    pending_count: usize,
    pub cmdline: Option<String>,
    register: String,
    reg_linewise: bool,
    last_find: Option<(char, char)>,
    search: Option<String>,
    anchor: Pos,
    rec: Option<Vec<Ev>>,
    rec_seq: u64,
    dot: Vec<Ev>,
    replaying: bool,
}

impl Vim {
    fn idle(&self) -> bool {
        self.count == 0 && self.op.is_none() && self.pending.is_none() && self.cmdline.is_none()
    }

    pub fn is_visual(&self) -> bool {
        matches!(self.mode, VimMode::Visual | VimMode::VisualLine)
    }

    pub fn anchor(&self) -> Pos {
        self.anchor
    }

    /// Move the visual selection's anchor along with lines moved under it (Alt+Up/Down).
    pub(super) fn shift_anchor_rows(&mut self, rows: isize) {
        self.anchor.row = (self.anchor.row as isize + rows).max(0) as usize;
    }

    /// Typed-but-unfinished command for the status bar, e.g. "2d".
    pub fn pending_text(&self) -> String {
        let mut s = String::new();
        if let Some((op, n)) = self.op {
            if n > 1 {
                s.push_str(&n.to_string());
            }
            s.push(op);
        }
        if self.count > 0 {
            s.push_str(&self.count.to_string());
        }
        match self.pending {
            Some(Pending::G) => s.push('g'),
            Some(Pending::Find(c)) => s.push(c),
            Some(Pending::Replace) => s.push('r'),
            Some(Pending::Object(c)) => s.push(c),
            None => {}
        }
        s
    }

    fn reset_pending(&mut self) {
        self.count = 0;
        self.op = None;
        self.pending = None;
    }
}

fn is_escape(ev: Ev) -> bool {
    matches!(ev, Ev::Key(KeyCode::Escape, _)) || matches!(ev, Ev::Key(KeyCode::LeftBracket, m) if is_ctrl(m))
}

fn order(a: Pos, b: Pos) -> (Pos, Pos) {
    if a <= b { (a, b) } else { (b, a) }
}

/// `~` (toggle), `u` (lower) or `U` (upper) case, for any alphabet. A character whose other
/// case is several characters (`ß` -> `SS`) becomes all of them, as in vim.
fn change_case(chars: &[char], how: char) -> Vec<char> {
    let mut out = Vec::with_capacity(chars.len());
    for &ch in chars {
        let lower = how == 'u' || (how == '~' && ch.is_uppercase());
        if lower {
            out.extend(ch.to_lowercase());
        } else if how == 'U' || ch.is_lowercase() {
            out.extend(ch.to_uppercase());
        } else {
            out.push(ch);
        }
    }
    out
}

fn pair_for(c: char) -> Option<(char, char)> {
    match c {
        '(' | ')' | 'b' => Some(('(', ')')),
        '{' | '}' | 'B' => Some(('{', '}')),
        '[' | ']' => Some(('[', ']')),
        '<' | '>' => Some(('<', '>')),
        _ => None,
    }
}

impl Editor {
    /// Feed one event to vim. Returns true if vim consumed it; false means "insert mode,
    /// let the regular editor handle it".
    pub(super) fn vim_event(&mut self, ev: Ev) -> bool {
        if self.vim.mode == VimMode::Insert {
            if !self.vim.replaying {
                if let Some(r) = &mut self.vim.rec {
                    r.push(ev);
                }
            }
            if is_escape(ev) {
                self.vim_leave_insert();
                self.vim_finish_rec();
                return true;
            }
            return false;
        }

        let start = !self.vim.replaying && self.vim.mode == VimMode::Normal && self.vim.idle();
        if start {
            self.vim.rec = Some(Vec::new());
            self.vim.rec_seq = self.edit_seq;
        }
        if !self.vim.replaying {
            if let Some(r) = &mut self.vim.rec {
                r.push(ev);
            }
        }
        if self.vim.cmdline.is_some() {
            self.vim_cmdline_event(ev);
        } else {
            match ev {
                Ev::Char(c) => self.vim_char(c),
                Ev::Key(k, m) => self.vim_key(k, m),
            }
        }
        if self.vim.mode == VimMode::Normal && self.vim.idle() {
            self.vim_finish_rec();
        }
        self.blink_reset = super::now();
        true
    }

    fn vim_finish_rec(&mut self) {
        if let Some(r) = self.vim.rec.take() {
            if self.edit_seq != self.vim.rec_seq && !self.vim.replaying {
                self.vim.dot = r;
            }
        }
    }

    /// Called when vim gets switched on, or after the mouse moved the cursor.
    pub(super) fn vim_sync(&mut self) {
        if let Some(a) = self.anchor {
            if a != self.cur && self.vim.mode != VimMode::Insert {
                // A mouse selection becomes visual mode. The editor's selection ends before
                // the cursor; visual mode includes the character under it, so step back one
                // (a drag over "abc" selects "abc", not "abcd").
                let (s, e) = order(a, self.cur);
                let last = self.step_prev(e).filter(|p| *p >= s).unwrap_or(s);
                if self.click_count == 3 {
                    self.vim.mode = VimMode::VisualLine;
                    self.vim.anchor = s;
                    self.cur = Pos::new(s.row, self.cur.col.min(self.line_len(s.row)));
                } else {
                    self.vim.mode = VimMode::Visual;
                    if a < self.cur {
                        self.vim.anchor = s;
                        self.cur = last;
                    } else {
                        self.vim.anchor = last;
                        self.cur = s;
                    }
                }
                // While dragging, keep the drag's start: the next frame recomputes from it.
                if !self.dragging {
                    self.anchor = None;
                }
            } else if a == self.cur && !self.dragging {
                self.anchor = None;
            } else if a == self.cur && self.vim.is_visual() {
                // Dragged back to where it started: nothing selected.
                self.vim.mode = VimMode::Normal;
            }
        }
        match self.vim.mode {
            VimMode::Insert => {}
            // Visual mode may include the end of a line (its line break).
            VimMode::Visual | VimMode::VisualLine => self.cur = self.clamp(self.cur),
            VimMode::Normal => self.vim_clamp(),
        }
    }

    /// The visual selection as an editor range: (start, exclusive end).
    fn visual_range(&self) -> (Pos, Pos) {
        let (s, e) = order(self.vim.anchor, self.cur);
        if self.vim.mode == VimMode::VisualLine {
            return if e.row + 1 < self.lines.len() {
                (Pos::new(s.row, 0), Pos::new(e.row + 1, 0))
            } else {
                (Pos::new(s.row, 0), Pos::new(e.row, self.line_len(e.row)))
            };
        }
        let end = if e.col >= self.line_len(e.row) && e.row + 1 < self.lines.len() {
            Pos::new(e.row + 1, 0) // the line break is selected
        } else {
            Pos::new(e.row, (e.col + 1).min(self.line_len(e.row)))
        };
        (self.clamp(s), end)
    }

    /// Ctrl+C / Ctrl+X / Ctrl+V / Ctrl+/ in visual mode: the regular editor command on the
    /// visual selection, then back to normal mode.
    fn vim_visual_shortcut(&mut self, k: KeyCode, m: macroquad::miniquad::KeyMods) {
        let linewise = self.vim.mode == VimMode::VisualLine;
        let (s, e) = self.visual_range();
        let (r0, r1) = (self.vim.anchor.row.min(self.cur.row), self.vim.anchor.row.max(self.cur.row));
        self.vim.mode = VimMode::Normal;
        self.vim.reset_pending();
        let copy = matches!(k, KeyCode::C) || (k == KeyCode::Insert && !m.shift);
        if linewise && (copy || k == KeyCode::X) {
            // Whole lines, like Ctrl+C with nothing selected: pasting puts them above a line.
            let mut text = (r0..=r1).map(|r| self.lines[r].iter().collect::<String>()).collect::<Vec<_>>().join("\n");
            text.push('\n');
            set_clipboard(&text);
            self.line_copy = Some(text);
            if k == KeyCode::X {
                self.snapshot(EditKind::Other);
                self.lines.drain(r0..=r1);
                if self.lines.is_empty() {
                    self.lines.push(vec![]);
                }
                self.cur = self.first_nonblank(r0.min(self.lines.len() - 1));
                self.last_kind = EditKind::None;
            } else {
                self.cur = Pos::new(r0, self.cur.col);
            }
        } else {
            self.anchor = Some(s);
            self.cur = e;
            self.handle_key(k, m);
            if copy {
                self.cur = s;
            }
        }
        self.anchor = None;
        self.vim_clamp();
        self.want_col = self.cur.col;
    }

    pub(super) fn vim_mouse_pressed(&mut self) {
        if self.vim.is_visual() {
            self.vim.mode = VimMode::Normal;
        }
        self.vim.reset_pending();
    }

    fn vim_clamp(&mut self) {
        self.cur = self.clamp(self.cur);
        let len = self.lines[self.cur.row].len();
        if len > 0 && self.cur.col >= len {
            self.cur.col = len - 1;
        }
    }

    fn vim_enter_insert(&mut self) {
        self.vim.mode = VimMode::Insert;
        self.anchor = None;
        if self.batch == Batch::Off {
            self.batch = Batch::Pending;
        }
    }

    fn vim_leave_insert(&mut self) {
        self.vim.mode = VimMode::Normal;
        self.end_batch();
        self.completion = None;
        self.anchor = None;
        if self.cur.col > 0 {
            self.cur.col -= 1;
        }
        self.vim_clamp();
        self.want_col = self.cur.col;
    }

    /// Start a single undoable vim edit.
    fn vim_edit(&mut self) {
        if self.batch == Batch::Off {
            self.batch = Batch::Pending;
        }
        self.snapshot(EditKind::Other);
    }

    fn line_len(&self, row: usize) -> usize {
        self.lines[row].len()
    }

    fn first_nonblank(&self, row: usize) -> Pos {
        let ind = self.indent_of(row);
        Pos::new(row, ind.min(self.line_len(row)))
    }

    fn text_range(&self, a: Pos, b: Pos) -> String {
        let mut s = String::new();
        for row in a.row..=b.row {
            let line = &self.lines[row];
            let start = if row == a.row { a.col.min(line.len()) } else { 0 };
            let end = if row == b.row { b.col.min(line.len()) } else { line.len() };
            if start < end {
                s.extend(&line[start..end]);
            }
            if row != b.row {
                s.push('\n');
            }
        }
        s
    }

    fn yank(&mut self, text: String, linewise: bool) {
        set_clipboard(&if linewise { format!("{text}\n") } else { text.clone() });
        self.vim.register = text;
        self.vim.reg_linewise = linewise;
    }

    // ----- character-level stepping (EOL counts as a virtual whitespace char) ------

    fn step_next(&self, p: Pos) -> Option<Pos> {
        if p.col < self.line_len(p.row) {
            Some(Pos::new(p.row, p.col + 1))
        } else if p.row + 1 < self.lines.len() {
            Some(Pos::new(p.row + 1, 0))
        } else {
            None
        }
    }

    fn step_prev(&self, p: Pos) -> Option<Pos> {
        if p.col > 0 {
            Some(Pos::new(p.row, p.col - 1))
        } else if p.row > 0 {
            Some(Pos::new(p.row - 1, self.line_len(p.row - 1)))
        } else {
            None
        }
    }

    fn cls(&self, p: Pos, big: bool) -> u8 {
        match self.lines[p.row].get(p.col) {
            None => 0,
            Some(c) if big => {
                if c.is_whitespace() {
                    0
                } else {
                    2
                }
            }
            Some(c) => char_class(*c),
        }
    }

    fn word_forward(&self, from: Pos, big: bool) -> Pos {
        let mut p = from;
        let c0 = self.cls(p, big);
        if c0 != 0 {
            while self.cls(p, big) == c0 {
                match self.step_next(p) {
                    Some(q) => p = q,
                    None => return p,
                }
            }
        }
        loop {
            if self.cls(p, big) != 0 {
                break;
            }
            if p.row != from.row && self.lines[p.row].is_empty() {
                break;
            }
            match self.step_next(p) {
                Some(q) => p = q,
                None => break,
            }
        }
        p
    }

    fn word_end(&self, from: Pos, big: bool) -> Pos {
        let Some(mut p) = self.step_next(from) else { return from };
        while self.cls(p, big) == 0 {
            match self.step_next(p) {
                Some(q) => p = q,
                None => return p,
            }
        }
        let c = self.cls(p, big);
        while let Some(q) = self.step_next(p) {
            if self.cls(q, big) != c {
                break;
            }
            p = q;
        }
        p
    }

    fn word_back(&self, from: Pos, big: bool) -> Pos {
        let Some(mut p) = self.step_prev(from) else { return from };
        while self.cls(p, big) == 0 {
            if self.lines[p.row].is_empty() && p.row != from.row {
                return p;
            }
            match self.step_prev(p) {
                Some(q) => p = q,
                None => return p,
            }
        }
        let c = self.cls(p, big);
        while let Some(q) = self.step_prev(p) {
            if q.row != p.row || self.cls(q, big) != c {
                break;
            }
            p = q;
        }
        p
    }

    fn find_in_line(&self, kind: char, ch: char, n: usize) -> Option<Pos> {
        let line = &self.lines[self.cur.row];
        let mut col = self.cur.col;
        for _ in 0..n {
            match kind {
                'f' | 't' => {
                    let start = if kind == 't' { col + 2 } else { col + 1 };
                    let start = start.min(line.len());
                    let found = (start..line.len()).find(|&i| line[i] == ch)?;
                    col = if kind == 't' { found - 1 } else { found };
                }
                _ => {
                    let end = if kind == 'T' { col.saturating_sub(1) } else { col };
                    let found = (0..end).rev().find(|&i| line[i] == ch)?;
                    col = if kind == 'T' { found + 1 } else { found };
                }
            }
        }
        Some(Pos::new(self.cur.row, col))
    }

    fn search(&self, from: Pos, pat: &str, forward: bool) -> Option<Pos> {
        let pat: Vec<char> = pat.chars().collect();
        if pat.is_empty() {
            return None;
        }
        let n = self.lines.len();
        let matches_at = |row: usize, col: usize| self.lines[row].get(col..col + pat.len()) == Some(&pat[..]);
        if forward {
            for i in 0..=n {
                let row = (from.row + i) % n;
                let start = if i == 0 { from.col + 1 } else { 0 };
                let end = if i == n { from.col + 1 } else { self.line_len(row) + 1 };
                if let Some(col) = (start..end.min(self.line_len(row) + 1)).find(|&c| matches_at(row, c)) {
                    return Some(Pos::new(row, col));
                }
            }
        } else {
            for i in 0..=n {
                let row = (from.row + n * 2 - i) % n;
                let end = if i == 0 { from.col } else { self.line_len(row) + 1 };
                if let Some(col) = (0..end).rev().find(|&c| matches_at(row, c)) {
                    return Some(Pos::new(row, col));
                }
            }
        }
        None
    }

    fn word_at(&self, p: Pos) -> Option<(usize, usize)> {
        let line = &self.lines[p.row];
        let col = (p.col..line.len()).find(|&i| char_class(line[i]) == 2)?;
        let mut s = col;
        while s > 0 && char_class(line[s - 1]) == 2 {
            s -= 1;
        }
        let mut e = col;
        while e < line.len() && char_class(line[e]) == 2 {
            e += 1;
        }
        Some((s, e))
    }

    // ----- motions -------------------------------------------------------------------

    fn vim_motion(&self, c: char, n: usize, had_count: bool) -> Option<(Pos, Kind)> {
        let cur = self.cur;
        let last = self.lines.len() - 1;
        Some(match c {
            'h' => (Pos::new(cur.row, cur.col.saturating_sub(n)), Kind::Exclusive),
            'l' | ' ' => (Pos::new(cur.row, (cur.col + n).min(self.line_len(cur.row))), Kind::Exclusive),
            'j' => (Pos::new((cur.row + n).min(last), self.want_col), Kind::Linewise),
            'k' => (Pos::new(cur.row.saturating_sub(n), self.want_col), Kind::Linewise),
            '+' => (self.first_nonblank((cur.row + n).min(last)), Kind::Linewise),
            '-' => (self.first_nonblank(cur.row.saturating_sub(n)), Kind::Linewise),
            'w' | 'W' => {
                let big = c == 'W';
                let mut p = cur;
                for _ in 0..n {
                    p = self.word_forward(p, big);
                }
                (p, Kind::Exclusive)
            }
            'b' | 'B' => {
                let mut p = cur;
                for _ in 0..n {
                    p = self.word_back(p, c == 'B');
                }
                (p, Kind::Exclusive)
            }
            'e' | 'E' => {
                let mut p = cur;
                for _ in 0..n {
                    p = self.word_end(p, c == 'E');
                }
                (p, Kind::Inclusive)
            }
            '0' => (Pos::new(cur.row, 0), Kind::Exclusive),
            '^' => (self.first_nonblank(cur.row), Kind::Exclusive),
            '$' => {
                let row = (cur.row + n - 1).min(last);
                (Pos::new(row, self.line_len(row).saturating_sub(1)), Kind::Inclusive)
            }
            'G' => {
                let row = if had_count { (n - 1).min(last) } else { last };
                (self.first_nonblank(row), Kind::Linewise)
            }
            '}' | '{' => {
                let mut row = cur.row;
                for _ in 0..n {
                    if c == '}' {
                        row = (row + 1..=last).find(|&r| self.lines[r].iter().all(|c| c.is_whitespace())).unwrap_or(last);
                    } else {
                        row = (0..row).rev().find(|&r| self.lines[r].iter().all(|c| c.is_whitespace())).unwrap_or(0);
                    }
                }
                let col = if row == last && c == '}' { self.line_len(row) } else { 0 };
                (Pos::new(row, col), Kind::Exclusive)
            }
            '%' => {
                let line = &self.lines[cur.row];
                let col = (cur.col..line.len()).find(|&i| "()[]{}".contains(line[i]))?;
                let (_, other) = self.bracket_match_at(Pos::new(cur.row, col))?;
                (other, Kind::Inclusive)
            }
            ';' | ',' => {
                let (k, ch) = self.vim.last_find?;
                let k = if c == ',' {
                    match k {
                        'f' => 'F',
                        'F' => 'f',
                        't' => 'T',
                        _ => 't',
                    }
                } else {
                    k
                };
                let p = self.find_in_line(k, ch, n)?;
                (p, if k == 'f' || k == 't' { Kind::Inclusive } else { Kind::Exclusive })
            }
            'n' | 'N' => {
                let pat = self.vim.search.clone()?;
                let mut p = cur;
                for _ in 0..n {
                    p = self.search(p, &pat, c == 'n')?;
                }
                (p, Kind::Exclusive)
            }
            'H' => (self.first_nonblank(self.scroll_row.min(last)), Kind::Linewise),
            'L' => (self.first_nonblank((self.scroll_row + self.vis_rows.saturating_sub(1)).min(last)), Kind::Linewise),
            'M' => (self.first_nonblank((self.scroll_row + self.vis_rows / 2).min(last)), Kind::Linewise),
            _ => return None,
        })
    }

    fn vim_apply_motion(&mut self, (to, kind): (Pos, Kind), key: char) {
        if let Some((op, _)) = self.vim.op.take() {
            let mut to = to;
            let mut kind = kind;
            // `cw` on a word behaves like `ce` (vim quirk everyone relies on).
            if op == 'c' && (key == 'w' || key == 'W') && self.cls(self.cur, key == 'W') != 0 {
                to = self.word_end(self.cur, key == 'W');
                if self.cls(self.cur, key == 'W') != self.cls(Pos::new(self.cur.row, self.cur.col + 1), key == 'W') {
                    to = self.cur;
                }
                kind = Kind::Inclusive;
            }
            // A word motion never deletes past the end of the line.
            if matches!(key, 'w' | 'W') && to.row > self.cur.row {
                to = Pos::new(self.cur.row, self.line_len(self.cur.row));
            }
            let from = self.cur;
            self.vim_operate(op, from, to, kind);
            return;
        }
        let vertical = matches!(key, 'j' | 'k');
        self.cur = self.clamp(to);
        self.vim_clamp();
        if key == '$' {
            self.want_col = usize::MAX;
        } else if !vertical {
            self.want_col = self.cur.col;
        }
    }

    // ----- operators -----------------------------------------------------------------

    fn vim_operate(&mut self, op: char, a: Pos, b: Pos, kind: Kind) {
        let (s, e) = order(a, b);
        let last = self.lines.len() - 1;
        if kind == Kind::Linewise {
            let (r0, r1) = (s.row, e.row.min(last));
            let text: String = (r0..=r1).map(|r| self.lines[r].iter().collect::<String>()).collect::<Vec<_>>().join("\n");
            match op {
                'y' => {
                    self.yank(text, true);
                    self.cur = Pos::new(r0, if a.row == r0 { a.col } else { b.col });
                    self.vim_clamp();
                }
                'd' => {
                    self.yank(text, true);
                    self.vim_edit();
                    self.lines.drain(r0..=r1);
                    if self.lines.is_empty() {
                        self.lines.push(vec![]);
                    }
                    let row = r0.min(self.lines.len() - 1);
                    self.cur = self.first_nonblank(row);
                    self.end_batch();
                }
                'c' => {
                    self.yank(text, true);
                    self.vim_edit();
                    let ind = self.indent_of(r0);
                    self.lines.drain(r0..=r1);
                    self.lines.insert(r0, vec![' '; ind]);
                    self.cur = Pos::new(r0, ind);
                    self.vim_enter_insert();
                }
                '>' | '<' => {
                    self.vim_edit();
                    for row in r0..=r1 {
                        if op == '<' {
                            let n = self.indent_of(row).min(super::INDENT);
                            self.lines[row].drain(0..n);
                        } else if !self.lines[row].is_empty() {
                            for _ in 0..super::INDENT {
                                self.lines[row].insert(0, ' ');
                            }
                        }
                    }
                    self.cur = self.first_nonblank(r0);
                    self.end_batch();
                }
                _ => {}
            }
            self.want_col = self.cur.col;
            return;
        }
        if op == '>' || op == '<' {
            return self.vim_operate(op, s, e, Kind::Linewise);
        }
        let mut e = e;
        if kind == Kind::Inclusive {
            e = Pos::new(e.row, (e.col + 1).min(self.line_len(e.row)));
        }
        let s = self.clamp(s);
        let e = self.clamp(e);
        let text = self.text_range(s, e);
        match op {
            'y' => {
                self.yank(text, false);
                self.cur = s;
                self.vim_clamp();
            }
            'd' => {
                if s != e {
                    self.yank(text, false);
                    self.vim_edit();
                    self.delete_range(s, e);
                    self.end_batch();
                }
                self.cur = s;
                self.vim_clamp();
            }
            'c' => {
                self.vim_edit();
                if s != e {
                    self.yank(text, false);
                    self.delete_range(s, e);
                }
                self.cur = s;
                self.vim_enter_insert();
            }
            _ => {}
        }
        self.want_col = self.cur.col;
    }

    // ----- input dispatch --------------------------------------------------------------

    fn vim_key(&mut self, k: KeyCode, m: macroquad::miniquad::KeyMods) {
        let half = (self.vis_rows / 2).max(1);
        if is_ctrl(m) {
            let modifier = matches!(
                k,
                KeyCode::LeftControl | KeyCode::RightControl | KeyCode::LeftShift | KeyCode::RightShift | KeyCode::LeftSuper | KeyCode::RightSuper
            );
            match k {
                _ if modifier => {}
                KeyCode::R => {
                    // Read the count before clearing it: `3<C-r>` redoes three times.
                    let n = self.vim.count.max(1);
                    self.vim.reset_pending();
                    for _ in 0..n {
                        self.redo();
                    }
                    self.vim_clamp();
                }
                KeyCode::D | KeyCode::U | KeyCode::F | KeyCode::B => {
                    // Half a page (Ctrl+D/U) or a whole page (Ctrl+F/B), like vim.
                    let page = self.vis_rows.saturating_sub(2).max(1);
                    let n = if matches!(k, KeyCode::D | KeyCode::U) { half } else { page };
                    let down = matches!(k, KeyCode::D | KeyCode::F);
                    self.vim.reset_pending();
                    let last = self.lines.len() - 1;
                    let row = if down { (self.cur.row + n).min(last) } else { self.cur.row.saturating_sub(n) };
                    self.scroll_row = if down { (self.scroll_row + n).min(last) } else { self.scroll_row.saturating_sub(n) };
                    self.cur = self.first_nonblank(row);
                }
                KeyCode::LeftBracket => {
                    self.vim.reset_pending();
                    self.vim.mode = VimMode::Normal;
                }
                KeyCode::A if !self.vim.is_visual() => {
                    // Select all: the whole file in visual-line mode (then Ctrl+C, d, y, >...).
                    self.vim.reset_pending();
                    // (The empty line after the final line break isn't part of the code.)
                    let mut last = self.lines.len() - 1;
                    if last > 0 && self.lines[last].is_empty() {
                        last -= 1;
                    }
                    self.vim.mode = VimMode::VisualLine;
                    self.vim.anchor = Pos::new(0, 0);
                    self.cur = Pos::new(last, 0);
                }
                KeyCode::C | KeyCode::X | KeyCode::V | KeyCode::Insert | KeyCode::Slash | KeyCode::K if self.vim.is_visual() => {
                    self.vim_visual_shortcut(k, m);
                }
                // Ctrl+Shift+7 is Ctrl+/ on layouts where `/` is Shift+7.
                KeyCode::Key7 if m.shift && self.vim.is_visual() => self.vim_visual_shortcut(k, m),
                _ => {
                    // Regular editor shortcuts (Ctrl+V paste, Ctrl+/ comment, ...) still work.
                    self.handle_key(k, m);
                    self.anchor = None;
                    self.vim_clamp();
                }
            }
            return;
        }
        let special = matches!(
            k,
            KeyCode::Left
                | KeyCode::Right
                | KeyCode::Up
                | KeyCode::Down
                | KeyCode::Home
                | KeyCode::End
                | KeyCode::Backspace
                | KeyCode::Enter
                | KeyCode::KpEnter
                | KeyCode::Delete
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::Tab
        );
        if special && let Some(p) = self.vim.pending.take() {
            // r / f / t / g / a text object wait for a character: a special key isn't one.
            // `r<Enter>` splits the line, as in vim; anything else cancels.
            let n = self.vim.pending_count.max(1);
            self.vim.pending_count = 0;
            if p == Pending::Replace && matches!(k, KeyCode::Enter | KeyCode::KpEnter) && self.vim.op.is_none() {
                self.vim_replace_with_newline(n);
            }
            self.vim.reset_pending();
            return;
        }
        match k {
            KeyCode::Escape => {
                self.vim.reset_pending();
                if self.vim.is_visual() {
                    self.vim.mode = VimMode::Normal;
                }
                self.vim_clamp();
            }
            KeyCode::Left | KeyCode::Backspace => self.vim_char('h'),
            KeyCode::Right => self.vim_char('l'),
            KeyCode::Up => self.vim_char('k'),
            KeyCode::Down => self.vim_char('j'),
            KeyCode::Home => self.vim_char('0'),
            KeyCode::End => self.vim_char('$'),
            KeyCode::Enter | KeyCode::KpEnter => self.vim_char('+'),
            KeyCode::Delete => self.vim_char('x'),
            KeyCode::PageDown | KeyCode::PageUp => {
                let page = self.vis_rows.saturating_sub(2).max(1);
                let last = self.lines.len() - 1;
                let row = if k == KeyCode::PageDown { (self.cur.row + page).min(last) } else { self.cur.row.saturating_sub(page) };
                self.cur = self.first_nonblank(row);
            }
            _ => {}
        }
    }

    fn vim_char(&mut self, c: char) {
        if let Some(p) = self.vim.pending.take() {
            let n = self.vim.pending_count.max(1);
            let had = self.vim.pending_count > 0;
            self.vim.pending_count = 0;
            self.vim_pending(p, c, n, had);
            return;
        }
        let visual = self.vim.is_visual();
        if let Some(d) = c.to_digit(10) {
            if d != 0 || self.vim.count > 0 {
                self.vim.count = (self.vim.count * 10 + d as usize).min(9999);
                return;
            }
        }
        let n = self.vim.count.max(1);
        let had_count = self.vim.count > 0;
        if let Some(m) = self.vim_motion(c, n, had_count) {
            self.vim.count = 0;
            self.vim_apply_motion(m, c);
            return;
        }
        match c {
            'g' | 'f' | 'F' | 't' | 'T' | 'r' => {
                self.vim.pending = Some(match c {
                    'g' => Pending::G,
                    'r' => Pending::Replace,
                    _ => Pending::Find(c),
                });
                self.vim.pending_count = self.vim.count;
                self.vim.count = 0;
                return;
            }
            'i' | 'a' if self.vim.op.is_some() || visual => {
                self.vim.pending = Some(Pending::Object(c));
                self.vim.count = 0;
                return;
            }
            'd' | 'c' | 'y' | '>' | '<' => {
                self.vim.count = 0;
                if visual {
                    self.vim_visual_op(c);
                    return;
                }
                match self.vim.op.take() {
                    Some((op, n0)) if op == c => {
                        let r0 = self.cur.row;
                        let r1 = (r0 + n0 * n - 1).min(self.lines.len() - 1);
                        self.vim_operate(c, Pos::new(r0, self.cur.col), Pos::new(r1, 0), Kind::Linewise);
                    }
                    Some(_) => {}
                    None => self.vim.op = Some((c, n)),
                }
                return;
            }
            _ => {}
        }
        // Anything else cancels a half-typed operator.
        self.vim.count = 0;
        if self.vim.op.take().is_some() {
            return;
        }
        if visual {
            self.vim_visual_char(c);
        } else {
            self.vim_normal_char(c, n);
        }
    }

    fn vim_pending(&mut self, p: Pending, c: char, n: usize, had_count: bool) {
        match p {
            Pending::G => {
                if c == 'g' {
                    let row = if had_count { (n - 1).min(self.lines.len() - 1) } else { 0 };
                    let to = self.first_nonblank(row);
                    self.vim_apply_motion((to, Kind::Linewise), 'g');
                } else {
                    self.vim.op = None;
                }
            }
            Pending::Find(kind) => {
                self.vim.last_find = Some((kind, c));
                match self.find_in_line(kind, c, n) {
                    Some(to) => {
                        let k = if kind == 'f' || kind == 't' { Kind::Inclusive } else { Kind::Exclusive };
                        self.vim_apply_motion((to, k), kind);
                    }
                    None => self.vim.op = None,
                }
            }
            Pending::Replace => {
                let Pos { row, col } = self.cur;
                if col + n <= self.line_len(row) {
                    self.vim_edit();
                    for i in 0..n {
                        self.lines[row][col + i] = c;
                    }
                    self.cur.col = col + n - 1;
                    self.end_batch();
                }
            }
            Pending::Object(ia) => {
                let Some((s, e)) = self.text_object(ia, c) else {
                    self.vim.op = None;
                    return;
                };
                if self.vim.is_visual() {
                    self.vim.mode = VimMode::Visual;
                    self.vim.anchor = s;
                    self.cur = self.step_prev(e).filter(|p| *p >= s).unwrap_or(s);
                } else if let Some((op, _)) = self.vim.op.take() {
                    // `di{` over whole lines removes the lines, like vim.
                    let whole_lines = pair_for(c).is_some() && s.col == 0 && e.col == self.line_len(e.row) && e.row >= s.row;
                    if whole_lines {
                        self.vim_operate(op, s, Pos::new(e.row, 0), Kind::Linewise);
                    } else {
                        self.vim_operate(op, s, e, Kind::Exclusive);
                    }
                }
            }
        }
    }

    /// `r<Enter>` (`3r<Enter>`): the characters are replaced by one line break; the new line
    /// keeps the indentation.
    fn vim_replace_with_newline(&mut self, n: usize) {
        let Pos { row, col } = self.cur;
        if col + n > self.line_len(row) {
            return;
        }
        self.vim_edit();
        self.lines[row].drain(col..col + n);
        let mut rest = self.lines[row].split_off(col);
        while self.lines[row].last() == Some(&' ') {
            self.lines[row].pop();
        }
        let lead = rest.iter().take_while(|c| **c == ' ').count();
        rest.drain(..lead);
        let ind = self.indent_of(row);
        let mut line = vec![' '; ind];
        line.extend(rest);
        self.lines.insert(row + 1, line);
        self.cur = Pos::new(row + 1, ind);
        self.end_batch();
        self.vim_clamp();
        self.want_col = self.cur.col;
    }

    /// Range (start, exclusive end) of a text object like `iw`, `a(`, `i"`.
    fn text_object(&self, ia: char, c: char) -> Option<(Pos, Pos)> {
        let inner = ia == 'i';
        let row = self.cur.row;
        let line = &self.lines[row];
        match c {
            'w' | 'W' => {
                if line.is_empty() {
                    return None;
                }
                let col = self.cur.col.min(line.len() - 1);
                let big = c == 'W';
                let k = self.cls(Pos::new(row, col), big);
                let mut s = col;
                while s > 0 && self.cls(Pos::new(row, s - 1), big) == k {
                    s -= 1;
                }
                let mut e = col + 1;
                while e < line.len() && self.cls(Pos::new(row, e), big) == k {
                    e += 1;
                }
                if !inner {
                    let e2 = (e..line.len()).find(|&i| !line[i].is_whitespace()).unwrap_or(line.len());
                    if e2 > e {
                        e = e2;
                    } else {
                        while s > 0 && line[s - 1].is_whitespace() {
                            s -= 1;
                        }
                    }
                }
                Some((Pos::new(row, s), Pos::new(row, e)))
            }
            '"' | '\'' | '`' => {
                let quotes: Vec<usize> = (0..line.len()).filter(|&i| line[i] == c).collect();
                let col = self.cur.col;
                let pair = quotes.chunks(2).find(|q| q.len() == 2 && q[0] <= col && col <= q[1]).or_else(|| {
                    quotes.chunks(2).find(|q| q.len() == 2 && q[0] > col)
                })?;
                let (a, b) = (pair[0], pair[1]);
                Some(if inner { (Pos::new(row, a + 1), Pos::new(row, b)) } else { (Pos::new(row, a), Pos::new(row, b + 1)) })
            }
            _ => {
                let (open, close) = pair_for(c)?;
                let (o, cl) = self.enclosing(open, close)?;
                if inner {
                    let mut s = Pos::new(o.row, o.col + 1);
                    let mut e = cl;
                    // `i{` on a multi-line block: keep the brace lines intact.
                    if s.col >= self.line_len(s.row) && s.row < e.row {
                        s = Pos::new(s.row + 1, 0);
                    }
                    if e.row > s.row && self.lines[e.row][..e.col].iter().all(|c| c.is_whitespace()) {
                        e = Pos::new(e.row - 1, self.line_len(e.row - 1));
                    }
                    Some((s, e))
                } else {
                    Some((o, Pos::new(cl.row, cl.col + 1)))
                }
            }
        }
    }

    /// Positions of the brackets enclosing the cursor.
    fn enclosing(&self, open: char, close: char) -> Option<(Pos, Pos)> {
        let at = self.lines[self.cur.row].get(self.cur.col).copied();
        let mut p = self.cur;
        if at != Some(open) {
            let mut depth = 0;
            if at == Some(close) {
                depth = -1;
            }
            loop {
                let ch = self.lines[p.row].get(p.col).copied();
                if ch == Some(close) && p != self.cur {
                    depth += 1;
                } else if ch == Some(open) {
                    if depth == 0 {
                        break;
                    }
                    depth -= 1;
                }
                if at == Some(close) && p == self.cur {
                    depth = 0;
                }
                p = self.step_prev(p)?;
            }
        }
        let (_, close_pos) = self.bracket_match_at(p)?;
        Some((p, close_pos))
    }

    fn vim_visual_op(&mut self, op: char) {
        let (s, e) = order(self.vim.anchor, self.cur);
        let kind = if self.vim.mode == VimMode::VisualLine { Kind::Linewise } else { Kind::Inclusive };
        self.vim.mode = VimMode::Normal;
        self.vim_operate(op, s, e, kind);
    }

    fn vim_visual_char(&mut self, c: char) {
        match c {
            'v' | 'V' => {
                let target = if c == 'v' { VimMode::Visual } else { VimMode::VisualLine };
                self.vim.mode = if self.vim.mode == target { VimMode::Normal } else { target };
            }
            'o' => std::mem::swap(&mut self.vim.anchor, &mut self.cur),
            'x' => self.vim_visual_op('d'),
            's' => self.vim_visual_op('c'),
            'p' | 'P' => {
                let (reg, lw) = (self.vim.register.clone(), self.vim.reg_linewise);
                self.vim_visual_op('d');
                self.vim.register = reg;
                self.vim.reg_linewise = lw;
                self.vim_put(true, 1);
            }
            'J' => {
                let (s, e) = order(self.vim.anchor, self.cur);
                self.vim.mode = VimMode::Normal;
                self.cur = s;
                self.vim_join((e.row - s.row).max(1));
            }
            '~' | 'u' | 'U' => {
                let (s, e) = order(self.vim.anchor, self.cur);
                let (s, e) = if self.vim.mode == VimMode::VisualLine {
                    (Pos::new(s.row, 0), Pos::new(e.row, self.line_len(e.row)))
                } else {
                    (s, Pos::new(e.row, (e.col + 1).min(self.line_len(e.row))))
                };
                self.vim.mode = VimMode::Normal;
                self.vim_edit();
                for row in s.row..=e.row {
                    let a = if row == s.row { s.col } else { 0 };
                    let b = if row == e.row { e.col } else { self.line_len(row) };
                    let changed = change_case(&self.lines[row][a..b], c);
                    self.lines[row].splice(a..b, changed);
                }
                self.end_batch();
                self.cur = s;
                self.vim_clamp();
            }
            ':' => self.vim.cmdline = Some(":".into()),
            _ => {}
        }
    }

    fn vim_put(&mut self, before: bool, n: usize) {
        if self.vim.register.is_empty() && !self.vim.reg_linewise {
            return;
        }
        self.vim_edit();
        let text = self.vim.register.clone();
        if self.vim.reg_linewise {
            let block: Vec<Vec<char>> = text.split('\n').map(|l| l.chars().collect()).collect();
            let at = if before { self.cur.row } else { self.cur.row + 1 };
            for i in 0..n {
                for (j, l) in block.iter().enumerate() {
                    self.lines.insert(at + i * block.len() + j, l.clone());
                }
            }
            self.cur = self.first_nonblank(at);
        } else {
            let len = self.line_len(self.cur.row);
            if !before && len > 0 {
                self.cur.col = (self.cur.col + 1).min(len);
            }
            self.anchor = None;
            self.insert_str(&text.repeat(n));
            self.cur.col = self.cur.col.saturating_sub(1);
        }
        self.end_batch();
        self.vim_clamp();
        self.want_col = self.cur.col;
    }

    fn vim_join(&mut self, n: usize) {
        let row = self.cur.row;
        if row + 1 >= self.lines.len() {
            return;
        }
        self.vim_edit();
        for _ in 0..n {
            if row + 1 >= self.lines.len() {
                break;
            }
            let next = self.lines.remove(row + 1);
            let trimmed: Vec<char> = next.iter().copied().skip_while(|c| c.is_whitespace()).collect();
            while self.lines[row].last() == Some(&' ') {
                self.lines[row].pop();
            }
            let join_col = self.lines[row].len();
            let needs_space = !self.lines[row].is_empty() && !trimmed.is_empty() && trimmed[0] != ')';
            if needs_space {
                self.lines[row].push(' ');
            }
            self.lines[row].extend(trimmed);
            self.cur = Pos::new(row, join_col);
        }
        self.end_batch();
    }

    fn vim_normal_char(&mut self, c: char, n: usize) {
        let Pos { row, col } = self.cur;
        let len = self.line_len(row);
        match c {
            'i' => self.vim_enter_insert(),
            'a' => {
                self.cur.col = (col + 1).min(len);
                self.vim_enter_insert();
            }
            'I' => {
                self.cur = self.first_nonblank(row);
                self.vim_enter_insert();
            }
            'A' => {
                self.cur.col = len;
                self.vim_enter_insert();
            }
            'o' => {
                self.vim_enter_insert();
                self.cur.col = len;
                self.newline();
            }
            'O' => {
                self.vim_enter_insert();
                self.snapshot(EditKind::Other);
                let ind = self.indent_of(row);
                self.lines.insert(row, vec![' '; ind]);
                self.cur = Pos::new(row, ind);
            }
            'x' | 's' => {
                if len > 0 {
                    let e = (col + n).min(len);
                    self.vim_operate(if c == 'x' { 'd' } else { 'c' }, self.cur, Pos::new(row, e), Kind::Exclusive);
                } else if c == 's' {
                    self.vim_enter_insert();
                }
            }
            'X' => {
                if col > 0 {
                    self.vim_operate('d', Pos::new(row, col.saturating_sub(n)), self.cur, Kind::Exclusive);
                }
            }
            'D' | 'C' => {
                let op = if c == 'D' { 'd' } else { 'c' };
                if len == 0 {
                    if op == 'c' {
                        self.vim_enter_insert();
                    }
                } else {
                    let last = (row + n - 1).min(self.lines.len() - 1);
                    let end = Pos::new(last, self.line_len(last).saturating_sub(1));
                    self.vim_operate(op, self.cur, end, Kind::Inclusive);
                }
            }
            'S' => {
                let r1 = (row + n - 1).min(self.lines.len() - 1);
                self.vim_operate('c', Pos::new(row, 0), Pos::new(r1, 0), Kind::Linewise);
            }
            'Y' => {
                let r1 = (row + n - 1).min(self.lines.len() - 1);
                self.vim_operate('y', self.cur, Pos::new(r1, 0), Kind::Linewise);
            }
            'p' | 'P' => self.vim_put(c == 'P', n),
            'u' => {
                for _ in 0..n {
                    self.undo();
                }
                self.anchor = None;
                self.vim_clamp();
            }
            'J' => self.vim_join(n.max(1)),
            '~' => {
                if len > 0 {
                    self.vim_edit();
                    let e = (col + n).min(len);
                    let changed = change_case(&self.lines[row][col..e], '~');
                    let grown = changed.len() + col;
                    self.lines[row].splice(col..e, changed);
                    self.cur.col = grown.min(self.line_len(row) - 1);
                    self.end_batch();
                }
            }
            'v' | 'V' => {
                self.vim.mode = if c == 'v' { VimMode::Visual } else { VimMode::VisualLine };
                self.vim.anchor = self.cur;
            }
            '.' => {
                self.vim.rec = None;
                let dot = self.vim.dot.clone();
                self.vim.replaying = true;
                for ev in dot {
                    self.process_event(ev);
                }
                if self.vim.mode == VimMode::Insert {
                    self.vim_leave_insert();
                }
                self.vim.replaying = false;
            }
            ':' | '/' | '?' => self.vim.cmdline = Some(c.to_string()),
            '*' | '#' => {
                if let Some((s, e)) = self.word_at(self.cur) {
                    let word: String = self.lines[row][s..e].iter().collect();
                    let from = Pos::new(row, s);
                    if let Some(p) = self.search(from, &word, c == '*') {
                        self.cur = p;
                    }
                    self.vim.search = Some(word);
                }
            }
            _ => {}
        }
    }

    fn vim_cmdline_event(&mut self, ev: Ev) {
        let Some(line) = self.vim.cmdline.as_mut() else { return };
        match ev {
            Ev::Char(c) => line.push(c),
            Ev::Key(KeyCode::Backspace, _) => {
                if line.chars().count() <= 1 {
                    self.vim.cmdline = None;
                } else {
                    line.pop();
                }
            }
            Ev::Key(k, _) if is_escape(Ev::Key(k, Default::default())) => self.vim.cmdline = None,
            Ev::Key(KeyCode::Enter | KeyCode::KpEnter, _) => {
                let cmd = self.vim.cmdline.take().unwrap_or_default();
                self.vim_execute(&cmd);
            }
            _ => {}
        }
    }

    fn vim_execute(&mut self, cmd: &str) {
        let (kind, rest) = cmd.split_at(1);
        let rest = rest.trim();
        if kind == "/" || kind == "?" {
            if rest.is_empty() {
                return;
            }
            self.vim.search = Some(rest.to_string());
            match self.search(self.cur, rest, kind == "/") {
                Some(p) => self.cur = p,
                None => self.set_status(trf("Pattern not found: {pattern}", &[("pattern", &rest)])),
            }
            if self.vim.is_visual() {
                return;
            }
            self.vim.mode = VimMode::Normal;
            return;
        }
        if self.vim.is_visual() {
            self.vim.mode = VimMode::Normal;
        }
        match rest {
            "" => {}
            "w" => {
                self.requests.push(Request::Save);
                self.set_status(tr("written").into());
            }
            "q" | "q!" | "quit" => self.requests.push(Request::Close),
            "wq" | "x" | "wq!" => {
                self.requests.push(Request::Save);
                self.requests.push(Request::Close);
            }
            "run" | "make" | "r" | "w|run" => self.requests.push(Request::Run),
            "noh" | "nohl" | "nohlsearch" => self.vim.search = None,
            _ => {
                if let Ok(line) = rest.parse::<usize>() {
                    let row = line.saturating_sub(1).min(self.lines.len() - 1);
                    self.cur = self.first_nonblank(row);
                } else {
                    self.set_status(trf("Not an editor command: {cmd}  (try :w :q :run :<line>)", &[("cmd", &rest)]));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Editor, Features};
    use super::*;

    fn vim(text: &str) -> Editor {
        let mut e = Editor::blank_for_test();
        e.set_text(text);
        e.set_features(Features { vim: true, ..Default::default() });
        e
    }

    fn keys(e: &mut Editor, seq: &str) {
        e.feed_keys(seq);
    }

    #[test]
    fn delete_word_and_undo() {
        let mut e = vim("let mut x = 5;");
        keys(&mut e, "wdw");
        assert_eq!(e.text(), "let x = 5;\n");
        keys(&mut e, "u");
        assert_eq!(e.text(), "let mut x = 5;\n");
        keys(&mut e, "<C-r>");
        assert_eq!(e.text(), "let x = 5;\n");
    }

    #[test]
    fn change_word_is_like_ce() {
        let mut e = vim("let count = 5;");
        keys(&mut e, "wcwtotal<Esc>");
        assert_eq!(e.text(), "let total = 5;\n");
        assert_eq!(e.vim.mode, VimMode::Normal);
    }

    #[test]
    fn insert_is_one_undo_step() {
        let mut e = vim("a");
        keys(&mut e, "Abc\ndef<Esc>");
        assert_eq!(e.text(), "abc\ndef\n");
        keys(&mut e, "u");
        assert_eq!(e.text(), "a\n");
    }

    #[test]
    fn dd_p_and_counts() {
        let mut e = vim("one\ntwo\nthree");
        keys(&mut e, "ddp");
        assert_eq!(e.text(), "two\none\nthree\n");
        keys(&mut e, "gg2dd");
        assert_eq!(e.text(), "three\n");
        keys(&mut e, "P");
        assert_eq!(e.text(), "two\none\nthree\n");
    }

    #[test]
    fn yank_line_and_put() {
        let mut e = vim("fn main() {\n    go();\n}");
        keys(&mut e, "jyyp");
        assert_eq!(e.text(), "fn main() {\n    go();\n    go();\n}\n");
        assert_eq!(e.cur, Pos::new(2, 4));
    }

    #[test]
    fn dot_repeats_last_change() {
        let mut e = vim("a b c d");
        keys(&mut e, "dw..");
        assert_eq!(e.text(), "d\n");
        let mut e = vim("x\ny\nz");
        keys(&mut e, "A;<Esc>j.j.");
        assert_eq!(e.text(), "x;\ny;\nz;\n");
    }

    #[test]
    fn text_objects() {
        let mut e = vim("println!(\"{}\", value);");
        keys(&mut e, "f(ci(x<Esc>");
        assert_eq!(e.text(), "println!(x);\n");
        let mut e = vim("let s = \"hello world\";");
        keys(&mut e, "fwdi\"");
        assert_eq!(e.text(), "let s = \"\";\n");
        let mut e = vim("fn f() {\n    a();\n    b();\n}");
        keys(&mut e, "jdi{");
        assert_eq!(e.text(), "fn f() {\n}\n");
        let mut e = vim("fn f() {\n    a();\n}");
        keys(&mut e, "jci{b();<Esc>");
        assert_eq!(e.text(), "fn f() {\n    b();\n}\n");
    }

    #[test]
    fn find_and_till() {
        let mut e = vim("let x: i32 = 5;");
        keys(&mut e, "dt:");
        assert_eq!(e.text(), ": i32 = 5;\n");
        keys(&mut e, "f5x");
        assert_eq!(e.text(), ": i32 = ;\n");
    }

    #[test]
    fn visual_mode_delete_and_indent() {
        let mut e = vim("a\nb\nc");
        keys(&mut e, "Vj>");
        assert_eq!(e.text(), "    a\n    b\nc\n");
        keys(&mut e, "gg0vld");
        assert_eq!(e.text(), "  a\n    b\nc\n");
    }

    #[test]
    fn open_line_keeps_indent_and_join() {
        let mut e = vim("fn f() {\n    a();\n}");
        keys(&mut e, "job();<Esc>");
        assert_eq!(e.text(), "fn f() {\n    a();\n    b();\n}\n");
        keys(&mut e, "kJ");
        assert_eq!(e.text(), "fn f() {\n    a(); b();\n}\n");
    }

    #[test]
    fn search_and_commands() {
        let mut e = vim("alpha\nbeta\ngamma beta");
        keys(&mut e, "/beta<CR>");
        assert_eq!(e.cur, Pos::new(1, 0));
        keys(&mut e, "n");
        assert_eq!(e.cur, Pos::new(2, 6));
        keys(&mut e, ":1<CR>");
        assert_eq!(e.cur.row, 0);
        keys(&mut e, ":wq<CR>");
        assert_eq!(e.requests, vec![Request::Save, Request::Close]);
    }

    #[test]
    fn replace_and_toggle_case() {
        let mut e = vim("abc");
        keys(&mut e, "rxl~");
        assert_eq!(e.text(), "xBc\n");
    }

    fn clip() -> String {
        match super::super::get_clipboard() {
            crate::clipboard::Clip::Text(t) => t,
            _ => String::new(),
        }
    }

    #[test]
    fn ctrl_shortcuts_act_on_the_visual_selection() {
        let mut e = vim("abc def");
        keys(&mut e, "wvl<C-c>");
        assert_eq!(clip(), "de");
        assert_eq!(e.vim.mode, VimMode::Normal);
        assert_eq!(e.text(), "abc def\n");
        keys(&mut e, "vl<C-x>");
        assert_eq!(clip(), "de");
        assert_eq!(e.text(), "abc f\n");
        assert_eq!(e.vim.mode, VimMode::Normal);

        let mut e = vim("one\ntwo\nthree");
        keys(&mut e, "jV<C-x>");
        assert_eq!(e.text(), "one\nthree\n");
        assert_eq!(clip(), "two\n");
        keys(&mut e, "<C-v>");
        assert_eq!(e.text(), "one\ntwo\nthree\n", "a cut line pastes back as a line");

        let mut e = vim("a\nb\nc");
        keys(&mut e, "Vj<C-/>");
        assert_eq!(e.text(), "// a\n// b\nc\n");
        assert_eq!(e.vim.mode, VimMode::Normal);
    }

    #[test]
    fn ctrl_a_selects_everything() {
        let mut e = vim("x\ny");
        keys(&mut e, "j<C-a>");
        assert_eq!(e.vim.mode, VimMode::VisualLine);
        keys(&mut e, "<C-c>");
        assert_eq!(clip(), "x\ny\n");
        keys(&mut e, "<C-a>d");
        assert_eq!(e.text(), "\n");
    }

    #[test]
    fn mouse_drag_then_cut_takes_just_the_selection() {
        let mut e = vim("abcdef");
        // Press on `a`, drag to between `c` and `d` (two frames), release.
        e.mouse_press(Pos::new(0, 0), 1.0, false);
        e.vim_sync();
        for _ in 0..2 {
            e.cur = Pos::new(0, 3);
            e.vim_sync();
        }
        e.mouse_release();
        e.vim_sync();
        assert_eq!(e.vim.mode, VimMode::Visual);
        assert_eq!((e.vim.anchor, e.cur), (Pos::new(0, 0), Pos::new(0, 2)));
        keys(&mut e, "<C-x>");
        assert_eq!(e.text(), "def\n");
        assert_eq!(clip(), "abc");
        // Dragging backwards works the same.
        let mut e = vim("abcdef");
        e.mouse_press(Pos::new(0, 4), 1.0, false);
        e.cur = Pos::new(0, 1);
        e.vim_sync();
        e.mouse_release();
        e.vim_sync();
        keys(&mut e, "<C-x>");
        assert_eq!(e.text(), "aef\n");
    }

    #[test]
    fn special_keys_cancel_pending_find_and_replace() {
        let mut e = vim("hello");
        keys(&mut e, "r<BS>r<Down>r<Del>");
        assert_eq!(e.text(), "hello\n", "not replaced by h / j / x");
        keys(&mut e, "f<Right>");
        assert_eq!(e.cur.col, 0, "not a jump to `l`");
        keys(&mut e, "x");
        assert_eq!(e.text(), "ello\n", "and the next key is a fresh command");
        let mut e = vim("    ab cd");
        keys(&mut e, "fblr<CR>");
        assert_eq!(e.text(), "    ab\n    cd\n", "r<Enter> splits the line");
        assert_eq!(e.cur, Pos::new(1, 4));
        // With real key-downs before each character, r still takes the character.
        let mut e = vim("abc");
        e.feed("rxlrY", true);
        assert_eq!(e.text(), "xYc\n");
    }

    #[test]
    fn counted_redo_and_unicode_case() {
        let mut e = vim("abcd");
        keys(&mut e, "xxxuuu");
        assert_eq!(e.text(), "abcd\n");
        keys(&mut e, "3<C-r>");
        assert_eq!(e.text(), "d\n");
        let mut e = vim("éa ñu");
        keys(&mut e, "~~");
        assert_eq!(e.text(), "ÉA ñu\n");
        let mut e = vim("ñandú straße");
        keys(&mut e, "VU");
        assert_eq!(e.text(), "ÑANDÚ STRASSE\n");
        keys(&mut e, "Vu");
        assert_eq!(e.text(), "ñandú strasse\n");
    }
}
