//! Shared UI helpers: palette, text metrics, rich text layout, panels and buttons.
//! Everything here draws in screen space (native resolution).

use crate::highlight::{Tok, highlight_line};
use macroquad::prelude::*;

pub mod pal {
    use macroquad::prelude::Color;

    pub const BG: Color = Color::from_hex(0x0e1119);
    pub const PANEL: Color = Color::from_hex(0x171c29);
    pub const PANEL_LIGHT: Color = Color::from_hex(0x222a3d);
    pub const BORDER: Color = Color::from_hex(0x3a4560);
    pub const CODE_BG: Color = Color::from_hex(0x0b0e15);
    pub const CODE_LINE: Color = Color::from_hex(0x151a26);
    pub const SELECTION: Color = Color::from_hex(0x2c3d63);
    pub const TEXT: Color = Color::from_hex(0xe6e1cf);
    pub const DIM: Color = Color::from_hex(0x8a93a8);
    pub const FAINT: Color = Color::from_hex(0x4d566b);
    pub const ACCENT: Color = Color::from_hex(0xf2a93b);
    pub const ACCENT_DARK: Color = Color::from_hex(0x7a5418);
    pub const ERR: Color = Color::from_hex(0xf06b62);
    pub const OK: Color = Color::from_hex(0x8bd17c);
    pub const WARN: Color = Color::from_hex(0xe3c25b);
    pub const INLINE_CODE: Color = Color::from_hex(0xf0b97a);
    pub const STRONG: Color = Color::from_hex(0xfff0c2);
    pub const STORY: Color = Color::from_hex(0xb7c3dd);

    // Syntax colors
    pub const SYN_KEYWORD: Color = Color::from_hex(0xe5875a);
    pub const SYN_TYPE: Color = Color::from_hex(0x7dcfff);
    pub const SYN_STRING: Color = Color::from_hex(0xa6d189);
    pub const SYN_NUMBER: Color = Color::from_hex(0xef9f76);
    pub const SYN_COMMENT: Color = Color::from_hex(0x6b7394);
    pub const SYN_MACRO: Color = Color::from_hex(0xc6a0f6);
    pub const SYN_FUNC: Color = Color::from_hex(0x8aadf4);
    pub const SYN_LIFETIME: Color = Color::from_hex(0xf5bde6);
    pub const SYN_ATTR: Color = Color::from_hex(0x939ab7);
}

pub const UI_FONT: u16 = 20;
/// Pass as a text size to draw with the code editor's font at the player's chosen size
/// (Settings > Editor font). It's a marker, not a pixel size.
pub const CODE_FONT: u16 = u16::MAX;

/// The editor font: a loaded TTF (None = built-in font), its size, and its ascent/descent
/// as fractions of the size (for placing the baseline).
struct CodeFont {
    font: Option<Font>,
    size: u16,
    ascent: f32,
    descent: f32,
}

thread_local! {
    static CODE: std::cell::RefCell<CodeFont> =
        const { std::cell::RefCell::new(CodeFont { font: None, size: 20, ascent: 0.78, descent: 0.22 }) };
}

/// Use `font` (None = built-in) at `size` for everything drawn with `CODE_FONT`.
/// `ascent`/`descent` are the font's metrics as fractions of the em size.
pub fn set_code_font(font: Option<Font>, size: u16, metrics: Option<(f32, f32)>) {
    let (ascent, descent) = metrics.unwrap_or((0.78, 0.22));
    CODE.with(|c| *c.borrow_mut() = CodeFont { font, size, ascent, descent });
    // Called between frames (fonts::apply), so it's a safe moment to fill the glyph atlas.
    warm_glyphs();
}

/// Resolve a text size to (font, pixel size, ascent, descent).
fn resolve(size: u16) -> (Option<Font>, u16, f32, f32) {
    if size == CODE_FONT {
        CODE.with(|c| {
            let c = c.borrow();
            (c.font.clone(), c.size, c.ascent, c.descent)
        })
    } else {
        (None, size, 0.78, 0.22)
    }
}

// ----- UI scale ----------------------------------------------------------------------
//
// Screens are laid out in "UI pixels". At scale 1.5 a UI pixel is 1.5 screen pixels: the UI
// camera magnifies everything, `sw()`/`sh()` report the screen size in UI pixels and `mouse()`
// converts the cursor. Text is rasterized at the real on-screen size so it stays crisp.

