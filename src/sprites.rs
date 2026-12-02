//! Sprite drawing. Uses the PNG sheets from `assets/sprites` when present and falls back
//! to procedural placeholders drawn from primitives otherwise.
//! All sprites are drawn with their *feet* at `(x, y)` and scale `s` (1 = world pixels).

use crate::assets;
use macroquad::prelude::*;
use serde::Deserialize;

#[derive(Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum SpriteKind {
    Keeper,
    Crab,
    Villager,
    Fisher,
    Elder,
    Captain,
    Warden,
    Clerk,
    Gears,
    Boat,
    Sign,
    /// Wreckyard scrap salvager (goggles, apron).
    Salvager,
    /// Foundry blacksmith.
    Smith,
    /// Clockwork worker of the Hive.
    Automaton,
    /// The Static: the storm-creature of noise (floating, no facing).
    Static,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Dir {
    #[default]
    Down,
    Up,
    Left,
    Right,
}

impl Dir {
    pub fn vec(self) -> Vec2 {
        match self {
            Dir::Down => vec2(0.0, 1.0),
            Dir::Up => vec2(0.0, -1.0),
            Dir::Left => vec2(-1.0, 0.0),
            Dir::Right => vec2(1.0, 0.0),
        }
    }
}

pub struct SpriteParams {
    pub facing: Dir,
    pub moving: bool,
    pub t: f32,
    pub tint: Option<Color>,
    /// Machines: running or not. Boats: unused.
    pub active: bool,
    pub scale: f32,
}

impl Default for SpriteParams {
    fn default() -> Self {
        SpriteParams { facing: Dir::Down, moving: false, t: 0.0, tint: None, active: false, scale: 1.0 }
    }
}

const SKIN: Color = Color::from_hex(0xf1c7a0);
const SKIN_DARK: Color = Color::from_hex(0xc69472);
const OUTLINE: Color = Color::from_hex(0x1d1b26);
const EYE: Color = Color::from_hex(0x1d1b26);

/// Pixel-grid painter relative to a sprite's top-left corner.
struct Px {
    ox: f32,
    oy: f32,
    s: f32,
}

impl Px {
    fn r(&self, x: f32, y: f32, w: f32, h: f32, c: Color) {
        draw_rectangle(self.ox + x * self.s, self.oy + y * self.s, w * self.s, h * self.s, c);
    }
}

pub fn shadow(x: f32, y: f32, w: f32, s: f32) {
    draw_ellipse(x, y, w * 0.5 * s, 1.6 * s, 0.0, Color::new(0.0, 0.0, 0.0, 0.28));
}

fn darker(c: Color, f: f32) -> Color {
    Color::new(c.r * f, c.g * f, c.b * f, c.a)
}

pub fn parse_hex(s: &str) -> Option<Color> {
    let s = s.trim_start_matches('#');
    u32::from_str_radix(s, 16).ok().map(Color::from_hex)
}

impl SpriteKind {
    /// File stem of this sprite's sheet in `assets/sprites`.
    pub fn asset_name(self) -> &'static str {
        match self {
            SpriteKind::Keeper => "keeper",
            SpriteKind::Crab => "crab",
            SpriteKind::Villager => "villager",
            SpriteKind::Fisher => "fisher",
            SpriteKind::Elder => "elder",
            SpriteKind::Captain => "captain",
            SpriteKind::Warden => "warden",
            SpriteKind::Clerk => "clerk",
            SpriteKind::Gears => "gears",
            SpriteKind::Boat => "boat",
            SpriteKind::Sign => "sign",
            SpriteKind::Salvager => "salvager",
            SpriteKind::Smith => "smith",
            SpriteKind::Automaton => "automaton",
            SpriteKind::Static => "static",
        }
    }

    /// Voice used when an NPC with this sprite speaks (see assets/audio/voice_*).
    pub fn default_voice(self) -> Option<&'static str> {
        Some(match self {
            SpriteKind::Keeper => "keeper",
            SpriteKind::Crab => "ferrous",
            SpriteKind::Villager => "villager",
            SpriteKind::Fisher => "fisher",
            SpriteKind::Elder => "elder",
            SpriteKind::Captain => "captain",
            SpriteKind::Warden => "warden",
            SpriteKind::Clerk => "clerk",
            SpriteKind::Gears => "gears",
            SpriteKind::Salvager => "salvager",
            SpriteKind::Smith => "smith",
            SpriteKind::Automaton => "automaton",
            SpriteKind::Static => "static",
            SpriteKind::Boat | SpriteKind::Sign => return None,
        })
    }

    fn is_walker(self) -> bool {
        !matches!(self, SpriteKind::Gears | SpriteKind::Boat | SpriteKind::Sign | SpriteKind::Static)
    }

    /// Width of the ground shadow drawn under the sprite (None = no shadow, e.g. boats).
    fn shadow_width(self) -> Option<f32> {
        match self {
            SpriteKind::Boat => None,
            SpriteKind::Static => Some(8.0),
            SpriteKind::Crab => Some(13.0),
            SpriteKind::Gears => Some(20.0),
            SpriteKind::Sign => Some(10.0),
            SpriteKind::Captain | SpriteKind::Warden | SpriteKind::Fisher | SpriteKind::Elder => Some(12.0),
            _ => Some(10.0),
        }
    }
}

