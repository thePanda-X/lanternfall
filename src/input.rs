//! Raw keyboard input with OS key-repeat, for the code editor.
//!
//! macroquad's `is_key_pressed` ignores repeats, which feels wrong in a text editor
//! (holding Backspace must keep deleting). We subscribe to the raw miniquad events.

use macroquad::input::utils::{register_input_subscriber, repeat_all_miniquad_input};
use macroquad::miniquad::{EventHandler, KeyCode, KeyMods};

/// One input event, in the order it happened (vim needs exact ordering of keys vs chars).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ev {
    Key(KeyCode, KeyMods),
    Char(char),
}

#[derive(Default)]
pub struct FrameInput {
    /// Every key press and typed character in order.
    pub events: Vec<Ev>,
    /// Key presses this frame, including OS auto-repeats.
    pub keys: Vec<(KeyCode, KeyMods)>,
    /// Typed characters this frame (already layout-translated, e.g. AltGr+7 = '{').
    pub chars: Vec<char>,
}

impl FrameInput {
    /// True if `key` was pressed with Ctrl (and not as part of AltGr).
    pub fn ctrl(&self, key: KeyCode) -> bool {
        self.keys.iter().any(|(k, m)| *k == key && is_ctrl(*m))
    }
}

/// On Windows, AltGr is reported as Ctrl+Alt. Treat that as "not a shortcut". On macOS, Cmd
/// (reported as the logo key) works as Ctrl; elsewhere the Windows/Super key is the system's
/// (Win+V is the clipboard history), so it is not a shortcut key for the game.
pub fn is_ctrl(m: KeyMods) -> bool {
    ctrl_for(m, cfg!(target_os = "macos"))
}

fn ctrl_for(m: KeyMods, mac: bool) -> bool {
    (m.ctrl && !m.alt) || (mac && m.logo)
}

/// Whether a character event is text the player typed. Control characters aren't, and on
/// macOS neither is U+F700-U+F8FF: Cocoa reports arrows, Home/End, Page Up/Down, forward
/// Delete and F1-F35 with characters from that range (`NSUpArrowFunctionKey` = U+F700...),
/// and miniquad passes them on as typed text.
fn is_typed(c: char, mac: bool) -> bool {
    !c.is_control() && !(mac && ('\u{F700}'..='\u{F8FF}').contains(&c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn super_key_is_ctrl_only_on_macos() {
        let logo = KeyMods { logo: true, ..Default::default() };
        assert!(ctrl_for(logo, true), "Cmd works as Ctrl on macOS");
        assert!(!ctrl_for(logo, false), "the Windows key is not Ctrl");
        let ctrl = KeyMods { ctrl: true, ..Default::default() };
        assert!(ctrl_for(ctrl, false) && ctrl_for(ctrl, true));
        let altgr = KeyMods { ctrl: true, alt: true, ..Default::default() };
        assert!(!ctrl_for(altgr, false), "AltGr isn't a shortcut");
    }

    #[test]
    #[cfg_attr(not(target_os = "macos"), ignore = "macOS only")]
    fn macos_function_key_chars_are_not_typed() {
        // Up arrow, Home, forward Delete, F5, and the end of Apple's range.
        for c in ['\u{F700}', '\u{F729}', '\u{F728}', '\u{F708}', '\u{F8FF}'] {
            assert!(!is_typed(c, true), "U+{:04X} is a key, not text", c as u32);
            assert!(is_typed(c, false), "other systems don't use the range for keys");
        }
        for c in ['a', 'ñ', '{', '€', '\u{F6FF}'] {
            assert!(is_typed(c, true));
        }
        assert!(!is_typed('\u{7f}', true) && !is_typed('\t', false));
    }
}

/// Debug aid (LF_KEYLOG=1): write every raw key and character event to the log file, to
/// diagnose shortcuts that don't arrive as expected on some keyboards.
pub fn keylog() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("LF_KEYLOG").is_some())
}

#[derive(Default)]
struct Collector {
    frame: FrameInput,
}

impl EventHandler for Collector {
    fn update(&mut self) {}
    fn draw(&mut self) {}

    fn key_down_event(&mut self, keycode: KeyCode, keymods: KeyMods, _repeat: bool) {
        if keylog() {
            crate::log::info(&format!("key down {keycode:?} {keymods:?}"));
        }
        self.frame.keys.push((keycode, keymods));
        self.frame.events.push(Ev::Key(keycode, keymods));
    }

    fn char_event(&mut self, character: char, keymods: KeyMods, _repeat: bool) {
        if keylog() {
            crate::log::info(&format!("char {character:?} {keymods:?}"));
        }
        if !is_typed(character, cfg!(target_os = "macos")) || is_ctrl(keymods) {
            return;
        }
        self.frame.chars.push(character);
        self.frame.events.push(Ev::Char(character));
    }
}

pub struct Input {
    subscriber: usize,
    collector: Collector,
}

impl Input {
    pub fn new() -> Self {
        Input { subscriber: register_input_subscriber(), collector: Collector::default() }
    }

    /// Call exactly once per frame.
    pub fn poll(&mut self) -> FrameInput {
        repeat_all_miniquad_input(&mut self.collector, self.subscriber);
        std::mem::take(&mut self.collector.frame)
    }
}