static SCALE_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000); // 1.0

/// Current UI scale (1.0 = 100%).
pub fn scale() -> f32 {
    f32::from_bits(SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

/// The scale for a setting: 0 = automatic (by window height), otherwise a percentage.
pub fn scale_for(setting: u16) -> f32 {
    if setting == 0 {
        // 100% up to 900px tall, then grow in 25% steps so text stays readable on big screens.
        let s = (screen_height() / 720.0 * 4.0).floor() / 4.0;
        s.clamp(1.0, 2.0)
    } else {
        (setting as f32 / 100.0).clamp(0.75, 2.5)
    }
}

/// Apply the UI scale setting for this frame and switch to the UI camera.
pub fn begin_frame(setting: u16) {
    let s = scale_for(setting);
    // Never scale the layout below what fits: keep at least ~960x540 UI pixels.
    let fit = (screen_width() / 960.0).min(screen_height() / 540.0).max(0.5);
    let s = if s > 1.0 { s.min(fit.max(1.0)) } else { s };
    let old = SCALE_BITS.swap(s.to_bits(), std::sync::atomic::Ordering::Relaxed);
    if old != s.to_bits() || !WARMED.swap(true, std::sync::atomic::Ordering::Relaxed) {
        warm_glyphs();
    }
    ui_camera();
}

static WARMED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Rasterize the printable ASCII and Latin-1 glyphs (Spanish, Portuguese...) at every text size the screens use, now, at the start
/// of a frame. macroquad grows its glyph atlas when it fills up; doing that in the middle of a
/// frame (worse: while drawing into a render target) can leave text drawn as black boxes.
fn warm_glyphs() {
    let ascii: String = (32u8..127).chain(161u8..=255).map(char::from).collect();
    for size in [14u16, 16, 18, 20, 22, 24, 28, 32, 40, 72] {
        let (px, fs) = font_px(size);
        measure_text(&ascii, None, px, fs);
    }
    // The editor font (its own atlas) at its size.
    let (font, size, ..) = resolve(CODE_FONT);
    let (px, fs) = font_px(size);
    measure_text(&ascii, font.as_ref(), px, fs);
}

/// Screen width in UI pixels.
pub fn sw() -> f32 {
    screen_width() / scale()
}

/// Screen height in UI pixels.
pub fn sh() -> f32 {
    screen_height() / scale()
}

/// Mouse position in UI pixels.
pub fn mouse() -> (f32, f32) {
    let (x, y) = mouse_position();
    (x / scale(), y / scale())
}

/// Draw to the screen in UI pixels (use instead of `set_default_camera`).
pub fn ui_camera() {
    if (scale() - 1.0).abs() < 1e-4 {
        set_default_camera();
    } else {
        // y-down like the default camera (from_display_rect is y-flipped, for render targets).
        let (w, h) = (sw(), sh());
        set_camera(&Camera2D { target: vec2(w / 2.0, h / 2.0), zoom: vec2(2.0 / w, 2.0 / h), ..Default::default() });
    }
}

fn font_px(size: u16) -> (u16, f32) {
    let s = scale();
    let px = (size as f32 * s).round().max(1.0);
    (px as u16, size as f32 / px)
}

/// Measure text in UI pixels.
pub fn measure(s: &str, size: u16) -> f32 {
    let (font, size, ..) = resolve(size);
    let (px, fs) = font_px(size);
    measure_text(s, font.as_ref(), px, fs).width
}

/// Width of one character of a (monospaced) font.
pub fn char_w(size: u16) -> f32 {
    measure("MMMMMMMMMM", size) / 10.0
}

pub fn line_h(size: u16) -> f32 {
    let (font, px, ascent, descent) = resolve(size);
    if font.is_some() {
        // Room for the font's ascenders and descenders, with a little air.
        (px as f32 * (ascent + descent).max(1.0) * 1.12).round()
    } else {
        (px as f32 * 1.15).round()
    }
}

/// Draw text with `top` as the top of the line box (macroquad uses the baseline).
pub fn text_at(s: &str, x: f32, top: f32, size: u16, color: Color) {
    let lh = line_h(size);
    let (font, size, ascent, descent) = resolve(size);
    let (px, fs) = font_px(size);
    let snap = |v: f32| (v * scale()).round() / scale();
    // Center the font's ascent+descent in the line box.
    let baseline = if font.is_some() {
        top + (lh / 1.12 - size as f32 * (ascent + descent)).max(0.0) / 2.0 + size as f32 * ascent
    } else {
        top + size as f32 * 0.78
    };
    let params = TextParams { font: font.as_ref(), font_size: px, font_scale: fs, color, ..Default::default() };
    draw_text_ex(s, snap(x), snap(baseline), params);
}

pub fn text_centered(s: &str, cx: f32, top: f32, size: u16, color: Color) {
    let w = measure(s, size);
    text_at(s, cx - w / 2.0, top, size, color);
}

pub fn tok_color(t: Tok) -> Color {
    match t {
        Tok::Plain => pal::TEXT,
        Tok::Keyword => pal::SYN_KEYWORD,
        Tok::Type => pal::SYN_TYPE,
        Tok::Str => pal::SYN_STRING,
        Tok::Num => pal::SYN_NUMBER,
        Tok::Comment => pal::SYN_COMMENT,
        Tok::Macro => pal::SYN_MACRO,
        Tok::Func => pal::SYN_FUNC,
        Tok::Lifetime => pal::SYN_LIFETIME,
        Tok::Attr => pal::SYN_ATTR,
    }
}

/// A pixel-styled panel: flat fill, 2px border, notched corners.
pub fn panel(r: Rect, fill: Color, border: Color) {
    draw_rectangle(r.x, r.y, r.w, r.h, fill);
    draw_rectangle_lines(r.x, r.y, r.w, r.h, 2.0, border);
    // Notch the corners so it reads as "pixel art" rather than a plain box.
    for (cx, cy) in [(r.x, r.y), (r.x + r.w - 2.0, r.y), (r.x, r.y + r.h - 2.0), (r.x + r.w - 2.0, r.y + r.h - 2.0)] {
        draw_rectangle(cx, cy, 2.0, 2.0, pal::BG);
    }
}

pub fn mouse_in(r: Rect) -> bool {
    let (mx, my) = mouse();
    r.contains(vec2(mx, my))
}

/// Immediate-mode button. Returns true when clicked.
pub fn button(r: Rect, label: &str, enabled: bool, primary: bool) -> bool {
    let hover = enabled && mouse_in(r);
    let (fill, border, fg) = match (enabled, primary, hover) {
        (false, _, _) => (pal::PANEL, pal::FAINT, pal::FAINT),
        (true, true, false) => (pal::ACCENT_DARK, pal::ACCENT, pal::TEXT),
        (true, true, true) => (pal::ACCENT, pal::ACCENT, pal::BG),
        (true, false, false) => (pal::PANEL_LIGHT, pal::BORDER, pal::TEXT),
        (true, false, true) => (pal::BORDER, pal::DIM, pal::TEXT),
    };
    panel(r, fill, border);
    text_centered(label, r.x + r.w / 2.0, r.y + (r.h - line_h(UI_FONT)) / 2.0 + 1.0, UI_FONT, fg);
    hover && is_mouse_button_pressed(MouseButton::Left)
}

/// Convert common non-ASCII punctuation into ASCII so the pixel font can draw it.
pub fn sanitize(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\u{2014}' | '\u{2013}' => out.push_str("--"),
            '\u{2018}' | '\u{2019}' => out.push('\''),
            '\u{201C}' | '\u{201D}' => out.push('"'),
            '\u{2026}' => out.push_str("..."),
            '\u{2192}' => out.push_str("->"),
            '\u{00A0}' => out.push(' '),
            '\t' => out.push_str("    "),
            c => out.push(c),
        }
    }
    out
}

