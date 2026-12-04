//! The in-game code editor.
//!
//! Monospace, line-based buffer with selection, clipboard, undo/redo, smart indent,
//! syntax highlighting and compiler-error squiggles. Optional features (vim mode and the
//! story-unlocked upgrades: bracket pairs, error lens, completion, hover docs, quick fixes)
//! are switched with `Features`.

mod keymap;
mod tools;
mod vim;

use crate::i18n::{tr, trf};
use crate::highlight::highlight_line;
use crate::input::{Ev, FrameInput, is_ctrl};
use crate::runner::Fix;
use crate::ui::{self, CODE_FONT, UI_FONT, pal};
use macroquad::miniquad::KeyMods;
use macroquad::prelude::*;
use std::collections::HashMap;
use std::rc::Rc;
pub use keymap::{Keymap, VIM_ACTIONS, token_of as key_token, tokens as key_tokens};
pub use vim::VimMode;

/// Editor upgrades the story can unlock (ids used in content/upgrades.toml).
pub const FEATURES: &[&str] = &[
    "auto_pairs",
    "error_lens",
    "completion",
    "live_check",
    "hover_docs",
    "quick_fix",
    "goto_def",
    "format_on_save",
    "outline",
    "rename",
    "test_runner",
    "inlay_hints",
    "lantern_theme",
];

#[derive(Clone, Default, Debug, PartialEq)]
pub struct Features {
    pub vim: bool,
    pub auto_pairs: bool,
    pub error_lens: bool,
    pub completion: bool,
    pub live_check: bool,
    pub hover_docs: bool,
    pub quick_fix: bool,
    pub goto_def: bool,
    /// Handled by the coding screen (runs rustfmt).
    pub format_on_save: bool,
    pub outline: bool,
    pub rename: bool,
    /// Handled by the coding screen (runs the player's own tests).
    pub test_runner: bool,
    /// Signature hints inside call parentheses.
    pub inlay_hints: bool,
    pub lantern_theme: bool,
}

impl Features {
    pub fn get(&self, id: &str) -> bool {
        match id {
            "vim" => self.vim,
            "auto_pairs" => self.auto_pairs,
            "error_lens" => self.error_lens,
            "completion" => self.completion,
            "live_check" => self.live_check,
            "hover_docs" => self.hover_docs,
            "quick_fix" => self.quick_fix,
            "goto_def" => self.goto_def,
            "format_on_save" => self.format_on_save,
            "outline" => self.outline,
            "rename" => self.rename,
            "test_runner" => self.test_runner,
            "inlay_hints" => self.inlay_hints,
            "lantern_theme" => self.lantern_theme,
            _ => false,
        }
    }

    pub fn set(&mut self, id: &str, on: bool) {
        match id {
            "vim" => self.vim = on,
            "auto_pairs" => self.auto_pairs = on,
            "error_lens" => self.error_lens = on,
            "completion" => self.completion = on,
            "live_check" => self.live_check = on,
            "hover_docs" => self.hover_docs = on,
            "quick_fix" => self.quick_fix = on,
            "goto_def" => self.goto_def = on,
            "format_on_save" => self.format_on_save = on,
            "outline" => self.outline = on,
            "rename" => self.rename = on,
            "test_runner" => self.test_runner = on,
            "inlay_hints" => self.inlay_hints = on,
            "lantern_theme" => self.lantern_theme = on,
            _ => {}
        }
    }
}

/// Things the editor asks its owner to do (from vim `:` commands).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Request {
    Save,
    Close,
    Run,
    RunTests,
    Format,
}

/// Undo grouping for multi-step edits (a vim insert session is one undo step).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Batch {
    Off,
    /// The next snapshot starts the group.
    Pending,
    Active,
}

struct CompItem {
    label: String,
    kind: &'static str,
}

struct Completion {
    start: Pos,
    items: Vec<CompItem>,
    sel: usize,
    /// The player asked for it (Ctrl+Space) or moved through the list: then Enter accepts.
    /// Otherwise Enter just ends the line, so a popup that opened by itself never eats it.
    chosen: bool,
}

const KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "else", "enum", "false", "fn", "for", "if", "impl", "in", "let", "loop",
    "match", "mod", "move", "mut", "pub", "return", "self", "Self", "static", "struct", "trait", "true", "type",
    "use", "where", "while",
];

#[cfg(test)]
thread_local! {
    /// Unit tests get a private clipboard instead of the system one.
    static TEST_CLIPBOARD: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

fn set_clipboard(text: &str) {
    if crate::input::keylog() {
        crate::log::info(&format!("copy: {} chars to the clipboard", text.chars().count()));
    }
    #[cfg(not(test))]
    crate::clipboard::set(text);
    #[cfg(test)]
    TEST_CLIPBOARD.with(|c| *c.borrow_mut() = Some(text.to_string()));
}

fn get_clipboard() -> crate::clipboard::Clip {
    use crate::clipboard::Clip;
    #[cfg(not(test))]
    let clip = crate::clipboard::get();
    #[cfg(test)]
    let clip = TEST_CLIPBOARD.with(|c| c.borrow().clone()).map_or(Clip::Empty, Clip::Text);
    if crate::input::keylog() {
        let what = match &clip {
            Clip::Text(t) => format!("{} chars", t.chars().count()),
            Clip::Empty => "no text".into(),
            Clip::Busy => "busy".into(),
        };
        crate::log::info(&format!("paste: clipboard has {what}"));
    }
    clip
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

const INDENT: usize = 4;

/// Clock indirection so editing logic can be unit-tested without a window.
fn now() -> f64 {
    #[cfg(test)]
    {
        0.0
    }
    #[cfg(not(test))]
    {
        get_time()
    }
}
const UNDO_LIMIT: usize = 300;
const PAD: f32 = 6.0;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Default)]
pub struct Pos {
    pub row: usize,
    pub col: usize,
}

impl Pos {
    pub fn new(row: usize, col: usize) -> Self {
        Pos { row, col }
    }
}

#[derive(Clone, Debug)]
pub struct Marker {
    pub row: usize,
    pub col_start: usize,
    pub col_end: usize,
    pub error: bool,
    pub message: String,
    pub fixes: Vec<Fix>,
}

#[derive(Clone)]
struct Snap {
    lines: Vec<Vec<char>>,
    cur: Pos,
    anchor: Option<Pos>,
}

#[derive(Clone, Copy, PartialEq)]
enum EditKind {
    None,
    Type,
    Delete,
    Other,
}

pub struct Editor {
    lines: Vec<Vec<char>>,
    cur: Pos,
    anchor: Option<Pos>,
    want_col: usize,
    scroll_row: usize,
    scroll_col: usize,
    undo: Vec<Snap>,
    redo: Vec<Snap>,
    last_kind: EditKind,
    last_edit_time: f64,
    pub markers: Vec<Marker>,
    dragging: bool,
    last_click: (f64, Pos),
    blink_reset: f64,
    /// Set whenever the text changes; the owner clears it after saving.
    pub dirty: bool,
    vis_rows: usize,
    vis_cols: usize,
    features: Features,
    vim: vim::Vim,
    batch: Batch,
    /// Increments on every change to the text.
    pub edit_seq: u64,
    completion: Option<Completion>,
    /// Hover documentation (shared with Content).
    pub docs: Rc<HashMap<String, String>>,
    hover: Option<(String, f64)>,
    pub requests: Vec<Request>,
    status: Option<(String, f64)>,
    /// Extra text for the right side of the status bar (e.g. the live check state).
    pub status_right: String,
    /// Positions to return to after Go to Definition (Alt+Left).
    jump_stack: Vec<Pos>,
    picker: Option<tools::Picker>,
    /// Rename prompt: (old name, new name being typed).
    rename: Option<(String, String)>,
    keymap: keymap::Keymap,
    /// Docs shown at the cursor by a key (vim `K`), until the next key.
    key_hover: Option<String>,
    /// The text of the last whole-line copy/cut (Ctrl+C/X with nothing selected). Pasting
    /// exactly that text puts it on its own line above the cursor, as in other editors.
    line_copy: Option<String>,
}

fn char_class(c: char) -> u8 {
    if c.is_alphanumeric() || c == '_' {
        2
    } else if c.is_whitespace() {
        0
    } else {
        1
    }
}

impl Editor {
    pub fn new(text: &str) -> Self {
        let mut e = Editor {
            lines: vec![vec![]],
            cur: Pos::default(),
            anchor: None,
            want_col: 0,
            scroll_row: 0,
            scroll_col: 0,
            undo: vec![],
            redo: vec![],
            last_kind: EditKind::None,
            last_edit_time: 0.0,
            markers: vec![],
            dragging: false,
            last_click: (-10.0, Pos::default()),
            line_copy: None,
            blink_reset: 0.0,
            dirty: false,
            vis_rows: 20,
            vis_cols: 80,
            features: Features::default(),
            vim: vim::Vim::default(),
            batch: Batch::Off,
            edit_seq: 0,
            completion: None,
            docs: Rc::new(HashMap::new()),
            hover: None,
            requests: vec![],
            status: None,
            status_right: String::new(),
            jump_stack: vec![],
            picker: None,
            rename: None,
            keymap: keymap::Keymap::default(),
            key_hover: None,
        };
        e.set_text(text);
        e
    }