/// How far above the feet the sprite's top is (for placing bubbles over heads).
pub fn height(kind: SpriteKind) -> f32 {
    if let Some(s) = assets::get().sprite(kind.asset_name()) {
        return s.height;
    }
    match kind {
        SpriteKind::Warden => 20.0,
        SpriteKind::Crab => 12.0,
        SpriteKind::Boat => 20.0,
        _ => 17.0,
    }
}

/// Size in world pixels of a sprite's frame, if it has a loaded sheet.
pub fn frame_size(kind: SpriteKind) -> Option<Vec2> {
    assets::get().sprite(kind.asset_name()).map(|s| s.frame)
}

/// Pick the (col, row) of a sheet for the current state. See art/STYLE.md for layouts.
fn frame_for(kind: SpriteKind, sheet: &assets::Sheet, x: f32, p: &SpriteParams) -> (u32, u32) {
    if kind.is_walker() {
        let row = match p.facing {
            Dir::Down => 0,
            Dir::Up => 1,
            Dir::Left => 2,
            Dir::Right => 3,
        };
        let col = if p.moving {
            [1, 0, 2, 0][((p.t * 8.0) as usize) % 4]
        } else {
            // Blink for a moment every few seconds; offset per character so they don't sync.
            let phase = (p.t + x * 0.37).rem_euclid(4.2);
            if phase < 0.14 && sheet.cols > 3 { 3 } else { 0 }
        };
        return (col, row);
    }
    match kind {
        SpriteKind::Gears if p.active => (1 + ((p.t * 8.0) as u32) % (sheet.cols - 1).max(1), 0),
        SpriteKind::Gears => (0, 0),
        SpriteKind::Boat => (((p.t * 3.0) as u32) % sheet.cols, 0),
        SpriteKind::Static => (((p.t * 10.0) as u32) % sheet.cols, 0),
        _ => (0, 0),
    }
}

