//! Vim key mappings for editor actions (`<leader>gd` = go to definition, ...).
//!
//! Sequences are written in vim notation: `<leader>`, `<Space>`, `<C-x>` (ctrl+letter) and
//! plain characters. In normal and visual mode, typed keys are buffered while they could
//! still become a mapping; a complete mapping runs its action, anything else is replayed as
//! ordinary vim input. An ambiguous sequence (both a mapping and the start of a longer one)
//! waits up to a second, like vim's `timeoutlen`.

use super::{Editor, Request};
use crate::i18n::n_;
use crate::input::{Ev, is_ctrl};
use macroquad::prelude::KeyCode;

/// (action id, label, editor feature that unlocks it, default mapping).
pub const VIM_ACTIONS: &[(&str, &str, Option<&str>, &str)] = &[
    ("run", n_("Run the code"), None, "<leader>x"),
    ("goto_def", n_("Go to definition"), Some("goto_def"), "<leader>gd"),
    ("jump_back", n_("Jump back"), Some("goto_def"), "<C-o>"),
    ("hover", n_("Show docs under cursor"), Some("hover_docs"), "K"),
    ("outline", n_("Symbol outline"), Some("outline"), "<leader>o"),
    ("rename", n_("Rename symbol"), Some("rename"), "<leader>rn"),
    ("quick_fix", n_("Apply quick fix"), Some("quick_fix"), "<leader>ca"),
    ("my_tests", n_("Run my tests"), Some("test_runner"), "<leader>t"),
    ("format", n_("Format file"), Some("format_on_save"), "<leader>f"),
];

const TIMEOUT: f64 = 1.0;

/// Split a mapping like `<leader>gd` into tokens, expanding `<leader>`.
pub fn tokens(seq: &str, leader: &str) -> Vec<String> {
    let mut out = vec![];
    let mut rest = seq;
    while let Some(c) = rest.chars().next() {
        if c == '<' {
            if let Some(end) = rest.find('>') {
                let tok = &rest[..=end];
                if tok.eq_ignore_ascii_case("<leader>") {
                    out.extend(tokens(leader, " "));
                } else {
                    out.push(normalize(tok));
                }
                rest = &rest[end + 1..];
                continue;
            }
        }
        out.push(if c == ' ' { "<Space>".to_string() } else { c.to_string() });
        rest = &rest[c.len_utf8()..];
    }
    out
}

fn normalize(tok: &str) -> String {
    let inner = &tok[1..tok.len() - 1];
    if inner.eq_ignore_ascii_case("space") {
        return "<Space>".into();
    }
    if let Some(k) = inner.strip_prefix("C-").or_else(|| inner.strip_prefix("c-")) {
        return format!("<C-{}>", k.to_ascii_lowercase());
    }
    tok.to_string()
}

/// The token for a typed event, if it can be part of a mapping.
pub fn token_of(ev: Ev) -> Option<String> {
    match ev {
        Ev::Char(' ') => Some("<Space>".into()),
        Ev::Char(c) => Some(c.to_string()),
        Ev::Key(k, m) if is_ctrl(m) => {
            let name = format!("{k:?}");
            (name.len() == 1).then(|| format!("<C-{}>", name.to_ascii_lowercase()))
        }
        _ => None,
    }
}

#[derive(Default)]
pub struct Keymap {
    /// (tokens, action id)
    maps: Vec<(Vec<String>, String)>,
    /// Keys typed so far that could still become a mapping, with their events.
    pending: Vec<(String, Ev)>,
    pending_since: f64,
    replaying: bool,
}

impl Keymap {
    pub fn new(leader: &str, user: &std::collections::BTreeMap<String, String>, unlocked: &dyn Fn(&str) -> bool) -> Self {
        let mut maps = vec![];
        for (id, _, feature, default) in VIM_ACTIONS {
            if feature.is_some_and(|f| !unlocked(f)) {
                continue;
            }
            let seq = user.get(*id).map(String::as_str).unwrap_or(default);
            let t = tokens(seq, leader);
            if !t.is_empty() {
                maps.push((t, id.to_string()));
            }
        }
        Keymap { maps, pending: vec![], pending_since: 0.0, replaying: false }
    }

    fn exact(&self, seq: &[String]) -> Option<String> {
        self.maps.iter().find(|(t, _)| t.as_slice() == seq).map(|(_, a)| a.clone())
    }

    fn is_prefix(&self, seq: &[String]) -> bool {
        self.maps.iter().any(|(t, _)| t.len() > seq.len() && t[..seq.len()] == *seq)
    }

    /// Pending keys for the status bar.
    pub fn pending_text(&self) -> String {
        self.pending.iter().map(|(t, _)| t.as_str()).collect()
    }
}

impl Editor {
    pub fn set_keymap(&mut self, keymap: Keymap) {
        self.keymap = keymap;
    }