// ---------------------------------------------------------------------------
// Rich text: a tiny markdown subset used for lessons, tasks and the codex.
//   # Heading          -> accent colored heading
//   - bullet           -> wrapped with hanging indent
//   `inline code`      -> code colored
//   ```                -> fenced code block (syntax highlighted, not wrapped)
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct RichLine {
    pub segs: Vec<(String, Color)>,
    pub code: bool,
}

impl RichLine {
    fn blank() -> Self {
        RichLine { segs: vec![], code: false }
    }
}

pub fn layout_rich(src: &str, max_cols: usize, base: Color) -> Vec<RichLine> {
    let max_cols = max_cols.max(10);
    let mut out = Vec::new();
    let mut in_fence = false;
    let mut in_block_comment = false;
    for raw in src.lines() {
        let trimmed = raw.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            in_block_comment = false;
            continue;
        }
        if in_fence {
            let chars: Vec<char> = raw.chars().collect();
            let spans = highlight_line(&chars, &mut in_block_comment);
            // Per-character colors, so long lines can be soft-wrapped instead of clipped.
            let mut colored: Vec<(char, Color)> = chars.iter().map(|c| (*c, pal::TEXT)).collect();
            for (s, e, t) in spans {
                for c in colored.iter_mut().take(e).skip(s) {
                    c.1 = tok_color(t);
                }
            }
            let lead = chars.iter().take_while(|c| **c == ' ').count();
            let cont_indent = (lead + 4).min(max_cols / 2);
            let mut rest: &[(char, Color)] = &colored;
            let mut first = true;
            while !rest.is_empty() || first {
                let indent = if first { 0 } else { cont_indent };
                let room = max_cols.saturating_sub(indent).max(8);
                let take = if rest.len() <= room {
                    rest.len()
                } else {
                    // Break after the last space that fits, if there is a sensible one.
                    (indent.max(1)..room).rev().find(|&i| rest[i - 1].0 == ' ').filter(|&i| i > room / 3).unwrap_or(room)
                };
                let mut line: Vec<(char, Color)> = vec![(' ', pal::TEXT); indent];
                line.extend_from_slice(&rest[..take]);
                out.push(RichLine { segs: group_colors(&line), code: true });
                rest = &rest[take..];
                first = false;
            }
            continue;
        }
        if trimmed.is_empty() {
            out.push(RichLine::blank());
            continue;
        }
        if let Some(h) = trimmed.strip_prefix("# ") {
            // Headings are plain text: drop inline-code backticks rather than showing them.
            out.push(RichLine { segs: vec![(h.replace('`', "").to_uppercase(), pal::ACCENT)], code: false });
            continue;
        }
        let (indent, body) = if let Some(b) = trimmed.strip_prefix("- ") {
            (2usize, format!("* {b}"))
        } else {
            (0usize, trimmed.to_string())
        };
        for line in wrap_inline(&body, max_cols, indent, base) {
            out.push(line);
        }
    }
    out
}

