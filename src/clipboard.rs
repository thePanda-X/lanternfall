//! The system clipboard, for the code editor.
//!
//! Two things got in the way of copy and paste:
//! - macroquad's built-in UI (which the game doesn't use) copies *its* selection, always
//!   empty here, on every frame Ctrl+C or Ctrl+X is held. A key press lasts several frames,
//!   so it overwrote the editor's copy with nothing. We therefore write our copy on the
//!   first frame after those keys are released ([`flush`], called every frame), after its
//!   last overwrite.
//! - On Windows only one program can have the clipboard open at a time, and clipboard
//!   history (Win+V), clipboard managers and the program that just copied often hold it
//!   for a moment. miniquad tries once and gives up ("Failed to open clipboard"); we retry
//!   briefly (a few ms, so the game doesn't stutter), keep trying to write a copy on later
//!   frames, and remember our own last copy so copy and paste inside the game work even
//!   while another program keeps the clipboard busy.

// Unit tests use a stand-in clipboard (see editor.rs), so only `Clip` is used there.
#![cfg_attr(test, allow(dead_code))]

use macroquad::prelude::{KeyCode, is_key_down};
use std::sync::Mutex;

/// What a paste found.
pub enum Clip {
    Text(String),
    /// The clipboard holds no text (empty, or an image, files...).
    Empty,
    /// Another program kept the clipboard open; nothing newer than it was copied in the game.
    Busy,
}

struct State {
    /// A copy waiting for Ctrl+C / Ctrl+X to be released before it's written.
    pending: Option<String>,
    /// Frames left to retry writing `pending` while the clipboard is busy.
    retries: u32,
    /// Our last copy, with the clipboard's sequence number right after writing it. While
    /// the number is unchanged nobody else has copied since, so this is what it holds.
    last: Option<(String, u32)>,
}

static STATE: Mutex<State> = Mutex::new(State { pending: None, retries: 0, last: None });

/// How many frames (about half a second) a copy keeps trying to reach a busy clipboard.
const SET_RETRY_FRAMES: u32 = 30;

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Copy `text`. It reaches the system clipboard on the next [`flush`] that isn't during a
/// held Ctrl+C / Ctrl+X.
pub fn set(text: &str) {
    {
        let mut s = state();
        s.pending = Some(text.to_string());
        s.retries = SET_RETRY_FRAMES;
    }
    flush();
}

/// Whether macroquad's UI is overwriting the clipboard this frame (its exact condition).
fn macroquad_copying() -> bool {
    let ctrl = is_key_down(KeyCode::LeftControl) || is_key_down(KeyCode::RightControl);
    ctrl && (is_key_down(KeyCode::C) || is_key_down(KeyCode::X))
}

/// Write a pending copy once it's safe. Call every frame.
pub fn flush() {
    if macroquad_copying() {
        return;
    }
    let Some(text) = state().pending.take() else { return };
    let ok = sys::set(&text);
    let mut s = state();
    if !ok {
        if s.retries > 0 {
            // Busy: try again next frame (unless something newer was copied meanwhile).
            s.retries -= 1;
            if s.pending.is_none() {
                s.pending = Some(text);
            }
            return;
        }
        crate::log::info(&format!("clipboard: couldn't copy, {}", sys::busy_reason()));
    }
    // Even if the clipboard stayed busy, the text can still be pasted inside the game.
    s.last = Some((text, sys::sequence()));
}

pub fn get() -> Clip {
    if let Some(text) = state().pending.clone() {
        // Copied a moment ago and not written yet: that's the newest copy.
        return Clip::Text(text);
    }
    match sys::get() {
        Ok(Some(text)) => Clip::Text(text),
        Ok(None) => Clip::Empty,
        Err(()) => {
            let last = state().last.clone();
            match last {
                Some((text, seq)) if seq == sys::sequence() => Clip::Text(text),
                _ => {
                    crate::log::info(&format!("clipboard: couldn't paste, {}", sys::busy_reason()));
                    Clip::Busy
                }
            }
        }
    }
}

#[cfg(windows)]
mod sys {
    use std::ffi::c_void;
    use std::ptr;