pub fn draw_sprite(kind: SpriteKind, x: f32, y: f32, p: &SpriteParams) {
    let a = assets::get();
    if let Some(sheet) = a.sprite(kind.asset_name()) {
        let s = p.scale;
        if let Some(w) = kind.shadow_width() {
            shadow(x, y, w, s);
        }
        let (col, row) = frame_for(kind, sheet, x, p);
        let bob = if kind == SpriteKind::Boat { ((p.t * 1.7).sin()).round() * s } else { 0.0 };
        sheet.draw(col, row, x, y + bob, s, p.tint);
        return;
    }
    match kind {
        SpriteKind::Keeper => person(x, y, p, Style {
            shirt: Color::from_hex(0x3f6fb5),
            pants: Color::from_hex(0x3b3a4a),
            hair: Color::from_hex(0x5a3a22),
            hat: None,
            robe: false,
            beard: None,
            glasses: false,
            scarf: Some(Color::from_hex(0xf2a93b)),
            tall: 0.0,
        }),
        SpriteKind::Villager => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x8a5ca8)),
            pants: Color::from_hex(0x4a3b2f),
            hair: Color::from_hex(0x2e2018),
            hat: None,
            robe: false,
            beard: None,
            glasses: false,
            scarf: None,
            tall: 0.0,
        }),
        SpriteKind::Fisher => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0xd6b13c)),
            pants: Color::from_hex(0x3c4a5c),
            hair: Color::from_hex(0xbfbfbf),
            hat: Some(Color::from_hex(0xd6b13c)),
            robe: false,
            beard: Some(Color::from_hex(0xd9d9d9)),
            glasses: false,
            scarf: None,
            tall: 0.0,
        }),
        SpriteKind::Elder => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x5f8f6a)),
            pants: Color::from_hex(0x3b3a4a),
            hair: Color::from_hex(0xe8e8e8),
            hat: None,
            robe: true,
            beard: None,
            glasses: true,
            scarf: None,
            tall: 0.0,
        }),
        SpriteKind::Captain => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x2b3f73)),
            pants: Color::from_hex(0x22253a),
            hair: Color::from_hex(0x8b4a2b),
            hat: Some(Color::from_hex(0x1c2340)),
            robe: false,
            beard: Some(Color::from_hex(0x8b4a2b)),
            glasses: false,
            scarf: None,
            tall: 1.0,
        }),
        SpriteKind::Warden => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x4b2d63)),
            pants: Color::from_hex(0x2a1a38),
            hair: Color::from_hex(0xf0f0f0),
            hat: Some(Color::from_hex(0x24172f)),
            robe: true,
            beard: None,
            glasses: false,
            scarf: Some(Color::from_hex(0xe0b84a)),
            tall: 3.0,
        }),
        SpriteKind::Clerk => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x3f7d6a)),
            pants: Color::from_hex(0x2f3340),
            hair: Color::from_hex(0x2b2b2b),
            hat: None,
            robe: false,
            beard: None,
            glasses: true,
            scarf: None,
            tall: 0.0,
        }),
        SpriteKind::Salvager => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x8a5a32)),
            pants: Color::from_hex(0x3b3a4a),
            hair: Color::from_hex(0x2e2018),
            hat: None,
            robe: false,
            beard: None,
            glasses: true,
            scarf: Some(Color::from_hex(0xc9653f)),
            tall: 0.0,
        }),
        SpriteKind::Smith => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0x5b5f73)),
            pants: Color::from_hex(0x3e2a1e),
            hair: Color::from_hex(0x1d1b26),
            hat: None,
            robe: false,
            beard: Some(Color::from_hex(0x3e2a1e)),
            glasses: false,
            scarf: None,
            tall: 1.0,
        }),
        SpriteKind::Automaton => person(x, y, p, Style {
            shirt: p.tint.unwrap_or(Color::from_hex(0xa0742a)),
            pants: Color::from_hex(0x6b4a1a),
            hair: Color::from_hex(0xd9a441),
            hat: Some(Color::from_hex(0xa0742a)),
            robe: false,
            beard: None,
            glasses: false,
            scarf: None,
            tall: 0.0,
        }),
        SpriteKind::Static => {
            // A flickering knot of noise.
            for i in 0..14 {
                let a = p.t * 7.0 + i as f32 * 1.7;
                let r = 4.0 + ((p.t * 13.0 + i as f32).sin() * 3.0).abs();
                let c = if i % 3 == 0 { Color::from_hex(0xb99bd0) } else { Color::from_hex(0x45405a) };
                draw_rectangle((x + a.cos() * r).round(), (y - 10.0 + a.sin() * r).round(), 2.0 * p.scale, 2.0 * p.scale, c);
            }
        }
        SpriteKind::Crab => crab(x, y, p),
        SpriteKind::Gears => gears(x, y, p),
        SpriteKind::Boat => boat(x, y, p),
        SpriteKind::Sign => sign(x, y, p),
    }
}

struct Style {
    shirt: Color,
    pants: Color,
    hair: Color,
    hat: Option<Color>,
    robe: bool,
    beard: Option<Color>,
    glasses: bool,
    scarf: Option<Color>,
    tall: f32,
}

