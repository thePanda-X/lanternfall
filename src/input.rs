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

/// On Windows, AltGr is reported as Ctrl+Alt. Treat that as "not a shortcut".
pub fn is_ctrl(m: KeyMods) -> bool {
    (m.ctrl && !m.alt) || m.logo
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
        if character.is_control() || is_ctrl(keymods) {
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