    /// Feed an event to the vim keymap (normal/visual mode). Returns true if it was consumed.
    pub(super) fn keymap_event(&mut self, ev: Ev) -> bool {
        if self.keymap.replaying || self.keymap.maps.is_empty() {
            return false;
        }
        let buffering = !self.keymap.pending.is_empty();
        if !buffering && !self.vim_idle() {
            return false; // in the middle of a vim command (count, operator, f/t...)
        }
        let tok = match token_of(ev) {
            Some(t) => t,
            None => {
                if buffering {
                    if matches!(ev, Ev::Key(KeyCode::Escape, _)) {
                        self.keymap.pending.clear();
                        return true;
                    }
                    // Plain key-down events accompany typed characters; ignore them here.
                    return true;
                }
                return false;
            }
        };
        let mut seq: Vec<String> = self.keymap.pending.iter().map(|(t, _)| t.clone()).collect();
        seq.push(tok.clone());
        let exact = self.keymap.exact(&seq);
        let prefix = self.keymap.is_prefix(&seq);
        match (exact, prefix) {
            (Some(action), false) => {
                self.keymap.pending.clear();
                self.run_action(&action);
                true
            }
            (_, true) => {
                self.keymap.pending.push((tok, ev));
                self.keymap.pending_since = super::now();
                true
            }
            (None, false) => {
                if !buffering {
                    return false;
                }
                // Not a mapping after all: replay everything as normal vim input.
                let mut evs: Vec<Ev> = self.keymap.pending.drain(..).map(|(_, e)| e).collect();
                evs.push(ev);
                self.keymap.replaying = true;
                for e in evs {
                    self.process_event(e);
                }
                self.keymap.replaying = false;
                true
            }
        }
    }

    /// Resolve a pending sequence after the timeout. Call once per frame.
    pub fn tick(&mut self) {
        if self.keymap.pending.is_empty() || super::now() - self.keymap.pending_since < TIMEOUT {
            return;
        }
        let seq: Vec<String> = self.keymap.pending.iter().map(|(t, _)| t.clone()).collect();
        if let Some(action) = self.keymap.exact(&seq) {
            self.keymap.pending.clear();
            self.run_action(&action);
        } else {
            let evs: Vec<Ev> = self.keymap.pending.drain(..).map(|(_, e)| e).collect();
            self.keymap.replaying = true;
            for e in evs {
                self.process_event(e);
            }
            self.keymap.replaying = false;
        }
    }

    pub fn run_action(&mut self, action: &str) {
        match action {
            "goto_def" => self.goto_definition_at(self.cur),
            "jump_back" => self.jump_back(),
            "hover" => self.hover_at_cursor(),
            "outline" => {
                self.completion = None;
                self.picker = Some(super::tools::Picker { query: String::new(), sel: 0 });
            }
            "rename" => self.start_rename(),
            "quick_fix" => self.apply_quick_fix(),
            "my_tests" => self.requests.push(Request::RunTests),
            "format" => self.requests.push(Request::Format),
            "run" => self.requests.push(Request::Run),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Editor, Features};
    use super::*;
    use std::collections::BTreeMap;

    fn ed(text: &str) -> Editor {
        let mut e = Editor::blank_for_test();
        e.set_text(text);
        e.set_features(Features { vim: true, goto_def: true, hover_docs: true, ..Default::default() });
        let on = |f: &str| f == "goto_def" || f == "hover_docs";
        e.set_keymap(Keymap::new(" ", &BTreeMap::new(), &on));
        e
    }

    #[test]
    fn parses_notation() {
        assert_eq!(tokens("<leader>gd", " "), ["<Space>", "g", "d"]);
        assert_eq!(tokens("<leader>rn", ","), [",", "r", "n"]);
        assert_eq!(tokens("<C-O>", " "), ["<C-o>"]);
    }

    #[test]
    fn leader_gd_jumps_to_definition() {
        let mut e = ed("fn helper() {}\n\nfn main() {\n    helper();\n}");
        e.feed_keys("3j4l"); // on `helper` in main
        assert_eq!(e.cur.row, 3);
        e.feed_keys(" gd");
        assert_eq!(e.cur.row, 0, "jumped to the fn");
        e.feed_keys("<C-o>");
        assert_eq!(e.cur.row, 3, "jumped back");
    }

    #[test]
    fn unmapped_sequences_fall_through_to_vim() {
        let mut e = ed("abc def");
        e.feed_keys(" q"); // not a mapping: space = move right, q = nothing
        e.feed_keys("x");
        assert_eq!(e.text(), "ac def
");
    }

    #[test]
    fn runs_editor_requests_and_respects_locks() {
        let mut e = ed("fn a() {}
fn main() { a(); }");
        e.feed_keys(" x");
        assert_eq!(e.requests, vec![Request::Run]);
        let none = |_: &str| false;
        e.set_keymap(Keymap::new(" ", &BTreeMap::new(), &none));
        e.feed_keys("j0f(h gd"); // go to definition is locked: no jump
        assert_eq!(e.cur.row, 1);
    }
}