/// Merge runs of same-colored characters into segments.
fn group_colors(chars: &[(char, Color)]) -> Vec<(String, Color)> {
    let mut segs: Vec<(String, Color)> = Vec::new();
    for &(c, col) in chars {
        match segs.last_mut() {
            Some((s, last)) if *last == col => s.push(c),
            _ => segs.push((c.to_string(), col)),
        }
    }
    segs
}

/// Word-wrap a paragraph with `inline code` support.
fn wrap_inline(text: &str, max_cols: usize, hang: usize, base: Color) -> Vec<RichLine> {
    // Colorize characters, dropping the backticks.
    let mut chars: Vec<(char, Color)> = Vec::new();
    let mut code = false;
    let mut strong = false;
    let src: Vec<char> = text.chars().collect();
    let mut i = 0;
    while i < src.len() {
        let c = src[i];
        if c == '`' {
            code = !code;
            i += 1;
            continue;
        }
        if !code && c == '*' && src.get(i + 1) == Some(&'*') {
            strong = !strong;
            i += 2;
            continue;
        }
        let color = if code {
            pal::INLINE_CODE
        } else if strong {
            pal::STRONG
        } else {
            base
        };
        chars.push((c, color));
        i += 1;
    }
    // Split into words (keeping colors).
    let mut words: Vec<Vec<(char, Color)>> = Vec::new();
    let mut cur = Vec::new();
    for &(c, col) in &chars {
        if c == ' ' {
            if !cur.is_empty() {
                words.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push((c, col));
        }
    }
    if !cur.is_empty() {
        words.push(cur);
    }

    let mut lines: Vec<Vec<(char, Color)>> = Vec::new();
    let mut line: Vec<(char, Color)> = Vec::new();
    for mut word in words {
        loop {
            let indent = if lines.is_empty() { 0 } else { hang };
            let room = max_cols.saturating_sub(indent);
            let needed = if line.is_empty() { word.len() } else { line.len() + 1 + word.len() };
            if needed <= room {
                if !line.is_empty() {
                    line.push((' ', base));
                }
                line.extend(word);
                break;
            }
            if line.is_empty() {
                // Word longer than a full line: hard split.
                let rest = word.split_off(room.max(1).min(word.len()));
                lines.push(word);
                word = rest;
                if word.is_empty() {
                    break;
                }
                continue;
            }
            lines.push(std::mem::take(&mut line));
        }
    }
    if !line.is_empty() {
        lines.push(line);
    }

    lines
        .into_iter()
        .enumerate()
        .map(|(i, l)| {
            let mut segs: Vec<(String, Color)> = Vec::new();
            if i > 0 && hang > 0 {
                segs.push((" ".repeat(hang), base));
            }
            for (c, col) in l {
                match segs.last_mut() {
                    Some((s, last)) if *last == col => s.push(c),
                    _ => segs.push((c.to_string(), col)),
                }
            }
            RichLine { segs, code: false }
        })
        .filter(|l| !l.segs.is_empty())
        .collect()
}

thread_local! {
    /// An outer clip (e.g. a scrolling list) that every inner `clip` stays inside.
    static CLIP_BOUND: std::cell::Cell<Option<Rect>> = const { std::cell::Cell::new(None) };
}

/// Clip everything drawn until `set_clip_bound(None)` to `r`, including nested `clip` calls
/// (which are intersected with it).
pub fn set_clip_bound(r: Option<Rect>) {
    CLIP_BOUND.with(|b| b.set(r));
    clip(None);
}

/// Clip drawing to a screen rectangle (None = only the outer bound, if any). GPU scissor.
pub fn clip(r: Option<Rect>) {
    let bound = CLIP_BOUND.with(|b| b.get());
    let r = match (r, bound) {
        (Some(a), Some(b)) => {
            let x0 = a.x.max(b.x);
            let y0 = a.y.max(b.y);
            let x1 = (a.x + a.w).min(b.x + b.w);
            let y1 = (a.y + a.h).min(b.y + b.h);
            Some(Rect::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)))
        }
        (a, b) => a.or(b),
    };
    let dpi = macroquad::miniquad::window::dpi_scale() * scale();
    let rect = r.map(|r| {
        let x0 = (r.x * dpi).floor().max(0.0);
        let y0 = (r.y * dpi).floor().max(0.0);
        let x1 = ((r.x + r.w) * dpi).ceil().max(x0);
        let y1 = ((r.y + r.h) * dpi).ceil().max(y0);
        (x0 as i32, y0 as i32, (x1 - x0) as i32, (y1 - y0) as i32)
    });
    unsafe {
        get_internal_gl().quad_gl.scissor(rect);
    }
}