    type Handle = *mut c_void;
    const CF_UNICODETEXT: u32 = 13;
    const GMEM_MOVEABLE: u32 = 0x0002;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    /// How long to keep trying to open a busy clipboard: TRIES x WAIT_MS. Short, as this blocks
    /// the frame: copies keep trying on later frames (see `flush`), and pastes fall back to
    /// the game's own last copy.
    const TRIES: u32 = 4;
    const WAIT_MS: u64 = 3;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn OpenClipboard(owner: Handle) -> i32;
        fn CloseClipboard() -> i32;
        fn EmptyClipboard() -> i32;
        fn GetClipboardData(format: u32) -> Handle;
        fn SetClipboardData(format: u32, mem: Handle) -> Handle;
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn GetClipboardSequenceNumber() -> u32;
        fn GetOpenClipboardWindow() -> Handle;
        fn GetWindowThreadProcessId(window: Handle, pid: *mut u32) -> u32;
        fn GetActiveWindow() -> Handle;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalAlloc(flags: u32, bytes: usize) -> Handle;
        fn GlobalLock(mem: Handle) -> *mut c_void;
        fn GlobalUnlock(mem: Handle) -> i32;
        fn GlobalFree(mem: Handle) -> Handle;
        fn GlobalSize(mem: Handle) -> usize;
        fn GetLastError() -> u32;
        fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
        fn QueryFullProcessImageNameW(process: Handle, flags: u32, name: *mut u16, size: *mut u32) -> i32;
        fn CloseHandle(h: Handle) -> i32;
    }

    /// Open (and on drop, close) the clipboard, retrying while another program has it.
    struct Open;

    impl Open {
        fn new() -> Option<Open> {
            // Owned by our window, so EmptyClipboard + SetClipboardData make us the owner.
            let owner = unsafe { GetActiveWindow() };
            for i in 0..TRIES {
                if unsafe { OpenClipboard(owner) } != 0 {
                    return Some(Open);
                }
                if i + 1 < TRIES {
                    std::thread::sleep(std::time::Duration::from_millis(WAIT_MS));
                }
            }
            None
        }
    }

    impl Drop for Open {
        fn drop(&mut self) {
            unsafe { CloseClipboard() };
        }
    }

    pub fn sequence() -> u32 {
        unsafe { GetClipboardSequenceNumber() }
    }

    /// Ok(None): no text on the clipboard. Err: it couldn't be opened.
    pub fn get() -> Result<Option<String>, ()> {
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) } == 0 {
            return Ok(None);
        }
        let _open = Open::new().ok_or(())?;
        unsafe {
            let data = GetClipboardData(CF_UNICODETEXT);
            if data.is_null() {
                return Ok(None);
            }
            let p = GlobalLock(data) as *const u16;
            if p.is_null() {
                return Ok(None);
            }
            // GlobalSize is in bytes; the text ends at the first NUL.
            let units = GlobalSize(data) / 2;
            let all = std::slice::from_raw_parts(p, units);
            let len = all.iter().position(|&c| c == 0).unwrap_or(units);
            let text = String::from_utf16_lossy(&all[..len]);
            GlobalUnlock(data);
            Ok(Some(text))
        }
    }

    pub fn set(text: &str) -> bool {
        let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
        let Some(_open) = Open::new() else { return false };
        unsafe {
            let mem = GlobalAlloc(GMEM_MOVEABLE, wide.len() * 2);
            if mem.is_null() {
                return false;
            }
            let p = GlobalLock(mem) as *mut u16;
            if p.is_null() {
                GlobalFree(mem);
                return false;
            }
            ptr::copy_nonoverlapping(wide.as_ptr(), p, wide.len());
            GlobalUnlock(mem);
            EmptyClipboard();
            if SetClipboardData(CF_UNICODETEXT, mem).is_null() {
                // Still ours to free: the clipboard didn't take it.
                GlobalFree(mem);
                return false;
            }
            true
        }
    }

    /// For the log: which program holds the clipboard, and the Windows error.
    pub fn busy_reason() -> String {
        let err = unsafe { GetLastError() };
        let holder = unsafe {
            let w = GetOpenClipboardWindow();
            let mut pid = 0u32;
            if !w.is_null() {
                GetWindowThreadProcessId(w, &mut pid);
            }
            process_name(pid)
        };
        format!("it was busy (held by {holder}, error {err})")
    }

    unsafe fn process_name(pid: u32) -> String {
        if pid == 0 {
            return "an unknown program".into();
        }
        if pid == std::process::id() {
            return "this game".into();
        }
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
            if h.is_null() {
                return format!("process {pid}");
            }
            let mut buf = [0u16; 512];
            let mut size = buf.len() as u32;
            let ok = QueryFullProcessImageNameW(h, 0, buf.as_mut_ptr(), &mut size);
            CloseHandle(h);
            if ok == 0 {
                return format!("process {pid}");
            }
            let path = String::from_utf16_lossy(&buf[..size as usize]);
            format!("{} (pid {pid})", path.rsplit('\\').next().unwrap_or(&path))
        }
    }
}

/// macOS: the general pasteboard. miniquad 0.4's `window::clipboard_get/set` are no-ops on
/// macOS (its `MacosClipboard` is a stub), so copy and paste did nothing there.
#[cfg(target_os = "macos")]
mod sys {
    use macroquad::miniquad::native::apple::apple_util::{nsstring_to_string, str_to_nsstring};
    use macroquad::miniquad::native::apple::frameworks::{BOOL, ObjcId, YES, class, msg_send, nil, sel, sel_impl};

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {
        static NSPasteboardTypeString: ObjcId;
    }

    fn pasteboard() -> ObjcId {
        unsafe { msg_send![class!(NSPasteboard), generalPasteboard] }
    }

    pub fn sequence() -> u32 {
        let count: isize = unsafe { msg_send![pasteboard(), changeCount] };
        count as u32
    }

    pub fn get() -> Result<Option<String>, ()> {
        let s: ObjcId = unsafe { msg_send![pasteboard(), stringForType: NSPasteboardTypeString] };
        if s == nil {
            return Ok(None);
        }
        Ok(Some(nsstring_to_string(s)).filter(|t| !t.is_empty()))
    }

    pub fn set(text: &str) -> bool {
        let pb = pasteboard();
        let s = str_to_nsstring(text);
        unsafe {
            let _: isize = msg_send![pb, clearContents];
            let ok: BOOL = msg_send![pb, setString: s forType: NSPasteboardTypeString];
            ok == YES
        }
    }

    pub fn busy_reason() -> String {
        "the pasteboard refused the text".into()
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
mod sys {
    pub fn sequence() -> u32 {
        0
    }

    pub fn get() -> Result<Option<String>, ()> {
        Ok(macroquad::miniquad::window::clipboard_get().filter(|t| !t.is_empty()))
    }

    pub fn set(text: &str) -> bool {
        macroquad::miniquad::window::clipboard_set(text);
        true
    }

    pub fn busy_reason() -> String {
        "unknown".into()
    }
}