fn person(x: f32, y: f32, p: &SpriteParams, st: Style) {
    let s = p.scale;
    shadow(x, y, 10.0, s);
    let step = if p.moving { ((p.t * 8.0) as i32) % 2 } else { 0 };
    let bob = if p.moving && step == 1 { -1.0 } else { 0.0 };
    let h = 16.0 + st.tall;
    let px = Px { ox: x - 5.0 * s, oy: y - h * s + bob * s, s };
    let t = st.tall;

    // Legs / robe hem.
    if st.robe {
        px.r(1.0, 11.0 + t, 8.0, 5.0 - bob, st.shirt);
        px.r(1.0, 15.0 + t - bob, 8.0, 1.0, darker(st.shirt, 0.7));
    } else {
        let (l, r) = if step == 1 { (2.0, 3.0) } else { (3.0, 2.0) };
        let (l, r) = if p.moving { (l, r) } else { (3.0, 3.0) };
        px.r(2.0, 12.0 + t, 2.0, l + 1.0 - bob, st.pants);
        px.r(6.0, 12.0 + t, 2.0, r + 1.0 - bob, st.pants);
    }
    // Body.
    px.r(1.0, 7.0, 8.0, 6.0 + t, st.shirt);
    px.r(1.0, 12.0 + t, 8.0, 1.0, darker(st.shirt, 0.7));
    // Arms.
    let arm_swing: f32 = if p.moving { if step == 1 { 1.0 } else { -1.0 } } else { 0.0 };
    match p.facing {
        Dir::Left | Dir::Right => {
            px.r(4.0, 8.0 + arm_swing.max(0.0), 2.0, 4.0, darker(st.shirt, 0.8));
            px.r(4.0, 12.0 + arm_swing.max(0.0), 2.0, 1.0, SKIN);
        }
        _ => {
            px.r(0.0, 8.0 + arm_swing.max(0.0), 1.0, 4.0, darker(st.shirt, 0.8));
            px.r(9.0, 8.0 + (-arm_swing).max(0.0), 1.0, 4.0, darker(st.shirt, 0.8));
            px.r(0.0, 12.0 + arm_swing.max(0.0), 1.0, 1.0, SKIN);
            px.r(9.0, 12.0 + (-arm_swing).max(0.0), 1.0, 1.0, SKIN);
        }
    }
    if let Some(sc) = st.scarf {
        px.r(2.0, 7.0, 6.0, 1.0, sc);
        if st.tall > 0.0 {
            // Warden's chain of office.
            px.r(4.0, 8.0, 2.0, 2.0, sc);
        }
    }
    // Head.
    px.r(2.0, 1.0, 6.0, 6.0, SKIN);
    px.r(2.0, 6.0, 6.0, 1.0, SKIN_DARK);
    // Hair.
    match p.facing {
        Dir::Up => px.r(2.0, 0.0, 6.0, 5.0, st.hair),
        Dir::Left => {
            px.r(2.0, 0.0, 6.0, 2.0, st.hair);
            px.r(6.0, 2.0, 2.0, 3.0, st.hair);
        }
        Dir::Right => {
            px.r(2.0, 0.0, 6.0, 2.0, st.hair);
            px.r(2.0, 2.0, 2.0, 3.0, st.hair);
        }
        Dir::Down => {
            px.r(2.0, 0.0, 6.0, 2.0, st.hair);
            px.r(2.0, 2.0, 1.0, 2.0, st.hair);
            px.r(7.0, 2.0, 1.0, 2.0, st.hair);
        }
    }
    // Face.
    match p.facing {
        Dir::Down => {
            px.r(3.0, 3.0, 1.0, 2.0, EYE);
            px.r(6.0, 3.0, 1.0, 2.0, EYE);
            if st.glasses {
                px.r(2.0, 3.0, 6.0, 1.0, Color::from_hex(0x9fb4c7));
            }
        }
        Dir::Left => px.r(3.0, 3.0, 1.0, 2.0, EYE),
        Dir::Right => px.r(6.0, 3.0, 1.0, 2.0, EYE),
        Dir::Up => {}
    }
    if let Some(b) = st.beard {
        if p.facing != Dir::Up {
            px.r(2.0, 5.0, 6.0, 2.0, b);
        }
    }
    if let Some(hat) = st.hat {
        px.r(1.0, 0.0, 8.0, 1.0, hat);
        px.r(2.0, -2.0, 6.0, 2.0, hat);
        if st.tall > 2.0 {
            px.r(3.0, -4.0, 4.0, 2.0, hat);
        }
    }
}