/// Draw rich lines inside `area`, starting `scroll` pixels down. Returns content height.
pub fn draw_rich(lines: &[RichLine], area: Rect, scroll: f32, size: u16) -> f32 {
    let lh = line_h(size);
    let cw = char_w(size);
    let max_cols = ((area.w) / cw).floor() as usize;
    // Lines scrolled half out of view are cut at the area's edges, never drawn past them.
    clip(Some(Rect::new(area.x - 6.0, area.y, area.w + 12.0, area.h)));
    for (i, line) in lines.iter().enumerate() {
        let y = area.y + i as f32 * lh - scroll;
        if y + lh <= area.y || y >= area.y + area.h {
            continue;
        }
        if line.code {
            draw_rectangle(area.x - 6.0, y, area.w + 12.0, lh, pal::CODE_BG);
        }
        let mut col = 0usize;
        for (s, color) in &line.segs {
            if col >= max_cols {
                break;
            }
            let visible: String = s.chars().take(max_cols - col).collect();
            text_at(&visible, area.x + col as f32 * cw, y, size, *color);
            col += s.chars().count();
        }
    }
    clip(None);
    lines.len() as f32 * lh
}

/// Simple scrollbar indicator on the right edge of `area`.
pub fn draw_scrollbar(area: Rect, scroll: f32, content_h: f32) {
    if content_h <= area.h {
        return;
    }
    let frac = area.h / content_h;
    let bar_h = (area.h * frac).max(20.0);
    let max_scroll = content_h - area.h;
    let y = area.y + (area.h - bar_h) * (scroll / max_scroll).clamp(0.0, 1.0);
    draw_rectangle(area.x + area.w - 4.0, y, 3.0, bar_h, pal::BORDER);
}

/// Normalize mouse wheel deltas across platforms to "notches".
pub fn wheel_notches() -> f32 {
    let w = mouse_wheel().1;
    if w == 0.0 { 0.0 } else { w.signum() * (w.abs() / 120.0).max(1.0).min(5.0) }
}