    pub fn set_text(&mut self, text: &str) {
        let text = ui::sanitize(&text.replace("\r\n", "\n"));
        self.lines = text.split('\n').map(|l| l.chars().collect()).collect();
        // Drop one trailing empty line from files that end in '\n', then keep one.
        while self.lines.len() > 1 && self.lines.last().is_some_and(|l| l.is_empty()) {
            self.lines.pop();
        }
        self.lines.push(vec![]);
        self.cur = Pos::default();
        self.anchor = None;
        self.scroll_row = 0;
        self.scroll_col = 0;
        self.markers.clear();
    }

    /// Replace all text as a single undoable edit.
    pub fn replace_all(&mut self, text: &str) {
        self.snapshot(EditKind::Other);
        let undo = std::mem::take(&mut self.undo);
        let redo = std::mem::take(&mut self.redo);
        self.set_text(text);
        self.undo = undo;
        self.redo = redo;
        self.dirty = true;
    }

    pub fn features(&self) -> &Features {
        &self.features
    }

    pub fn set_features(&mut self, f: Features) {
        let vim_changed = f.vim != self.features.vim;
        self.features = f;
        if vim_changed {
            self.vim = vim::Vim::default();
            self.end_batch();
            if self.features.vim {
                self.anchor = None;
                self.vim_sync();
            }
        }
        if !self.features.completion {
            self.completion = None;
        }
    }

    /// Whether Esc should go to the editor (vim, open popups) instead of closing the screen.
    pub fn eats_escape(&self) -> bool {
        self.features.vim || self.completion.is_some() || self.picker.is_some() || self.rename.is_some()
    }

    /// Replace the whole text (e.g. after formatting) as one undo step, keeping the cursor
    /// on the same line.
    pub fn replace_keep_cursor(&mut self, text: &str) {
        let cur = self.cur;
        let scroll = self.scroll_row;
        self.replace_all(text);
        self.cur = self.clamp(cur);
        self.scroll_row = scroll.min(self.lines.len().saturating_sub(1));
    }

    pub fn last_edit(&self) -> f64 {
        self.last_edit_time
    }

    fn set_status(&mut self, msg: String) {
        self.status = Some((msg, now()));
    }

    /// True when vim has no half-typed command (count, operator, f/t, ...).
    fn vim_idle(&self) -> bool {
        self.vim.pending_text().is_empty() && self.vim.cmdline.is_none()
    }

    /// Show the hover docs for the word under the cursor (vim `K`).
    fn hover_at_cursor(&mut self) {
        match self.doc_key_at(self.cur) {
            Some(k) => self.key_hover = Some(k),
            None => self.set_status(tr("No docs for this word.").into()),
        }
    }

    pub fn set_status_public(&mut self, msg: &str) {
        self.set_status(msg.to_string());
    }

    pub fn text(&self) -> String {
        let mut s: String =
            self.lines.iter().map(|l| l.iter().collect::<String>()).collect::<Vec<_>>().join("\n");
        if !s.ends_with('\n') {
            s.push('\n');
        }
        s
    }

    // ----- positions & selection -------------------------------------------------

    fn clamp(&self, p: Pos) -> Pos {
        let row = p.row.min(self.lines.len() - 1);
        Pos::new(row, p.col.min(self.lines[row].len()))
    }

    fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        if a == self.cur {
            return None;
        }
        Some(if a < self.cur { (a, self.cur) } else { (self.cur, a) })
    }

    fn selected_text(&self) -> Option<String> {
        let (a, b) = self.selection()?;
        let mut s = String::new();
        for row in a.row..=b.row {
            let line = &self.lines[row];
            let start = if row == a.row { a.col } else { 0 };
            let end = if row == b.row { b.col } else { line.len() };
            s.extend(&line[start..end]);
            if row != b.row {
                s.push('\n');
            }
        }
        Some(s)
    }

    fn move_to(&mut self, p: Pos, select: bool) {
        if select {
            if self.anchor.is_none() {
                self.anchor = Some(self.cur);
            }
        } else {
            self.anchor = None;
        }
        self.cur = self.clamp(p);
        self.last_kind = EditKind::None;
        self.blink_reset = now();
    }

    fn left_of(&self, p: Pos, word: bool) -> Pos {
        if p.col == 0 {
            return if p.row > 0 { Pos::new(p.row - 1, self.lines[p.row - 1].len()) } else { p };
        }
        if !word {
            return Pos::new(p.row, p.col - 1);
        }
        let line = &self.lines[p.row];
        let mut c = p.col;
        while c > 0 && char_class(line[c - 1]) == 0 {
            c -= 1;
        }
        if c > 0 {
            let cls = char_class(line[c - 1]);
            while c > 0 && char_class(line[c - 1]) == cls {
                c -= 1;
            }
        }
        Pos::new(p.row, c)
    }

    fn right_of(&self, p: Pos, word: bool) -> Pos {
        let line = &self.lines[p.row];
        if p.col >= line.len() {
            return if p.row + 1 < self.lines.len() { Pos::new(p.row + 1, 0) } else { p };
        }
        if !word {
            return Pos::new(p.row, p.col + 1);
        }
        let mut c = p.col;
        let cls = char_class(line[c]);
        while c < line.len() && char_class(line[c]) == cls {
            c += 1;
        }
        while c < line.len() && char_class(line[c]) == 0 {
            c += 1;
        }
        Pos::new(p.row, c)
    }

    fn indent_of(&self, row: usize) -> usize {
        self.lines[row].iter().take_while(|c| **c == ' ').count()
    }

    // ----- editing primitives ----------------------------------------------------

    fn snapshot(&mut self, kind: EditKind) {
        let now = now();
        self.edit_seq += 1;
        let group = match self.batch {
            Batch::Active => true,
            Batch::Pending => {
                self.batch = Batch::Active;
                false
            }
            Batch::Off => kind == self.last_kind && kind != EditKind::Other && now - self.last_edit_time < 1.5,
        };
        if !group {
            self.undo.push(Snap { lines: self.lines.clone(), cur: self.cur, anchor: self.anchor });
            if self.undo.len() > UNDO_LIMIT {
                self.undo.remove(0);
            }
            self.redo.clear();
        }
        self.last_kind = kind;
        self.last_edit_time = now;
        self.dirty = true;
        self.blink_reset = now;
        // Old compiler markers no longer line up once the text changes.
        self.markers.clear();
    }

    fn end_batch(&mut self) {
        self.batch = Batch::Off;
        self.last_kind = EditKind::None;
    }

    fn undo(&mut self) {
        if let Some(s) = self.undo.pop() {
            self.redo.push(Snap { lines: self.lines.clone(), cur: self.cur, anchor: self.anchor });
            self.restore(s);
        }
    }

    fn redo(&mut self) {
        if let Some(s) = self.redo.pop() {
            self.undo.push(Snap { lines: self.lines.clone(), cur: self.cur, anchor: self.anchor });
            self.restore(s);
        }
    }

    fn restore(&mut self, s: Snap) {
        self.lines = s.lines;
        self.cur = self.clamp(s.cur);
        self.anchor = s.anchor.map(|a| self.clamp(a));
        self.last_kind = EditKind::None;
        self.dirty = true;
        self.markers.clear();
    }

    fn delete_range(&mut self, a: Pos, b: Pos) {
        if a.row == b.row {
            self.lines[a.row].drain(a.col..b.col);
        } else {
            let tail: Vec<char> = self.lines[b.row][b.col..].to_vec();
            self.lines[a.row].truncate(a.col);
            self.lines[a.row].extend(tail);
            self.lines.drain(a.row + 1..=b.row);
        }
        self.cur = a;
        self.anchor = None;
    }

    fn delete_selection(&mut self) -> bool {
        if let Some((a, b)) = self.selection() {
            self.delete_range(a, b);
            true
        } else {
            self.anchor = None;
            false
        }
    }

    fn insert_str(&mut self, s: &str) {
        self.delete_selection();
        let s = ui::sanitize(&s.replace("\r\n", "\n"));
        for c in s.chars() {
            match c {
                '\r' => {}
                '\n' => {
                    let rest = self.lines[self.cur.row].split_off(self.cur.col);
                    self.lines.insert(self.cur.row + 1, rest);
                    self.cur = Pos::new(self.cur.row + 1, 0);
                }
                c => {
                    self.lines[self.cur.row].insert(self.cur.col, c);
                    self.cur.col += 1;
                }
            }
        }
        self.want_col = self.cur.col;
    }

    fn selected_rows(&self) -> (usize, usize) {
        match self.selection() {
            Some((a, b)) => {
                let end = if b.col == 0 && b.row > a.row { b.row - 1 } else { b.row };
                (a.row, end)
            }
            None => (self.cur.row, self.cur.row),
        }
    }

    fn shift_cols(&mut self, row: usize, delta: isize) {
        let fix = |p: &mut Pos| {
            if p.row == row {
                p.col = (p.col as isize + delta).max(0) as usize;
            }
        };
        fix(&mut self.cur);
        if let Some(a) = self.anchor.as_mut() {
            fix(a);
        }
    }

    fn indent_rows(&mut self, dedent: bool) {
        self.snapshot(EditKind::Other);
        let (r0, r1) = self.selected_rows();
        for row in r0..=r1 {
            if dedent {
                let n = self.indent_of(row).min(INDENT);
                self.lines[row].drain(0..n);
                self.shift_cols(row, -(n as isize));
            } else {
                for _ in 0..INDENT {
                    self.lines[row].insert(0, ' ');
                }
                self.shift_cols(row, INDENT as isize);
            }
        }
        self.cur = self.clamp(self.cur);
    }

    fn toggle_comment(&mut self) {
        self.snapshot(EditKind::Other);
        let (r0, r1) = self.selected_rows();
        let rows: Vec<usize> = (r0..=r1).filter(|r| self.lines[*r].iter().any(|c| *c != ' ')).collect();
        if rows.is_empty() {
            return;
        }
        let all_commented = rows.iter().all(|r| {
            let ind = self.indent_of(*r);
            self.lines[*r][ind..].starts_with(&['/', '/'])
        });
        let min_indent = rows.iter().map(|r| self.indent_of(*r)).min().unwrap_or(0);
        for row in rows {
            if all_commented {
                let ind = self.indent_of(row);
                let n = if self.lines[row].get(ind + 2) == Some(&' ') { 3 } else { 2 };
                self.lines[row].drain(ind..ind + n);
                self.shift_cols(row, -(n as isize));
            } else {
                for (i, c) in "// ".chars().enumerate() {
                    self.lines[row].insert(min_indent + i, c);
                }
                self.shift_cols(row, 3);
            }
        }
        self.cur = self.clamp(self.cur);
    }

    fn newline(&mut self) {
        self.snapshot(EditKind::Other);
        self.delete_selection();
        let row = self.cur.row;
        let col = self.cur.col;
        let indent = self.indent_of(row).min(col);
        let before = self.lines[row][..col].iter().rev().find(|c| !c.is_whitespace()).copied();
        let opens = matches!(before, Some('{' | '(' | '['));
        let mut rest: Vec<char> = self.lines[row].split_off(col);
        let lead = rest.iter().take_while(|c| **c == ' ').count();
        rest.drain(0..lead);
        // Trim trailing whitespace left on the line we split.
        while self.lines[row].last() == Some(&' ') && self.lines[row].len() > indent {
            self.lines[row].pop();
        }
        let closes = opens && matches!(rest.first(), Some('}' | ')' | ']'));
        let inner = indent + if opens { INDENT } else { 0 };
        if closes {
            let mut closing = vec![' '; indent];
            closing.extend(rest);
            self.lines.insert(row + 1, vec![' '; inner]);
            self.lines.insert(row + 2, closing);
        } else {
            let mut line = vec![' '; inner];
            line.extend(rest);
            self.lines.insert(row + 1, line);
        }
        self.cur = Pos::new(row + 1, inner);
        self.want_col = inner;
    }

    fn backspace(&mut self, word: bool) {
        self.snapshot(EditKind::Delete);
        if self.delete_selection() {
            return;
        }
        let Pos { row, col } = self.cur;
        if self.features.auto_pairs && col > 0 && !word {
            let line = &self.lines[row];
            let pair = matches!((line[col - 1], line.get(col)), ('(', Some(')')) | ('[', Some(']')) | ('{', Some('}')) | ('"', Some('"')));
            if pair {
                self.lines[row].drain(col - 1..col + 1);
                self.cur.col -= 1;
                self.want_col = self.cur.col;
                return;
            }
        }
        if col > 0 {
            let line = &self.lines[row];
            let start = if line[..col].iter().all(|c| *c == ' ') {
                (col - 1) / INDENT * INDENT
            } else if word {
                self.left_of(self.cur, true).col
            } else {
                col - 1
            };
            self.lines[row].drain(start..col);
            self.cur.col = start;
        } else if row > 0 {
            let line = self.lines.remove(row);
            let prev_len = self.lines[row - 1].len();
            self.lines[row - 1].extend(line);
            self.cur = Pos::new(row - 1, prev_len);
        }
        self.want_col = self.cur.col;
    }

    fn delete_forward(&mut self, word: bool) {
        self.snapshot(EditKind::Delete);
        if self.delete_selection() {
            return;
        }
        let end = self.right_of(self.cur, word);
        if end != self.cur {
            self.delete_range(self.cur, end);
        }
    }

    fn type_char(&mut self, c: char) {
        if self.features.auto_pairs && self.selection().is_none() && self.auto_pair(c) {
            return;
        }
        self.snapshot(EditKind::Type);
        self.delete_selection();
        let Pos { row, col } = self.cur;
        // Typing a closing brace on a whitespace-only line dedents it.
        if c == '}' && col >= INDENT && self.lines[row][..col].iter().all(|c| *c == ' ') {
            let target = (col - 1) / INDENT * INDENT;
            let target = target.min(col - INDENT.min(col));
            self.lines[row].drain(target..col);
            self.cur.col = target;
        }
        self.insert_str(&c.to_string());
    }

    /// Bracket-pair typing. Returns true if it handled the character.
    fn auto_pair(&mut self, c: char) -> bool {
        let Pos { row, col } = self.cur;
        let line = &self.lines[row];
        let next = line.get(col).copied();
        // Typing a closer that's already there just steps over it.
        if matches!(c, ')' | ']' | '}' | '"') && next == Some(c) {
            if c != '"' || line[..col].iter().filter(|ch| **ch == '"').count() % 2 == 1 {
                self.move_to(Pos::new(row, col + 1), false);
                self.want_col = self.cur.col;
                return true;
            }
        }
        let close = match c {
            '(' => ')',
            '[' => ']',
            '{' => '}',
            '"' => '"',
            _ => return false,
        };
        let free_after = next.is_none_or(|n| n.is_whitespace() || ")]};,.".contains(n));
        if !free_after {
            return false;
        }
        if c == '"' {
            let prev = if col > 0 { Some(line[col - 1]) } else { None };
            let inside_string = line[..col].iter().filter(|ch| **ch == '"').count() % 2 == 1;
            if inside_string || prev.is_some_and(|p| is_ident(p) || p == '\\') {
                return false;
            }
        }
        self.snapshot(EditKind::Type);
        self.lines[row].insert(col, c);
        self.lines[row].insert(col + 1, close);
        self.cur.col += 1;
        self.want_col = self.cur.col;
        true
    }

    /// The bracket at `p` and its partner, scanning across lines.
    fn bracket_match_at(&self, p: Pos) -> Option<(Pos, Pos)> {
        let ch = *self.lines.get(p.row)?.get(p.col)?;
        let (open, close, forward) = match ch {
            '(' => ('(', ')', true),
            '[' => ('[', ']', true),
            '{' => ('{', '}', true),
            ')' => ('(', ')', false),
            ']' => ('[', ']', false),
            '}' => ('{', '}', false),
            _ => return None,
        };
        let mut depth = 0i32;
        let mut q = p;
        for _ in 0..20_000 {
            let c = self.lines[q.row].get(q.col).copied();
            if c == Some(open) {
                depth += if forward { 1 } else { -1 };
            } else if c == Some(close) {
                depth += if forward { -1 } else { 1 };
            }
            if depth == 0 {
                return Some((p, q));
            }
            q = if forward {
                if q.col + 1 < self.lines[q.row].len() {
                    Pos::new(q.row, q.col + 1)
                } else {
                    let mut r = q.row + 1;
                    while r < self.lines.len() && self.lines[r].is_empty() {
                        r += 1;
                    }
                    if r >= self.lines.len() {
                        return None;
                    }
                    Pos::new(r, 0)
                }
            } else if q.col > 0 {
                Pos::new(q.row, q.col - 1)
            } else {
                let mut r = q.row;
                loop {
                    if r == 0 {
                        return None;
                    }
                    r -= 1;
                    if !self.lines[r].is_empty() {
                        break;
                    }
                }
                Pos::new(r, self.lines[r].len() - 1)
            };
        }
        None
    }

    /// Matching bracket pair next to the cursor, for highlighting.
    fn bracket_pair_near_cursor(&self) -> Option<(Pos, Pos)> {
        let c = self.cur;
        self.bracket_match_at(c).or_else(|| if c.col > 0 { self.bracket_match_at(Pos::new(c.row, c.col - 1)) } else { None })
    }

    // ----- completion ------------------------------------------------------------

    /// Identifier (with `::` paths) right before the cursor.
    fn word_before_cursor(&self) -> (Pos, String) {
        let line = &self.lines[self.cur.row];
        let mut s = self.cur.col.min(line.len());
        loop {
            if s > 0 && is_ident(line[s - 1]) {
                s -= 1;
            } else if s > 1 && line[s - 1] == ':' && line[s - 2] == ':' {
                s -= 2;
            } else {
                break;
            }
        }
        (Pos::new(self.cur.row, s), line[s..self.cur.col.min(line.len())].iter().collect())
    }

    fn refresh_completion(&mut self, force: bool) {
        let (start, prefix) = self.word_before_cursor();
        let starts_ok = prefix.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_');
        if !starts_ok || (prefix.chars().count() < 2 && !force) {
            self.completion = None;
            return;
        }
        let mut seen = std::collections::HashSet::new();
        let mut items = Vec::new();
        // Names from the player's own code first.
        for (r, line) in self.lines.iter().enumerate() {
            let mut i = 0;
            while i < line.len() {
                if is_ident(line[i]) && (i == 0 || !is_ident(line[i - 1])) {
                    let mut e = i;
                    while e < line.len() && is_ident(line[e]) {
                        e += 1;
                    }
                    let w: String = line[i..e].iter().collect();
                    let at_cursor = r == self.cur.row && e == self.cur.col;
                    if !at_cursor && w.len() >= 2 && !w.chars().next().unwrap().is_ascii_digit() && w.starts_with(&prefix) && w != prefix && !KEYWORDS.contains(&w.as_str()) && seen.insert(w.clone()) {
                        items.push(CompItem { label: w, kind: "local" });
                    }
                    i = e;
                } else {
                    i += 1;
                }
            }
        }
        let mut std_items: Vec<&String> = self.docs.keys().filter(|k| k.starts_with(&prefix) && **k != prefix).collect();
        std_items.sort_by_key(|k| (k.len(), (*k).clone()));
        for k in std_items {
            if seen.insert(k.clone()) {
                let kind = if KEYWORDS.contains(&k.as_str()) { "keyword" } else if k.ends_with('!') { "macro" } else { "std" };
                items.push(CompItem { label: k.clone(), kind });
            }
        }
        for k in KEYWORDS {
            if k.starts_with(&prefix) && *k != prefix && seen.insert(k.to_string()) {
                items.push(CompItem { label: k.to_string(), kind: "keyword" });
            }
        }
        if items.is_empty() {
            self.completion = None;
            return;
        }
        let prev = self.completion.as_ref().and_then(|c| c.items.get(c.sel)).map(|i| i.label.clone());
        let chosen = force || self.completion.as_ref().is_some_and(|c| c.chosen);
        let sel = prev.and_then(|p| items.iter().position(|i| i.label == p)).unwrap_or(0);
        items.truncate(40);
        self.completion = Some(Completion { start, items, sel, chosen });
    }

    fn accept_completion(&mut self) {
        let Some(c) = self.completion.take() else { return };
        let Some(item) = c.items.get(c.sel) else { return };
        let label = item.label.clone();
        self.snapshot(EditKind::Other);
        self.anchor = Some(c.start);
        self.delete_selection();
        if let Some(name) = label.strip_suffix('!') {
            // Macros: `println!()` with the cursor inside the parentheses.
            self.insert_str(&format!("{name}!()"));
            self.cur.col -= 1;
        } else {
            self.insert_str(&label);
        }
        self.want_col = self.cur.col;
        self.last_kind = EditKind::None;
    }

    /// Popup navigation. Returns true if the event was used.
    fn completion_event(&mut self, ev: Ev) -> bool {
        if self.completion.is_none() {
            if let Ev::Key(KeyCode::Space, m) = ev {
                if is_ctrl(m) && self.features.completion {
                    self.refresh_completion(true);
                    return true;
                }
            }
            return false;
        }
        let c = self.completion.as_mut().unwrap();
        let n = c.items.len();
        match ev {
            Ev::Key(KeyCode::Down, _) => (c.sel, c.chosen) = ((c.sel + 1) % n, true),
            Ev::Key(KeyCode::Up, _) => (c.sel, c.chosen) = ((c.sel + n - 1) % n, true),
            Ev::Key(KeyCode::N, m) if is_ctrl(m) => (c.sel, c.chosen) = ((c.sel + 1) % n, true),
            Ev::Key(KeyCode::P, m) if is_ctrl(m) => (c.sel, c.chosen) = ((c.sel + n - 1) % n, true),
            Ev::Key(KeyCode::Tab, m) if !is_ctrl(m) => self.accept_completion(),
            Ev::Key(KeyCode::Enter | KeyCode::KpEnter, m) if !is_ctrl(m) => {
                if c.chosen {
                    self.accept_completion();
                } else {
                    // Enter wasn't aimed at the popup: close it and make the new line.
                    self.completion = None;
                    return false;
                }
            }
            Ev::Key(KeyCode::Escape, _) => {
                self.completion = None;
                // In vim, Esc also leaves insert mode.
                return !self.features.vim;
            }
            Ev::Key(KeyCode::Backspace, _) | Ev::Char(_) => return false,
            Ev::Key(KeyCode::LeftShift | KeyCode::RightShift | KeyCode::LeftControl | KeyCode::RightControl, _) => {}
            Ev::Key(..) => {
                self.completion = None;
                return false;
            }
        }
        true
    }

    /// Shortcuts of the unlockable tools. Returns true if one was used.
    fn tool_key(&mut self, ev: Ev) -> bool {
        let Ev::Key(k, m) = ev else { return false };
        let ctrl = is_ctrl(m);
        match k {
            KeyCode::F12 if self.features.goto_def => self.goto_definition_at(self.cur),
            KeyCode::Left if m.alt && !m.ctrl && self.features.goto_def => self.jump_back(),
            KeyCode::O if ctrl && self.features.outline => {
                self.completion = None;
                self.picker = Some(tools::Picker { query: String::new(), sel: 0 });
            }
            KeyCode::R if ctrl && m.shift && self.features.rename => self.start_rename(),
            _ => return false,
        }
        true
    }

    // ----- quick fixes -----------------------------------------------------------

    fn apply_quick_fix(&mut self) {
        let row = self.cur.row;
        let fix = self.markers.iter().filter(|m| m.row == row).find_map(|m| m.fixes.first()).cloned();
        let Some(fix) = fix else {
            self.set_status(tr("No quick fix on this line.").into());
            return;
        };
        self.snapshot(EditKind::Other);
        let mut edits = fix.edits.clone();
        edits.sort_by_key(|e| std::cmp::Reverse((e.line_start, e.col_start)));
        for e in edits {
            let a = self.clamp(Pos::new(e.line_start.saturating_sub(1), e.col_start));
            let b = self.clamp(Pos::new(e.line_end.saturating_sub(1), e.col_end));
            self.delete_range(a, b.max(a));
            self.insert_str(&e.text);
        }
        self.last_kind = EditKind::None;
        self.set_status(trf("Applied: {fix}", &[("fix", &fix.label)]));
    }

    // ----- input -----------------------------------------------------------------

    /// Handle keyboard input for this frame.
    pub fn handle_keys(&mut self, input: &FrameInput) {
        for &ev in &input.events {
            self.process_event(ev);
        }
        if !input.events.is_empty() {
            self.ensure_visible();
        }
    }

    /// Debug/testing: type a key sequence. `<Esc>`, `<CR>`, `<BS>`, `<Tab>`, `<C-x>` (ctrl+letter),
    /// `<C-Space>` are special; everything else is typed as characters.
    pub fn feed_keys(&mut self, seq: &str) {
        let ctrl = KeyMods { ctrl: true, ..Default::default() };
        let mut rest = seq;
        while !rest.is_empty() {
            if let Some(end) = rest.strip_prefix('<').and_then(|r| r.find('>')) {
                let tok = &rest[1..end + 1];
                let ev = match tok {
                    "Esc" => Some(Ev::Key(KeyCode::Escape, KeyMods::default())),
                    "CR" => Some(Ev::Key(KeyCode::Enter, KeyMods::default())),
                    "BS" => Some(Ev::Key(KeyCode::Backspace, KeyMods::default())),
                    "Tab" => Some(Ev::Key(KeyCode::Tab, KeyMods::default())),
                    "Down" => Some(Ev::Key(KeyCode::Down, KeyMods::default())),
                    "C-Space" => Some(Ev::Key(KeyCode::Space, ctrl)),
                    "C-." => Some(Ev::Key(KeyCode::Period, ctrl)),
                    "F12" => Some(Ev::Key(KeyCode::F12, KeyMods::default())),
                    t if (t.len() == 3 && t.starts_with("C-")) || (t.len() == 5 && t.starts_with("C-S-")) => {
                        const LETTERS: [KeyCode; 26] = [
                            KeyCode::A, KeyCode::B, KeyCode::C, KeyCode::D, KeyCode::E, KeyCode::F, KeyCode::G,
                            KeyCode::H, KeyCode::I, KeyCode::J, KeyCode::K, KeyCode::L, KeyCode::M, KeyCode::N,
                            KeyCode::O, KeyCode::P, KeyCode::Q, KeyCode::R, KeyCode::S, KeyCode::T, KeyCode::U,
                            KeyCode::V, KeyCode::W, KeyCode::X, KeyCode::Y, KeyCode::Z,
                        ];
                        let c = t.as_bytes()[t.len() - 1].to_ascii_uppercase();
                        let mods = KeyMods { ctrl: true, shift: t.len() == 5, ..Default::default() };
                        c.is_ascii_uppercase().then(|| Ev::Key(LETTERS[(c - b'A') as usize], mods))
                    }
                    _ => None,
                };
                if let Some(ev) = ev {
                    self.process_event(ev);
                    rest = &rest[end + 2..];
                    continue;
                }
            }
            let c = rest.chars().next().unwrap();
            if c == '\n' {
                self.process_event(Ev::Key(KeyCode::Enter, KeyMods::default()));
            } else {
                self.process_event(Ev::Char(c));
            }
            rest = &rest[c.len_utf8()..];
        }
        self.ensure_visible();
    }

    fn process_event(&mut self, ev: Ev) {
        self.key_hover = None;
        // Ctrl+Enter is Run (handled by the coding screen); it shouldn't also edit or move.
        if let Ev::Key(KeyCode::Enter | KeyCode::KpEnter, m) = ev {
            if is_ctrl(m) {
                return;
            }
        }
        if self.picker_event(ev) || self.rename_event(ev) {
            return;
        }
        if self.features.vim && self.vim.mode != VimMode::Insert && self.vim.cmdline.is_none() && self.keymap_event(ev) {
            return;
        }
        if self.tool_key(ev) {
            return;
        }
        if self.completion_event(ev) {
            return;
        }
        if self.features.vim && self.vim_event(ev) {
            return;
        }
        match ev {
            Ev::Key(k, m) => {
                let open = self.completion.is_some();
                self.handle_key(k, m);
                if open && k == KeyCode::Backspace {
                    self.refresh_completion(false);
                }
            }
            Ev::Char(c) => {
                self.type_char(c);
                if self.features.completion {
                    if is_ident(c) || (c == ':' && self.completion.is_some()) {
                        self.refresh_completion(false);
                    } else {
                        self.completion = None;
                    }
                }
            }
        }
    }

    /// Copy the selection, or the whole line when nothing is selected.
    fn copy(&mut self) {
        let (text, whole_line) = match self.selected_text() {
            Some(text) => (text, false),
            None => (format!("{}
", self.lines[self.cur.row].iter().collect::<String>()), true),
        };
        set_clipboard(&text);
        self.line_copy = whole_line.then_some(text);
    }

    /// Cut the selection, or the whole line when nothing is selected.
    fn cut(&mut self) {
        self.snapshot(EditKind::Other);
        if let Some(text) = self.selected_text() {
            set_clipboard(&text);
            self.line_copy = None;
            self.delete_selection();
        } else {
            let row = self.cur.row;
            let line = format!("{}
", self.lines[row].iter().collect::<String>());
            set_clipboard(&line);
            self.line_copy = Some(line);
            if self.lines.len() > 1 {
                self.lines.remove(row);
            } else {
                self.lines[0].clear();
            }
            self.cur = self.clamp(Pos::new(row, self.want_col));
        }
        self.last_kind = EditKind::None;
    }

    fn paste(&mut self) {
        let text = match get_clipboard() {
            crate::clipboard::Clip::Text(t) if !t.is_empty() => t,
            crate::clipboard::Clip::Busy => {
                self.set_status(tr("Couldn't paste: another program is using the clipboard. Try again.").into());
                return;
            }
            _ => {
                self.set_status(tr("Nothing to paste: the clipboard has no text.").into());
                return;
            }
        };
        self.snapshot(EditKind::Other);
        let whole_line = self.selection().is_none() && self.line_copy.as_deref() == Some(text.as_str());
        if whole_line {
            // A copied line goes above the cursor's line; the cursor stays on its text.
            let col = self.cur.col;
            self.cur = Pos::new(self.cur.row, 0);
            self.insert_str(&text);
            self.cur = self.clamp(Pos::new(self.cur.row, col));
        } else {
            self.insert_str(&text);
        }
        self.want_col = self.cur.col;
        // Typing after a paste is its own undo step.
        self.last_kind = EditKind::None;
    }

    fn handle_key(&mut self, key: KeyCode, mods: KeyMods) {
        let ctrl = is_ctrl(mods);
        let shift = mods.shift;
        let page = self.vis_rows.saturating_sub(2).max(1);
        match key {
            KeyCode::Left => {
                if !shift && !ctrl {
                    if let Some((a, _)) = self.selection() {
                        self.move_to(a, false);
                        self.want_col = self.cur.col;
                        return;
                    }
                }
                let p = self.left_of(self.cur, ctrl);
                self.move_to(p, shift);
                self.want_col = self.cur.col;
            }
            KeyCode::Right => {
                if !shift && !ctrl {
                    if let Some((_, b)) = self.selection() {
                        self.move_to(b, false);
                        self.want_col = self.cur.col;
                        return;
                    }
                }
                let p = self.right_of(self.cur, ctrl);
                self.move_to(p, shift);
                self.want_col = self.cur.col;
            }
            KeyCode::Up => {
                let p = if self.cur.row == 0 {
                    Pos::new(0, 0)
                } else {
                    Pos::new(self.cur.row - 1, self.want_col)
                };
                self.move_to(p, shift);
            }
            KeyCode::Down => {
                let last = self.lines.len() - 1;
                let p = if self.cur.row == last {
                    Pos::new(last, self.lines[last].len())
                } else {
                    Pos::new(self.cur.row + 1, self.want_col)
                };
                self.move_to(p, shift);
            }
            KeyCode::PageUp => {
                let p = Pos::new(self.cur.row.saturating_sub(page), self.want_col);
                self.move_to(p, shift);
            }
            KeyCode::PageDown => {
                let p = Pos::new(self.cur.row + page, self.want_col);
                self.move_to(p, shift);
            }
            KeyCode::Home => {
                let p = if ctrl {
                    Pos::new(0, 0)
                } else {
                    // Smart home: toggle between first non-space and column 0.
                    let ind = self.indent_of(self.cur.row);
                    Pos::new(self.cur.row, if self.cur.col == ind { 0 } else { ind })
                };
                self.move_to(p, shift);
                self.want_col = self.cur.col;
            }
            KeyCode::End => {
                let row = if ctrl { self.lines.len() - 1 } else { self.cur.row };
                self.move_to(Pos::new(row, self.lines[row].len()), shift);
                self.want_col = self.cur.col;
            }
            KeyCode::Backspace => self.backspace(ctrl),
            KeyCode::Delete if shift && !ctrl => self.cut(),
            KeyCode::Delete => self.delete_forward(ctrl),
            KeyCode::Enter | KeyCode::KpEnter if !ctrl => self.newline(),
            KeyCode::Tab => {
                let multi = self.selection().is_some_and(|(a, b)| a.row != b.row);
                if shift || multi {
                    self.indent_rows(shift);
                } else {
                    self.snapshot(EditKind::Other);
                    self.delete_selection();
                    let n = INDENT - self.cur.col % INDENT;
                    self.insert_str(&" ".repeat(n));
                }
            }
            KeyCode::A if ctrl => {
                let last = self.lines.len() - 1;
                self.anchor = Some(Pos::new(0, 0));
                self.cur = Pos::new(last, self.lines[last].len());
            }
            // Ctrl+Insert / Shift+Delete / Shift+Insert: the classic Windows alternatives.
            KeyCode::C if ctrl => self.copy(),
            KeyCode::Insert if ctrl && !shift => self.copy(),
            KeyCode::X if ctrl => self.cut(),
            KeyCode::V if ctrl => self.paste(),
            KeyCode::Insert if shift && !ctrl => self.paste(),
            KeyCode::Z if ctrl && shift => self.redo(),
            KeyCode::Z if ctrl => self.undo(),
            KeyCode::Y if ctrl => self.redo(),
            KeyCode::D if ctrl => {
                self.snapshot(EditKind::Other);
                let row = self.cur.row;
                let line = self.lines[row].clone();
                self.lines.insert(row + 1, line);
                self.cur.row += 1;
                self.anchor = None;
            }
            KeyCode::Period if ctrl && self.features.quick_fix => self.apply_quick_fix(),
            KeyCode::Slash if ctrl => self.toggle_comment(),
            // Keys are physical positions: on Spanish/German layouts `/` is Shift+7.
            KeyCode::Key7 if ctrl && shift => self.toggle_comment(),
            KeyCode::K if ctrl => self.toggle_comment(),
            _ => {}
        }
    }

    fn ensure_visible(&mut self) {
        let rows = self.vis_rows.max(1);
        if self.cur.row < self.scroll_row {
            self.scroll_row = self.cur.row;
        } else if self.cur.row >= self.scroll_row + rows {
            self.scroll_row = self.cur.row + 1 - rows;
        }
        let cols = self.vis_cols.max(8);
        if self.cur.col < self.scroll_col {
            self.scroll_col = self.cur.col.saturating_sub(4);
        } else if self.cur.col >= self.scroll_col + cols - 2 {
            self.scroll_col = self.cur.col + 6 - cols;
        }
    }

    fn gutter_w(&self) -> f32 {
        ui::char_w(CODE_FONT) * 4.0 + if self.features.quick_fix { 28.0 } else { 14.0 }
    }

    fn pos_at(&self, area: Rect, mx: f32, my: f32) -> Pos {
        let lh = ui::line_h(CODE_FONT);
        let cw = ui::char_w(CODE_FONT);
        let rel_row = ((my - area.y - PAD) / lh).floor();
        let row = if rel_row < 0.0 {
            self.scroll_row.saturating_sub((-rel_row) as usize)
        } else {
            self.scroll_row + rel_row as usize
        };
        let rel_col = ((mx - area.x - self.gutter_w()) / cw).round().max(0.0) as usize;
        self.clamp(Pos::new(row, self.scroll_col + rel_col))
    }

    pub fn handle_mouse(&mut self, area: Rect) {
        // Only the text area: clicks on the status bar below it don't move the cursor.
        let area = Rect::new(area.x, area.y, area.w, area.h - (ui::line_h(UI_FONT) + 6.0));
        let (mx, my) = ui::mouse();
        let inside = area.contains(vec2(mx, my));
        if inside {
            let notches = ui::wheel_notches();
            if notches != 0.0 {
                let delta = (notches * 3.0) as isize;
                let max = self.lines.len().saturating_sub(1) as isize;
                self.scroll_row = (self.scroll_row as isize - delta).clamp(0, max) as usize;
            }
        }
        let ctrl_down = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
        if inside && ctrl_down && self.features.goto_def && is_mouse_button_pressed(MouseButton::Left) {
            let p = self.pos_at(area, mx, my);
            self.goto_definition_at(p);
            return;
        }
        if inside && is_mouse_button_pressed(MouseButton::Left) {
            self.completion = None;
            if self.features.vim {
                self.vim_mouse_pressed();
            }
            let p = self.pos_at(area, mx, my);
            let now = now();
            let shift = is_key_down(KeyCode::LeftShift) || is_key_down(KeyCode::RightShift);
            if now - self.last_click.0 < 0.35 && self.last_click.1 == p {
                // Double click: select word.
                let line = &self.lines[p.row];
                let cls = line.get(p.col).map(|c| char_class(*c)).unwrap_or(0);
                let mut s = p.col;
                while s > 0 && char_class(line[s - 1]) == cls {
                    s -= 1;
                }
                let mut e = p.col;
                while e < line.len() && char_class(line[e]) == cls {
                    e += 1;
                }
                self.anchor = Some(Pos::new(p.row, s));
                self.cur = Pos::new(p.row, e);
                self.dragging = false;
            } else {
                if shift {
                    if self.anchor.is_none() {
                        self.anchor = Some(self.cur);
                    }
                } else {
                    self.anchor = Some(p);
                }
                self.cur = p;
                self.dragging = true;
            }
            self.want_col = self.cur.col;
            self.last_click = (now, p);
            self.last_kind = EditKind::None;
            self.blink_reset = now;
        }
        if self.dragging {
            if is_mouse_button_down(MouseButton::Left) {
                let p = self.pos_at(area, mx, my);
                self.cur = p;
                self.want_col = p.col;
                if my < area.y || my > area.y + area.h {
                    self.ensure_visible();
                }
            } else {
                self.dragging = false;
            }
        }
        if self.features.vim {
            self.vim_sync();
        }
    }

    // ----- drawing ---------------------------------------------------------------

    /// Selection to paint: the regular selection, or vim's visual range.
    fn display_selection(&self) -> Option<(Pos, Pos)> {
        if self.features.vim && self.vim.is_visual() {
            let (a, b) = if self.vim.anchor() <= self.cur { (self.vim.anchor(), self.cur) } else { (self.cur, self.vim.anchor()) };
            return Some(if self.vim.mode == VimMode::VisualLine {
                (Pos::new(a.row, 0), Pos::new(b.row, self.lines[b.row].len() + 1))
            } else {
                (a, Pos::new(b.row, b.col + 1))
            });
        }
        self.selection()
    }

    pub fn draw(&mut self, full: Rect, focused: bool) {
        let lh = ui::line_h(CODE_FONT);
        let cw = ui::char_w(CODE_FONT);
        let gutter = self.gutter_w();
        let bar_h = ui::line_h(UI_FONT) + 6.0;
        let area = Rect::new(full.x, full.y, full.w, full.h - bar_h);
        self.vis_rows = ((area.h - PAD * 2.0) / lh).floor().max(1.0) as usize;
        self.vis_cols = ((area.w - gutter - PAD) / cw).floor().max(4.0) as usize;
        let max_scroll = self.lines.len().saturating_sub(1);
        self.scroll_row = self.scroll_row.min(max_scroll);

        let theme = if self.features.lantern_theme { &tools::LANTERN_THEME } else { &tools::DEFAULT_THEME };
        let lantern = self.features.lantern_theme;
        draw_rectangle(area.x, area.y, area.w, area.h, theme.bg);
        draw_rectangle(area.x, area.y, gutter - 6.0, area.h, theme.gutter);

        let text_x = area.x + gutter;
        let sel = self.display_selection();
        let vim_block = self.features.vim && self.vim.mode != VimMode::Insert;
        let brackets = if self.features.auto_pairs && focused { self.bracket_pair_near_cursor() } else { None };
        let mut in_block = false;
        let (mx, my) = ui::mouse();
        let mut hover_msg: Option<&Marker> = None;

        for row in 0..self.lines.len() {
            let spans = highlight_line(&self.lines[row], &mut in_block);
            if row < self.scroll_row {
                continue;
            }
            let vis = row - self.scroll_row;
            if vis >= self.vis_rows {
                break;
            }
            let y = area.y + PAD + vis as f32 * lh;

            // Current line highlight.
            if row == self.cur.row && sel.is_none() && focused {
                draw_rectangle(text_x - 4.0, y, area.w - gutter + 4.0, lh, theme.line);
            }

            // Selection.
            if let Some((a, b)) = sel {
                if row >= a.row && row <= b.row {
                    let s = if row == a.row { a.col } else { 0 };
                    let e = if row == b.row { b.col } else { self.lines[row].len() + 1 };
                    let s = s.max(self.scroll_col);
                    let e = e.min(self.scroll_col + self.vis_cols);
                    if e > s {
                        let x = text_x + (s - self.scroll_col) as f32 * cw;
                        draw_rectangle(x, y, (e - s) as f32 * cw, lh, theme.selection);
                    }
                }
            }

            // Gutter: line number + marker dot.
            let row_markers: Vec<&Marker> = self.markers.iter().filter(|m| m.row == row).collect();
            let num_color = if row == self.cur.row { pal::TEXT } else { pal::FAINT };
            let num = format!("{:>3}", row + 1);
            ui::text_at(&num, area.x + 4.0, y + 1.0, CODE_FONT, num_color);
            if let Some(m) = row_markers.iter().find(|m| m.error).or(row_markers.first()) {
                let c = if m.error { pal::ERR } else { pal::WARN };
                draw_rectangle(area.x + gutter - 13.0, y + lh / 2.0 - 3.0, 5.0, 6.0, c);
            }
            if self.features.quick_fix && row_markers.iter().any(|m| !m.fixes.is_empty()) {
                // Lightbulb: a quick fix is available on this line.
                let bx = area.x + gutter - 24.0;
                let by = y + lh / 2.0;
                draw_circle(bx, by - 1.5, 4.0, pal::WARN);
                draw_rectangle(bx - 2.0, by + 2.0, 4.0, 3.0, pal::DIM);
            }

            // Matching bracket glow.
            if let Some((a, b)) = brackets {
                for p in [a, b] {
                    if p.row == row && p.col >= self.scroll_col && p.col < self.scroll_col + self.vis_cols {
                        let x = text_x + (p.col - self.scroll_col) as f32 * cw;
                        draw_rectangle(x, y + 1.0, cw, lh - 2.0, Color::new(0.95, 0.75, 0.3, 0.22));
                        draw_rectangle_lines(x, y + 1.0, cw, lh - 2.0, 1.0, Color::new(0.95, 0.75, 0.3, 0.8));
                    }
                }
            }

            // Tokens.
            for (s, e, tok) in spans {
                let vs = s.max(self.scroll_col);
                let ve = e.min(self.scroll_col + self.vis_cols);
                if ve <= vs {
                    continue;
                }
                let txt: String = self.lines[row][vs..ve].iter().collect();
                if txt.trim().is_empty() {
                    continue;
                }
                let x = text_x + (vs - self.scroll_col) as f32 * cw;
                let color = if lantern { tools::lantern_tok_color(tok) } else { ui::tok_color(tok) };
                ui::text_at(&txt, x, y + 1.0, CODE_FONT, color);
            }

            // Squiggles.
            for m in &row_markers {
                let len = self.lines[row].len();
                let (s, e) = if m.col_start >= m.col_end || m.col_start >= len {
                    // Zero-width or past end: underline the trimmed line.
                    let ind = self.indent_of(row);
                    (ind.min(len), len.max(ind + 1))
                } else {
                    (m.col_start, m.col_end.min(len.max(m.col_start + 1)))
                };
                let s = s.max(self.scroll_col);
                let e = e.min(self.scroll_col + self.vis_cols);
                if e <= s {
                    continue;
                }
                let x0 = text_x + (s - self.scroll_col) as f32 * cw;
                let x1 = text_x + (e - self.scroll_col) as f32 * cw;
                let base = y + lh - 2.0;
                let color = if m.error { pal::ERR } else { pal::WARN };
                let mut x = x0;
                let mut up = true;
                while x < x1 {
                    let nx = (x + 3.0).min(x1);
                    let (y0, y1) = if up { (base, base - 2.0) } else { (base - 2.0, base) };
                    draw_line(x, y0, nx, y1, 1.5, color);
                    x = nx;
                    up = !up;
                }
                if mx >= x0 && mx <= x1 && my >= y && my <= y + lh {
                    hover_msg = Some(m);
                }
            }

            // Error lens: the message at the end of the line.
            if self.features.error_lens {
                if let Some(m) = row_markers.iter().find(|m| m.error).or(row_markers.first()) {
                    let start = (self.lines[row].len() + 3).max(self.scroll_col);
                    let room = (self.scroll_col + self.vis_cols).saturating_sub(start);
                    if room > 6 {
                        let mut msg = m.message.clone();
                        if self.features.quick_fix && !m.fixes.is_empty() {
                            msg = format!("{msg}  (Ctrl+. to fix)");
                        }
                        let shown: String = if msg.chars().count() > room - 2 {
                            msg.chars().take(room - 4).chain("...".chars()).collect()
                        } else {
                            msg
                        };
                        let x = text_x + (start - self.scroll_col) as f32 * cw;
                        let base = if m.error { pal::ERR } else { pal::WARN };
                        draw_rectangle(x - 6.0, y + 2.0, (shown.chars().count() as f32 + 1.0) * cw + 6.0, lh - 3.0, Color::new(base.r, base.g, base.b, 0.10));
                        ui::text_at(&shown, x, y + 1.0, CODE_FONT, Color::new(base.r, base.g, base.b, 0.85));
                    }
                }
            }

            // Cursor.
            if row == self.cur.row && focused && self.cur.col >= self.scroll_col {
                let x = text_x + (self.cur.col - self.scroll_col) as f32 * cw;
                if vim_block {
                    draw_rectangle(x, y + 1.0, cw, lh - 2.0, Color::new(0.95, 0.75, 0.3, 0.55));
                } else {
                    let blink = ((get_time() - self.blink_reset) * 2.0) as i64 % 2 == 0;
                    if blink {
                        draw_rectangle(x - 1.0, y + 1.0, 2.0, lh - 2.0, theme.cursor);
                    }
                }
            }
        }

        self.draw_status_bar(Rect::new(full.x, area.y + area.h, full.w, bar_h));

        if let Some(k) = &self.key_hover {
            if let Some(doc) = self.docs.get(k) {
                if self.cur.row >= self.scroll_row && self.cur.row < self.scroll_row + self.vis_rows {
                    let cx = area.x + self.gutter_w() + (self.cur.col.saturating_sub(self.scroll_col)) as f32 * cw;
                    let cy = area.y + PAD + (self.cur.row - self.scroll_row) as f32 * lh;
                    draw_tooltip(&format!("**{k}**
{doc}"), cx, cy, pal::ACCENT);
                }
            }
        }
        if let Some(m) = hover_msg {
            draw_tooltip(&m.message, mx, my, if m.error { pal::ERR } else { pal::WARN });
            self.hover = None;
        } else if self.features.hover_docs {
            self.draw_hover_doc(area, mx, my);
        }
        if focused {
            if self.features.inlay_hints && self.completion.is_none() {
                self.draw_signature(area);
            }
            self.draw_completion(area);
            self.draw_picker(area);
        }
    }

    fn draw_status_bar(&self, r: Rect) {
        draw_rectangle(r.x, r.y, r.w, r.h, pal::PANEL);
        draw_line(r.x, r.y, r.x + r.w, r.y, 1.0, pal::BORDER);
        // The status bar keeps the interface font: it shouldn't grow with the code font.
        let ty = r.y + ((r.h - ui::line_h(UI_FONT)) / 2.0).max(0.0);
        let cw = ui::char_w(UI_FONT);
        let mut x = r.x + 8.0;
        if self.features.vim {
            let (label, color) = match self.vim.mode {
                VimMode::Normal => ("NORMAL", pal::ACCENT),
                VimMode::Insert => ("INSERT", pal::OK),
                VimMode::Visual => ("VISUAL", pal::WARN),
                VimMode::VisualLine => ("V-LINE", pal::WARN),
            };
            let w = cw * label.len() as f32 + 12.0;
            draw_rectangle(x - 4.0, r.y + 2.0, w, r.h - 4.0, color);
            ui::text_at(label, x + 2.0, ty, UI_FONT, pal::BG);
            x += w + 8.0;
            if let Some(cmd) = &self.vim.cmdline {
                ui::text_at(&format!("{cmd}_"), x, ty, UI_FONT, pal::TEXT);
                return;
            }
            let pending = format!("{}{}", self.vim.pending_text(), self.keymap.pending_text());
            if !pending.is_empty() {
                ui::text_at(&pending, x, ty, UI_FONT, pal::DIM);
                x += cw * (pending.len() as f32 + 2.0);
            }
        }
        if let Some((old, new)) = &self.rename {
            ui::text_at(&trf("Rename `{old}` to: {new}_   (Enter to apply, Esc to cancel)", &[("old", &old), ("new", &new)]), x, ty, UI_FONT, pal::ACCENT);
            return;
        }
        if let Some((msg, t)) = &self.status {
            if now() - t < 4.0 {
                ui::text_at(msg, x, ty, UI_FONT, pal::WARN);
            }
        }
        let pos = format!("{}{}", if self.status_right.is_empty() { String::new() } else { format!("{}   ", self.status_right) }, trf("Ln {row}, Col {col}", &[("row", &(self.cur.row + 1)), ("col", &(self.cur.col + 1))]));
        let w = cw * pos.chars().count() as f32;
        ui::text_at(&pos, r.x + r.w - w - 10.0, ty, UI_FONT, pal::DIM);
    }

    /// Doc key for the word under the mouse: `println!`, `String::from`, `len`...
    fn doc_key_at(&self, p: Pos) -> Option<String> {
        let line = &self.lines[p.row];
        if p.col >= line.len() || !is_ident(line[p.col]) {
            return None;
        }
        let mut s = p.col;
        while s > 0 && is_ident(line[s - 1]) {
            s -= 1;
        }
        let mut e = p.col;
        while e < line.len() && is_ident(line[e]) {
            e += 1;
        }
        let word: String = line[s..e].iter().collect();
        let mut keys = Vec::new();
        if line.get(e) == Some(&'!') {
            keys.push(format!("{word}!"));
        }
        if s >= 2 && line[s - 1] == ':' && line[s - 2] == ':' {
            let mut ps = s - 2;
            while ps > 0 && is_ident(line[ps - 1]) {
                ps -= 1;
            }
            let ty: String = line[ps..s - 2].iter().collect();
            keys.push(format!("{ty}::{word}"));
        }
        keys.push(word);
        keys.into_iter().find(|k| self.docs.contains_key(k))
    }

    fn draw_hover_doc(&mut self, area: Rect, mx: f32, my: f32) {
        let lh = ui::line_h(CODE_FONT);
        let cw = ui::char_w(CODE_FONT);
        let inside = area.contains(vec2(mx, my)) && mx > area.x + self.gutter_w();
        let key = if inside {
            let rel_row = ((my - area.y - PAD) / lh).floor();
            let col = ((mx - area.x - self.gutter_w()) / cw).floor();
            let row = self.scroll_row + rel_row.max(0.0) as usize;
            if rel_row >= 0.0 && row < self.lines.len() {
                self.doc_key_at(Pos::new(row, self.scroll_col + col.max(0.0) as usize))
            } else {
                None
            }
        } else {
            None
        };
        match (key, &self.hover) {
            (Some(k), Some((h, t))) if *h == k => {
                if now() - t > 0.35 {
                    if let Some(doc) = self.docs.get(&k) {
                        draw_tooltip(&format!("**{k}**\n{doc}"), mx, my, pal::ACCENT);
                    }
                }
            }
            (Some(k), _) => self.hover = Some((k, now())),
            (None, _) => self.hover = None,
        }
    }

    fn draw_completion(&self, area: Rect) {
        let Some(c) = &self.completion else { return };
        let lh = ui::line_h(CODE_FONT);
        let cw = ui::char_w(CODE_FONT);
        if c.start.row < self.scroll_row || c.start.row >= self.scroll_row + self.vis_rows {
            return;
        }
        let shown = 8.min(c.items.len());
        let first = c.sel.saturating_sub(shown - 1).min(c.items.len() - shown);
        let label_w = c.items.iter().map(|i| i.label.chars().count()).max().unwrap_or(4).max(10);
        let w = (label_w + 10) as f32 * cw + 16.0;
        let h = shown as f32 * lh + 8.0;
        let x0 = area.x + self.gutter_w() + c.start.col.saturating_sub(self.scroll_col) as f32 * cw - 8.0;
        let x = x0.min(area.x + area.w - w - 4.0).max(area.x + 4.0);
        let row_y = area.y + PAD + (c.start.row - self.scroll_row) as f32 * lh;
        let y = if row_y + lh + h < area.y + area.h { row_y + lh + 2.0 } else { row_y - h - 2.0 };
        ui::panel(Rect::new(x, y, w, h), pal::PANEL_LIGHT, pal::ACCENT);
        for (i, item) in c.items.iter().enumerate().skip(first).take(shown) {
            let iy = y + 4.0 + (i - first) as f32 * lh;
            if i == c.sel {
                draw_rectangle(x + 2.0, iy, w - 4.0, lh, pal::SELECTION);
            }
            ui::text_at(&item.label, x + 8.0, iy + 1.0, CODE_FONT, pal::TEXT);
            let kw = item.kind.len() as f32 * cw;
            ui::text_at(item.kind, x + w - kw - 8.0, iy + 1.0, CODE_FONT, pal::FAINT);
        }
        // Doc preview for the selected item.
        if let Some(doc) = c.items.get(c.sel).and_then(|i| self.docs.get(&i.label)) {
            let lines = ui::layout_rich(doc, 44, pal::TEXT);
            let dh = lines.len().min(8) as f32 * ui::line_h(ui::UI_FONT) + 14.0;
            let dw = 44.0 * ui::char_w(ui::UI_FONT) + 20.0;
            let dx = if x + w + dw + 6.0 < ui::sw() { x + w + 4.0 } else { (x - dw - 4.0).max(4.0) };
            // Above the line, the doc box grows upward too, so it never covers the line being typed.
            let above = y < row_y;
            let dy = if above { (y + h - dh).max(4.0) } else { y.min(ui::sh() - dh - 4.0) };
            ui::panel(Rect::new(dx, dy, dw, dh), pal::PANEL, pal::BORDER);
            ui::draw_rich(&lines, Rect::new(dx + 10.0, dy + 7.0, dw - 20.0, dh - 10.0), 0.0, ui::UI_FONT);
        }
    }
}

fn draw_tooltip(msg: &str, mx: f32, my: f32, accent: Color) {
    let cw = ui::char_w(ui::UI_FONT);
    let lines = ui::layout_rich(msg, 60, pal::TEXT);
    let w = lines
        .iter()
        .map(|l| l.segs.iter().map(|(s, _)| s.chars().count()).sum::<usize>())
        .max()
        .unwrap_or(10) as f32
        * cw
        + 20.0;
    let h = lines.len() as f32 * ui::line_h(ui::UI_FONT) + 14.0;
    let x = (mx + 12.0).min(ui::sw() - w - 4.0).max(4.0);
    let y = if my + 20.0 + h > ui::sh() { my - h - 8.0 } else { my + 20.0 };
    ui::panel(Rect::new(x, y, w, h), pal::PANEL, accent);
    ui::draw_rich(&lines, Rect::new(x + 10.0, y + 7.0, w - 20.0, h), 0.0, ui::UI_FONT);
}

#[cfg(test)]
mod tests {
    use super::*;

    // These tests avoid functions that need a macroquad context (get_time etc.)
    // by poking the primitives directly.

    #[test]
    fn delete_range_across_lines() {
        let mut e = Editor {
            lines: vec!["abc".chars().collect(), "def".chars().collect(), "ghi".chars().collect()],
            ..Editor::blank_for_test()
        };
        e.delete_range(Pos::new(0, 1), Pos::new(2, 1));
        assert_eq!(e.lines.len(), 1);
        assert_eq!(e.lines[0].iter().collect::<String>(), "ahi");
    }

    fn ed(text: &str) -> Editor {
        let mut e = Editor::blank_for_test();
        e.set_text(text);
        e
    }

    fn type_str(e: &mut Editor, s: &str) {
        for c in s.chars() {
            if c == '\n' {
                e.newline();
            } else {
                e.type_char(c);
            }
        }
    }

    #[test]
    fn enter_after_brace_indents_and_splits_closing_brace() {
        let mut e = ed("fn main() {}");
        e.cur = Pos::new(0, 11); // between { and }
        e.newline();
        assert_eq!(e.text(), "fn main() {\n    \n}\n");
        assert_eq!(e.cur, Pos::new(1, 4));
    }

    #[test]
    fn enter_keeps_indentation() {
        let mut e = ed("    let x = 1;");
        e.cur = Pos::new(0, 14);
        e.newline();
        assert_eq!(e.cur, Pos::new(1, 4));
    }

    #[test]
    fn typing_closing_brace_dedents() {
        let mut e = ed("fn f() {");
        e.cur = Pos::new(0, 8);
        type_str(&mut e, "\nlet a = 1;\n}");
        assert_eq!(e.text(), "fn f() {\n    let a = 1;\n}\n");
    }

    #[test]
    fn backspace_in_indent_removes_a_level() {
        let mut e = ed("        x");
        e.cur = Pos::new(0, 8);
        e.backspace(false);
        assert_eq!(e.text(), "    x\n");
        assert_eq!(e.cur, Pos::new(0, 4));
    }

    #[test]
    fn backspace_at_line_start_joins_lines() {
        let mut e = ed("ab\ncd");
        e.cur = Pos::new(1, 0);
        e.backspace(false);
        assert_eq!(e.text(), "abcd\n");
        assert_eq!(e.cur, Pos::new(0, 2));
    }

    #[test]
    fn undo_and_redo() {
        let mut e = ed("x");
        e.cur = Pos::new(0, 1);
        e.newline();
        type_str(&mut e, "abc");
        assert_eq!(e.text(), "x\nabc\n");
        e.undo(); // the typing group
        assert_eq!(e.text(), "x\n\n");
        e.undo(); // the newline
        assert_eq!(e.text(), "x\n");
        e.redo();
        e.redo();
        assert_eq!(e.text(), "x\nabc\n");
    }

    #[test]
    fn selection_is_replaced_by_typing() {
        let mut e = ed("let x = 5;");
        e.anchor = Some(Pos::new(0, 4));
        e.cur = Pos::new(0, 5);
        e.type_char('y');
        assert_eq!(e.text(), "let y = 5;\n");
    }

    #[test]
    fn toggle_comment_roundtrip() {
        let mut e = ed("    a();\n    b();");
        e.anchor = Some(Pos::new(0, 0));
        e.cur = Pos::new(1, 3);
        e.toggle_comment();
        assert_eq!(e.text(), "    // a();\n    // b();\n");
        e.toggle_comment();
        assert_eq!(e.text(), "    a();\n    b();\n");
    }

    #[test]
    fn tab_indents_selected_rows() {
        let mut e = ed("a\nb");
        e.anchor = Some(Pos::new(0, 0));
        e.cur = Pos::new(1, 1);
        e.indent_rows(false);
        assert_eq!(e.text(), "    a\n    b\n");
        e.indent_rows(true);
        assert_eq!(e.text(), "a\nb\n");
    }

    #[test]
    fn paste_normalizes_tabs_and_crlf() {
        let mut e = ed("");
        e.insert_str("fn f() {\r\n\tx\r\n}");
        assert_eq!(e.text(), "fn f() {\n    x\n}\n");
    }

    #[test]
    fn copied_line_pastes_above_not_inside() {
        let mut e = ed("let a = 1;
let b = 2;");
        e.feed_keys("<C-c>"); // nothing selected: copies the whole first line
        e.cur = Pos::new(1, 5);
        e.feed_keys("<C-v>");
        assert_eq!(e.text(), "let a = 1;
let a = 1;
let b = 2;
");
        assert_eq!(e.cur, Pos::new(2, 5), "the cursor stays on its own text");
    }

    #[test]
    fn cut_line_then_paste_moves_it() {
        let mut e = ed("one
two
three");
        e.feed_keys("<C-x>"); // cut "one"
        assert_eq!(e.text(), "two
three
");
        e.cur = Pos::new(1, 0);
        e.feed_keys("<C-v>");
        assert_eq!(e.text(), "two
one
three
");
    }

    #[test]
    fn selection_copy_pastes_inline_and_replaces_selection() {
        let mut e = ed("abc def");
        e.anchor = Some(Pos::new(0, 0));
        e.cur = Pos::new(0, 3);
        e.feed_keys("<C-c>");
        e.anchor = Some(Pos::new(0, 4));
        e.cur = Pos::new(0, 7);
        e.feed_keys("<C-v>");
        assert_eq!(e.text(), "abc abc
");
        e.feed_keys("<C-z>");
        assert_eq!(e.text(), "abc def
", "one undo reverts the paste");
    }

    #[test]
    fn word_motion() {
        let e = Editor { lines: vec!["let mut x = 5;".chars().collect()], ..Editor::blank_for_test() };
        assert_eq!(e.right_of(Pos::new(0, 0), true), Pos::new(0, 4));
        assert_eq!(e.left_of(Pos::new(0, 7), true), Pos::new(0, 4));
    }

    impl Editor {
        pub(crate) fn blank_for_test() -> Self {
            Editor::new("")
        }
    }
}