fn crab(x: f32, y: f32, p: &SpriteParams) {
    let s = p.scale;
    shadow(x, y, 14.0, s);
    let bob = if p.moving { ((p.t * 14.0).sin() * 0.8).round() } else { ((p.t * 2.0).sin() * 0.5).round() };
    let px = Px { ox: x - 7.0 * s, oy: y - 11.0 * s + bob * s, s };
    let shell = Color::from_hex(0xb5562a);
    let light = Color::from_hex(0xde7b45);
    let dark = Color::from_hex(0x7a3415);
    let brass = Color::from_hex(0xe0b84a);
    let leg_phase = if p.moving { ((p.t * 12.0) as i32 % 2) as f32 } else { 0.0 };
    // Legs.
    for i in 0..3 {
        let fx = i as f32 * 2.0;
        px.r(1.0 + fx * 0.5, 8.0 + (i as f32 + leg_phase) % 2.0, 1.0, 3.0 - (i as f32 + leg_phase) % 2.0, dark);
        px.r(12.0 - fx * 0.5, 8.0 + (i as f32 + 1.0 - leg_phase).rem_euclid(2.0), 1.0, 3.0 - (i as f32 + 1.0 - leg_phase).rem_euclid(2.0), dark);
    }
    // Body.
    px.r(2.0, 4.0, 10.0, 5.0, shell);
    px.r(3.0, 3.0, 8.0, 1.0, shell);
    px.r(3.0, 4.0, 8.0, 1.0, light);
    px.r(2.0, 8.0, 10.0, 1.0, dark);
    // Rivets + brass gear on the back.
    px.r(4.0, 6.0, 1.0, 1.0, brass);
    px.r(9.0, 6.0, 1.0, 1.0, brass);
    // Claws: left small, right big (rusted shut, so they stay closed).
    px.r(0.0, 4.0, 2.0, 3.0, shell);
    px.r(0.0, 3.0, 1.0, 1.0, light);
    px.r(12.0, 2.0, 3.0, 4.0, shell);
    px.r(13.0, 1.0, 2.0, 1.0, light);
    px.r(12.0, 5.0, 3.0, 1.0, dark);
    // Eye stalks.
    px.r(5.0, 1.0, 1.0, 2.0, dark);
    px.r(8.0, 1.0, 1.0, 2.0, dark);
    px.r(4.0, -1.0, 2.0, 2.0, WHITE);
    px.r(8.0, -1.0, 2.0, 2.0, WHITE);
    let look = match p.facing {
        Dir::Left => 0.0,
        Dir::Right => 1.0,
        _ => 0.5,
    };
    let look_y: f32 = if p.facing == Dir::Up { -1.0 } else { 0.0 };
    px.r(4.0 + look, -0.5 + look_y.max(-0.5), 1.0, 1.0, OUTLINE);
    px.r(8.0 + look, -0.5 + look_y.max(-0.5), 1.0, 1.0, OUTLINE);
}

fn gear_shape(cx: f32, cy: f32, r: f32, angle: f32, color: Color, hub: Color) {
    for i in 0..8 {
        let a = angle + i as f32 * std::f32::consts::TAU / 8.0;
        draw_circle(cx + a.cos() * r, cy + a.sin() * r, r * 0.32, color);
    }
    draw_circle(cx, cy, r * 0.9, color);
    draw_circle(cx, cy, r * 0.35, hub);
}

fn gears(x: f32, y: f32, p: &SpriteParams) {
    let s = p.scale;
    shadow(x, y, 16.0, s);
    let px = Px { ox: x - 8.0 * s, oy: y - 16.0 * s, s };
    let iron = Color::from_hex(0x4d4f5c);
    let iron_light = Color::from_hex(0x6e7182);
    let rust = Color::from_hex(0x9c4a24);
    let brass = Color::from_hex(0xd9a441);
    px.r(1.0, 8.0, 14.0, 8.0, iron);
    px.r(1.0, 8.0, 14.0, 1.0, iron_light);
    px.r(2.0, 10.0, 1.0, 1.0, iron_light);
    px.r(13.0, 10.0, 1.0, 1.0, iron_light);
    px.r(2.0, 14.0, 1.0, 1.0, iron_light);
    px.r(13.0, 14.0, 1.0, 1.0, iron_light);
    // Lever.
    let lever = if p.active { -2.0 } else { 2.0 };
    draw_line(x + 5.0 * s, y - 9.0 * s, x + (5.0 + lever) * s, y - 14.0 * s, 1.0 * s, iron_light);
    let angle = if p.active { p.t * 2.5 } else { 0.0 };
    let c = if p.active { brass } else { rust };
    gear_shape(x - 2.0 * s, y - 10.0 * s, 4.0 * s, angle, c, iron);
    gear_shape(x + 3.5 * s, y - 6.0 * s, 2.6 * s, -angle * 1.5 + 0.3, c, iron);
}

fn boat(x: f32, y: f32, p: &SpriteParams) {
    let s = p.scale;
    let bob = ((p.t * 1.7).sin() * 1.0).round();
    let px = Px { ox: x - 11.0 * s, oy: y - 20.0 * s + bob * s, s };
    let wood = Color::from_hex(0x8a5a32);
    let wood_dark = Color::from_hex(0x5e3a1e);
    let sail = Color::from_hex(0xefe6d2);
    px.r(0.0, 13.0, 22.0, 3.0, wood);
    px.r(2.0, 16.0, 18.0, 2.0, wood_dark);
    px.r(0.0, 13.0, 22.0, 1.0, Color::from_hex(0xb27a48));
    px.r(10.0, 0.0, 1.0, 13.0, wood_dark);
    draw_triangle(
        vec2(px.ox + 11.0 * s, px.oy + 1.0 * s),
        vec2(px.ox + 11.0 * s, px.oy + 11.0 * s),
        vec2(px.ox + 19.0 * s, px.oy + 11.0 * s),
        sail,
    );
    draw_triangle(
        vec2(px.ox + 10.0 * s, px.oy + 3.0 * s),
        vec2(px.ox + 10.0 * s, px.oy + 11.0 * s),
        vec2(px.ox + 4.0 * s, px.oy + 11.0 * s),
        darker(sail, 0.9),
    );
    // Little lantern on the bow.
    px.r(19.0, 11.0, 2.0, 2.0, Color::from_hex(0xf2a93b));
}

fn sign(x: f32, y: f32, p: &SpriteParams) {
    let s = p.scale;
    shadow(x, y, 10.0, s);
    let px = Px { ox: x - 6.0 * s, oy: y - 13.0 * s, s };
    let wood = Color::from_hex(0x9c6b3e);
    px.r(5.0, 6.0, 2.0, 7.0, Color::from_hex(0x6e4a2a));
    px.r(0.0, 1.0, 12.0, 6.0, wood);
    px.r(0.0, 1.0, 12.0, 1.0, Color::from_hex(0xbf8a55));
    px.r(2.0, 3.0, 8.0, 1.0, Color::from_hex(0x5a3a1e));
    px.r(2.0, 5.0, 6.0, 1.0, Color::from_hex(0x5a3a1e));
}

/// The "!" speech bubble shown above NPCs with work for the player.
pub fn alert_bubble(x: f32, y: f32, t: f32) {
    let bob = ((t * 4.0).sin() * 1.0).round();
    if let Some(sheet) = assets::get().sprite("alert") {
        sheet.draw(0, 0, x, y + bob, 1.0, None);
        return;
    }
    let bx = (x - 3.0).round();
    let by = (y - 10.0 + bob).round();
    draw_rectangle(bx, by, 7.0, 9.0, OUTLINE);
    draw_rectangle(bx + 1.0, by + 1.0, 5.0, 7.0, Color::from_hex(0xfff4d6));
    draw_rectangle(bx + 3.0, by + 2.0, 1.0, 3.0, Color::from_hex(0xe0702e));
    draw_rectangle(bx + 3.0, by + 6.0, 1.0, 1.0, Color::from_hex(0xe0702e));
    draw_rectangle(bx + 2.0, by + 9.0, 3.0, 1.0, OUTLINE);
}
