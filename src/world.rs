//! Tile maps: parsing ASCII maps, collision, and procedural tile rendering.
//!
//! Map legend:
//!   `~` water        `.` sand        `,` grass       `:` dirt path
//!   `_` stone floor  `#` rock        `T` tree        `o` bush
//!   `*` flowers      `=` dock        `H` house wall  `^` roof
//!   `W` shipwreck    `L` beacon      `1`-`9` gate (broken bridge until its challenge is solved)

use crate::assets::{self, Atlas};
use macroquad::prelude::*;

pub const TILE: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Water,
    Sand,
    Grass,
    Path,
    Stone,
    Rock,
    Tree,
    Bush,
    Flowers,
    Dock,
    Wall,
    Roof,
    Wreck,
    Beacon,
    Gate(u8),
}

impl Tile {
    pub fn from_char(c: char) -> Tile {
        match c {
            '.' => Tile::Sand,
            ',' => Tile::Grass,
            ':' => Tile::Path,
            '_' => Tile::Stone,
            '#' => Tile::Rock,
            'T' => Tile::Tree,
            'o' => Tile::Bush,
            '*' => Tile::Flowers,
            '=' => Tile::Dock,
            'H' => Tile::Wall,
            '^' => Tile::Roof,
            'W' => Tile::Wreck,
            'L' => Tile::Beacon,
            d @ '1'..='9' => Tile::Gate(d as u8 - b'0'),
            _ => Tile::Water,
        }
    }

    fn is_land(self) -> bool {
        !matches!(self, Tile::Water | Tile::Dock | Tile::Gate(_))
    }
}

pub struct Map {
    pub w: i32,
    pub h: i32,
    tiles: Vec<Tile>,
}

impl Map {
    pub fn parse(src: &str) -> Map {
        let rows: Vec<&str> = src.lines().map(|l| l.trim_end()).filter(|l| !l.trim().is_empty()).collect();
        let w = rows.iter().map(|r| r.chars().count()).max().unwrap_or(1) as i32;
        let h = rows.len().max(1) as i32;
        let mut tiles = vec![Tile::Water; (w * h) as usize];
        for (y, row) in rows.iter().enumerate() {
            for (x, c) in row.chars().enumerate() {
                tiles[y * w as usize + x] = Tile::from_char(c);
            }
        }
        Map { w, h, tiles }
    }

    pub fn get(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            Tile::Water
        } else {
            self.tiles[(y * self.w + x) as usize]
        }
    }

    pub fn solid(&self, x: i32, y: i32, gate_open: &dyn Fn(u8) -> bool) -> bool {
        match self.get(x, y) {
            Tile::Water | Tile::Rock | Tile::Tree | Tile::Bush | Tile::Wall | Tile::Roof | Tile::Wreck | Tile::Beacon => true,
            Tile::Gate(g) => !gate_open(g),
            _ => false,
        }
    }

    pub fn find(&self, tile: Tile) -> Option<(i32, i32)> {
        (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).find(|&(x, y)| self.get(x, y) == tile)
    }

    pub fn pixel_size(&self) -> Vec2 {
        vec2(self.w as f32 * TILE, self.h as f32 * TILE)
    }
}

/// Deterministic per-tile hash for decoration placement.
fn hash(x: i32, y: i32, salt: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(374_761_393) ^ (y as u32).wrapping_mul(668_265_263) ^ salt.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

mod c {
    use macroquad::prelude::Color;
    pub const WATER: Color = Color::from_hex(0x2a5d8a);
    pub const WATER_DEEP: Color = Color::from_hex(0x234f78);
    pub const WATER_HI: Color = Color::from_hex(0x5590c2);
    pub const FOAM: Color = Color::from_hex(0xcfe6f2);
    pub const SAND: Color = Color::from_hex(0xe3c98f);
    pub const SAND_DOT: Color = Color::from_hex(0xccb077);
    pub const GRASS: Color = Color::from_hex(0x6aa84f);
    pub const GRASS_DOT: Color = Color::from_hex(0x568f3e);
    pub const GRASS_HI: Color = Color::from_hex(0x82bd62);
    pub const PATH: Color = Color::from_hex(0xbf9b6a);
    pub const PATH_DOT: Color = Color::from_hex(0xa58353);
    pub const STONE: Color = Color::from_hex(0x9a958a);
    pub const STONE_LINE: Color = Color::from_hex(0x7d786e);
    pub const ROCK: Color = Color::from_hex(0x7d7d86);
    pub const ROCK_HI: Color = Color::from_hex(0x9d9da8);
    pub const ROCK_LO: Color = Color::from_hex(0x55555e);
    pub const TRUNK: Color = Color::from_hex(0x6b4528);
    pub const LEAF: Color = Color::from_hex(0x3c7a3a);
    pub const LEAF_HI: Color = Color::from_hex(0x58a04c);
    pub const LEAF_LO: Color = Color::from_hex(0x2d5e2c);
    pub const PLANK: Color = Color::from_hex(0x9c6b3e);
    pub const PLANK_LINE: Color = Color::from_hex(0x6e4a2a);
    pub const WALL: Color = Color::from_hex(0xc29a6b);
    pub const WALL_LINE: Color = Color::from_hex(0x9a7550);
    pub const ROOF: Color = Color::from_hex(0xa8453c);
    pub const ROOF_LINE: Color = Color::from_hex(0x7f3029);
    pub const WRECK: Color = Color::from_hex(0x5b4030);
    pub const WRECK_HI: Color = Color::from_hex(0x7a5a42);
    pub const WINDOW: Color = Color::from_hex(0x2a3550);
    pub const WINDOW_LIT: Color = Color::from_hex(0xf2c46b);
}

fn r(x: f32, y: f32, w: f32, h: f32, col: Color) {
    draw_rectangle(x, y, w, h, col);
}

fn tile_range(view: Rect) -> (std::ops::Range<i32>, std::ops::Range<i32>) {
    let x0 = (view.x / TILE).floor() as i32 - 2;
    let y0 = (view.y / TILE).floor() as i32 - 1;
    let x1 = ((view.x + view.w) / TILE).ceil() as i32 + 2;
    let y1 = ((view.y + view.h) / TILE).ceil() as i32 + 3;
    (x0..x1, y0..y1)
}

/// Draw the ground layer of all tiles intersecting `view` (world pixels).
/// Tall things (trees, bushes, roofs) are drawn separately, y-sorted with characters:
/// see `tall_tiles` / `draw_tall`.
pub fn draw_map(map: &Map, view: Rect, t: f32, gate_open: &dyn Fn(u8) -> bool) {
    let a = assets::get();
    let atlases = a.ground.as_ref().zip(a.props.as_ref());
    let (xs, ys) = tile_range(view);
    for ty in ys {
        for tx in xs.clone() {
            match atlases {
                Some((g, p)) => draw_ground_tex(g, p, map, tx, ty, t, gate_open),
                None => draw_ground(map, tx, ty, t, gate_open),
            }
        }
    }
}

/// Tiles in view that stick up and must be y-sorted with characters, with their sort key
/// (the y of the tile's bottom edge).
pub fn tall_tiles(map: &Map, view: Rect) -> Vec<(f32, i32, i32)> {
    let (xs, ys) = tile_range(view);
    let mut out = Vec::new();
    for ty in ys {
        for tx in xs.clone() {
            if matches!(map.get(tx, ty), Tile::Tree | Tile::Bush | Tile::Roof) {
                out.push((ty as f32 * TILE + TILE, tx, ty));
            }
        }
    }
    out
}

/// Deterministic variant pick: variant 0 is the most common.
fn variant(tx: i32, ty: i32, salt: u32, n: u32) -> u32 {
    let h = hash(tx, ty, salt) % 100;
    match n {
        3 => if h < 62 { 0 } else if h < 86 { 1 } else { 2 },
        2 => if h < 70 { 0 } else { 1 },
        _ => h % n.max(1),
    }
}

/// What a tile that has something standing on it (tree, rock, roof...) sits on: the most
/// common open ground among its neighbors (grass if it's a tie or there's none).
fn base_ground(map: &Map, tx: i32, ty: i32) -> Tile {
    let mut counts = [0u8; 4]; // grass, sand, path, stone
    for dy in -1..=1 {
        for dx in -1..=1 {
            match map.get(tx + dx, ty + dy) {
                Tile::Grass | Tile::Flowers => counts[0] += 1,
                Tile::Sand | Tile::Wreck => counts[1] += 1,
                Tile::Path => counts[2] += 1,
                Tile::Stone => counts[3] += 1,
                _ => {}
            }
        }
    }
    let best = (0..4).max_by_key(|&i| (counts[i], i == 0)).unwrap_or(0);
    [Tile::Grass, Tile::Sand, Tile::Path, Tile::Stone][best]
}

/// The ground a tile shows: itself for open ground, its surroundings for things standing on it.
fn ground_of(map: &Map, tx: i32, ty: i32) -> Tile {
    match map.get(tx, ty) {
        Tile::Tree | Tile::Bush | Tile::Rock | Tile::Beacon | Tile::Roof | Tile::Wall => base_ground(map, tx, ty),
        t => t,
    }
}

fn grassy(map: &Map, tx: i32, ty: i32) -> bool {
    matches!(ground_of(map, tx, ty), Tile::Grass | Tile::Flowers)
}

const DIRS: [(&str, i32, i32); 4] = [("n", 0, -1), ("s", 0, 1), ("w", -1, 0), ("e", 1, 0)];

/// Deep water: no land within a rounded radius of 2 tiles.
fn is_deep(map: &Map, tx: i32, ty: i32) -> bool {
    if map.get(tx, ty) != Tile::Water {
        return false;
    }
    !(-2..=2i32).any(|dy| (-2..=2i32).any(|dx| dx.abs() + dy.abs() <= 3 && map.get(tx + dx, ty + dy).is_land()))
}

fn water_tex(g: &Atlas, map: &Map, tx: i32, ty: i32, t: f32) {
    let deep = is_deep(map, tx, ty);
    // Per-tile phase offset hides the 16px repetition over open water.
    let f = ((t * 4.0) as u32 + hash(tx, ty, 12) % 4) % 4;
    g.tile(&format!("{}_{f}", if deep { "deep" } else { "water" }), tx, ty);
    if deep {
        // Soften the edge toward shallow water.
        for (d, dx, dy) in DIRS {
            if !is_deep(map, tx + dx, ty + dy) {
                g.tile(&format!("shelf_{d}"), tx, ty);
            }
        }
    }
    let foam = ((t * 2.0) as u32) % 2;
    for (d, dx, dy) in DIRS {
        if map.get(tx + dx, ty + dy).is_land() {
            g.tile(&format!("foam_{d}_{foam}"), tx, ty);
        }
    }
}

/// Sand spilling onto path/stone next to the beach.
fn sand_edges(g: &Atlas, map: &Map, tx: i32, ty: i32) {
    for (d, dx, dy) in DIRS {
        if matches!(ground_of(map, tx + dx, ty + dy), Tile::Sand | Tile::Wreck) {
            g.tile(&format!("sand_edge_{d}"), tx, ty);
        }
    }
}

/// For 2-wide crossings: "_w"/"_e" (or "_n"/"_s") when a same-kind tile sits beside this one.
fn pair_suffix(map: &Map, tx: i32, ty: i32, vertical: bool, same: &dyn Fn(Tile) -> bool) -> &'static str {
    if vertical {
        match (same(map.get(tx - 1, ty)), same(map.get(tx + 1, ty))) {
            (false, true) => "_w",
            (true, false) => "_e",
            _ => "",
        }
    } else {
        match (same(map.get(tx, ty - 1)), same(map.get(tx, ty + 1))) {
            (false, true) => "_n",
            (true, false) => "_s",
            _ => "",
        }
    }
}

/// Draw a prop, preferring a variant name and falling back to the base name.
fn prop_or(p: &Atlas, variant: &str, base: &str, tx: i32, ty: i32) {
    if !p.prop(variant, tx, ty) {
        p.prop(base, tx, ty);
    }
}

/// The one door of a wall run: the most central wall tile with a path below.
fn is_door(map: &Map, tx: i32, ty: i32) -> bool {
    let mut x0 = tx;
    while map.get(x0 - 1, ty) == Tile::Wall {
        x0 -= 1;
    }
    let mut x1 = tx;
    while map.get(x1 + 1, ty) == Tile::Wall {
        x1 += 1;
    }
    let center = (x0 + x1) as f32 / 2.0;
    let walkable_below = |x: i32| matches!(map.get(x, ty + 1), Tile::Path | Tile::Stone);
    // Inner tiles only (the ends are corner posts), unless the house is tiny.
    let candidates: Vec<i32> = (x0..=x1).filter(|&x| (x1 - x0 < 2 || (x > x0 && x < x1)) && walkable_below(x)).collect();
    let best = candidates.iter().copied().min_by(|a, b| (*a as f32 - center).abs().total_cmp(&(*b as f32 - center).abs()));
    best == Some(tx)
}

fn grass_edges(g: &Atlas, map: &Map, tx: i32, ty: i32) {
    for (d, dx, dy) in DIRS {
        if grassy(map, tx + dx, ty + dy) {
            g.tile(&format!("grass_edge_{d}"), tx, ty);
        }
    }
}

/// Draw the open ground under a tile that has something standing on it.
fn open_ground(g: &Atlas, map: &Map, tx: i32, ty: i32) {
    match base_ground(map, tx, ty) {
        Tile::Sand => {
            g.tile(&format!("sand_{}", variant(tx, ty, 4, 3)), tx, ty);
            grass_edges(g, map, tx, ty);
        }
        Tile::Path => {
            g.tile(&format!("path_{}", variant(tx, ty, 5, 3)), tx, ty);
            sand_edges(g, map, tx, ty);
            grass_edges(g, map, tx, ty);
        }
        Tile::Stone => {
            g.tile(&format!("stone_{}", variant(tx, ty, 6, 2)), tx, ty);
            sand_edges(g, map, tx, ty);
            grass_edges(g, map, tx, ty);
        }
        _ => {
            g.tile(&format!("grass_{}", variant(tx, ty, 3, 3)), tx, ty);
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_ground_tex(g: &Atlas, p: &Atlas, map: &Map, tx: i32, ty: i32, t: f32, gate_open: &dyn Fn(u8) -> bool) {
    let grass = |g: &Atlas| g.tile(&format!("grass_{}", variant(tx, ty, 3, 3)), tx, ty);
    match map.get(tx, ty) {
        Tile::Water => water_tex(g, map, tx, ty, t),
        Tile::Sand => {
            g.tile(&format!("sand_{}", variant(tx, ty, 4, 3)), tx, ty);
            grass_edges(g, map, tx, ty);
        }
        Tile::Path => {
            g.tile(&format!("path_{}", variant(tx, ty, 5, 3)), tx, ty);
            sand_edges(g, map, tx, ty);
            grass_edges(g, map, tx, ty);
        }
        Tile::Stone => {
            g.tile(&format!("stone_{}", variant(tx, ty, 6, 2)), tx, ty);
            sand_edges(g, map, tx, ty);
            grass_edges(g, map, tx, ty);
        }
        Tile::Grass => {
            grass(g);
        }
        Tile::Tree | Tile::Bush | Tile::Beacon | Tile::Roof => {
            open_ground(g, map, tx, ty);
        }
        Tile::Flowers => {
            // As many flower variants as the atlas has (flowers_0, flowers_1, ...).
            if !g.tile(&format!("flowers_{}", variant(tx, ty, 7, 4)), tx, ty) {
                g.tile(&format!("flowers_{}", variant(tx, ty, 7, 2)), tx, ty);
            }
        }
        Tile::Rock => {
            open_ground(g, map, tx, ty);
            p.prop(&format!("rock_{}", variant(tx, ty, 8, 2)), tx, ty);
        }
        Tile::Dock => {
            water_tex(g, map, tx, ty, t);
            let vertical = matches!(map.get(tx, ty - 1), Tile::Dock) || matches!(map.get(tx, ty + 1), Tile::Dock);
            let base = if vertical { "dock_v" } else { "dock_h" };
            let side = pair_suffix(map, tx, ty, vertical, &|t| t == Tile::Dock);
            prop_or(p, &format!("{base}{side}"), base, tx, ty);
        }
        Tile::Gate(n) => {
            water_tex(g, map, tx, ty, t);
            let vertical = matches!(map.get(tx, ty - 1), Tile::Gate(_)) || matches!(map.get(tx, ty + 1), Tile::Gate(_));
            let dir = if vertical { "v" } else { "h" };
            let state = if gate_open(n) { "open" } else { "broken" };
            let base = format!("bridge_{dir}_{state}");
            let side = pair_suffix(map, tx, ty, vertical, &|t| matches!(t, Tile::Gate(_)));
            prop_or(p, &format!("{base}{side}"), &base, tx, ty);
        }
        Tile::Wall => {
            open_ground(g, map, tx, ty);
            let left = map.get(tx - 1, ty) == Tile::Wall;
            let right = map.get(tx + 1, ty) == Tile::Wall;
            let name = if !left && right {
                "wall_l"
            } else if left && !right {
                "wall_r"
            } else if is_door(map, tx, ty) {
                "wall_door"
            } else {
                "wall_window"
            };
            p.prop(name, tx, ty);
        }
        Tile::Wreck => {
            g.tile(&format!("sand_{}", variant(tx, ty, 4, 3)), tx, ty);
            grass_edges(g, map, tx, ty);
            p.prop(&format!("wreck_{}", variant(tx, ty, 9, 3)), tx, ty);
        }
    }
}

fn draw_water(map: &Map, tx: i32, ty: i32, t: f32) {
    let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
    let deep = !(-1..=1).any(|dy| (-1..=1).any(|dx| map.get(tx + dx, ty + dy).is_land()));
    r(x, y, TILE, TILE, if deep { c::WATER_DEEP } else { c::WATER });
    // Drifting wave glints.
    let h = hash(tx, ty, 1);
    let phase = (t * 0.8 + (h % 100) as f32 * 0.063).sin();
    if h % 3 == 0 {
        let wx = x + 2.0 + (h % 9) as f32 + phase.round();
        let wy = y + 4.0 + ((h >> 4) % 8) as f32;
        r(wx, wy, 4.0, 1.0, c::WATER_HI);
    }
    // Foam where water meets land.
    let foam_off = ((t * 2.0 + (tx + ty) as f32 * 0.7).sin() * 0.6 + 0.6).round();
    if map.get(tx, ty - 1).is_land() {
        r(x, y, TILE, 1.0 + foam_off, c::FOAM);
    }
    if map.get(tx, ty + 1).is_land() {
        r(x, y + TILE - 1.0 - foam_off, TILE, 1.0 + foam_off, c::FOAM);
    }
    if map.get(tx - 1, ty).is_land() {
        r(x, y, 1.0 + foam_off, TILE, c::FOAM);
    }
    if map.get(tx + 1, ty).is_land() {
        r(x + TILE - 1.0 - foam_off, y, 1.0 + foam_off, TILE, c::FOAM);
    }
}

fn speckle(tx: i32, ty: i32, base: Color, dot: Color, n: u32) {
    let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
    r(x, y, TILE, TILE, base);
    for i in 0..n {
        let h = hash(tx, ty, 10 + i);
        r(x + (h % 15) as f32, y + ((h >> 8) % 15) as f32, 1.0, 1.0, dot);
    }
}

fn grass(tx: i32, ty: i32) {
    speckle(tx, ty, c::GRASS, c::GRASS_DOT, 5);
    let h = hash(tx, ty, 3);
    if h % 2 == 0 {
        let (x, y) = (tx as f32 * TILE + (h % 12) as f32, ty as f32 * TILE + ((h >> 5) % 12) as f32);
        r(x, y, 1.0, 2.0, c::GRASS_HI);
        r(x + 2.0, y + 1.0, 1.0, 2.0, c::GRASS_HI);
    }
}

fn planks_h(x: f32, y: f32) {
    r(x, y, TILE, TILE, c::PLANK);
    for i in 0..4 {
        r(x, y + i as f32 * 4.0 + 3.0, TILE, 1.0, c::PLANK_LINE);
    }
    r(x + 3.0, y + 1.0, 1.0, 1.0, c::PLANK_LINE);
    r(x + 11.0, y + 9.0, 1.0, 1.0, c::PLANK_LINE);
}

fn draw_ground(map: &Map, tx: i32, ty: i32, t: f32, gate_open: &dyn Fn(u8) -> bool) {
    let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
    match map.get(tx, ty) {
        Tile::Water => draw_water(map, tx, ty, t),
        Tile::Sand => speckle(tx, ty, c::SAND, c::SAND_DOT, 4),
        Tile::Grass | Tile::Tree | Tile::Bush => grass(tx, ty),
        Tile::Flowers => {
            grass(tx, ty);
            for i in 0..4 {
                let h = hash(tx, ty, 40 + i);
                let col = [Color::from_hex(0xf2e14c), Color::from_hex(0xf07c8a), WHITE, Color::from_hex(0x9ec5f7)][(h % 4) as usize];
                let fx = x + 2.0 + (h % 11) as f32;
                let fy = y + 2.0 + ((h >> 6) % 11) as f32;
                r(fx, fy, 2.0, 2.0, col);
                r(fx + 0.5, fy + 2.0, 1.0, 1.0, c::GRASS_DOT);
            }
        }
        Tile::Path => speckle(tx, ty, c::PATH, c::PATH_DOT, 5),
        Tile::Stone => {
            r(x, y, TILE, TILE, c::STONE);
            r(x, y + 7.0, TILE, 1.0, c::STONE_LINE);
            r(x, y + 15.0, TILE, 1.0, c::STONE_LINE);
            let off = if ty % 2 == 0 { 4.0 } else { 11.0 };
            r(x + off, y, 1.0, 7.0, c::STONE_LINE);
            r(x + (off + 7.0) % 16.0, y + 8.0, 1.0, 7.0, c::STONE_LINE);
        }
        Tile::Rock => {
            grass(tx, ty);
            r(x + 1.0, y + 3.0, 14.0, 12.0, c::ROCK_LO);
            r(x + 2.0, y + 2.0, 12.0, 11.0, c::ROCK);
            r(x + 3.0, y + 3.0, 6.0, 2.0, c::ROCK_HI);
            r(x + 4.0, y + 6.0, 2.0, 1.0, c::ROCK_HI);
        }
        Tile::Dock => {
            draw_water(map, tx, ty, t);
            // Planks run along the dock's direction.
            let vertical = matches!(map.get(tx, ty - 1), Tile::Dock) || matches!(map.get(tx, ty + 1), Tile::Dock);
            if vertical {
                r(x + 1.0, y, 14.0, TILE, c::PLANK);
                for i in 0..3 {
                    r(x + 1.0 + i as f32 * 5.0, y, 1.0, TILE, c::PLANK_LINE);
                }
                r(x + 1.0, y + 15.0, 14.0, 1.0, c::PLANK_LINE);
            } else {
                r(x, y + 1.0, TILE, 14.0, c::PLANK);
                for i in 0..3 {
                    r(x, y + 1.0 + i as f32 * 5.0, TILE, 1.0, c::PLANK_LINE);
                }
            }
            r(x, y + TILE - 2.0, 2.0, 2.0, c::PLANK_LINE);
        }
        Tile::Gate(g) => {
            draw_water(map, tx, ty, t);
            if gate_open(g) {
                planks_h(x, y);
                r(x, y, TILE, 1.0, c::PLANK_LINE);
                r(x, y + 15.0, TILE, 1.0, c::PLANK_LINE);
            } else {
                // Broken bridge: stumps of posts and a dangling plank.
                r(x + 1.0, y + 1.0, 2.0, 4.0, c::PLANK_LINE);
                r(x + 13.0, y + 11.0, 2.0, 4.0, c::PLANK_LINE);
                if hash(tx, ty, 7) % 2 == 0 {
                    r(x + 4.0, y + 7.0, 7.0, 2.0, c::PLANK);
                }
            }
        }
        Tile::Wall => {
            r(x, y, TILE, TILE, c::WALL);
            for i in 0..4 {
                r(x + i as f32 * 4.0, y, 1.0, TILE, c::WALL_LINE);
            }
            r(x, y + 15.0, TILE, 1.0, c::WALL_LINE);
            // Door if the tile below is walkable and the column is "central"; otherwise window.
            let h = hash(tx, ty, 21);
            if h % 3 == 0 {
                r(x + 5.0, y + 5.0, 6.0, 5.0, c::WINDOW);
                r(x + 5.0, y + 5.0, 6.0, 1.0, c::WALL_LINE);
                r(x + 7.0, y + 6.0, 2.0, 2.0, c::WINDOW_LIT);
            }
        }
        Tile::Roof => {
            r(x, y, TILE, TILE, c::ROOF);
        }
        Tile::Wreck => {
            speckle(tx, ty, c::SAND, c::SAND_DOT, 3);
            r(x + 1.0, y + 4.0, 14.0, 10.0, c::WRECK);
            r(x + 1.0, y + 4.0, 14.0, 1.0, c::WRECK_HI);
            r(x + 3.0, y + 1.0, 2.0, 5.0, c::WRECK_HI);
            r(x + 10.0, y + 2.0, 2.0, 4.0, c::WRECK);
            r(x + 2.0, y + 8.0, 12.0, 1.0, Color::from_hex(0x3e2a1e));
        }
        Tile::Beacon => grass(tx, ty),
    }
}

/// Draw a tree, bush or roof tile (see `tall_tiles`).
pub fn draw_tall(map: &Map, tx: i32, ty: i32) {
    let a = assets::get();
    if let (Some(_), Some(p)) = (a.ground.as_ref(), a.props.as_ref()) {
        let name = match map.get(tx, ty) {
            Tile::Tree => format!("tree_{}", variant(tx, ty, 10, 2)),
            Tile::Bush => format!("bush_{}", variant(tx, ty, 11, 2)),
            Tile::Roof => {
                let left = map.get(tx - 1, ty) == Tile::Roof;
                let right = map.get(tx + 1, ty) == Tile::Roof;
                match (left, right) {
                    (false, true) => "roof_l",
                    (true, false) => "roof_r",
                    _ => "roof_m",
                }
                .to_string()
            }
            _ => return,
        };
        p.prop(&name, tx, ty);
        return;
    }
    let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
    match map.get(tx, ty) {
        Tile::Tree => {
            r(x + 6.0, y + 9.0, 4.0, 7.0, c::TRUNK);
            draw_ellipse(x + 8.0, y + 15.5, 6.0, 1.5, 0.0, Color::new(0.0, 0.0, 0.0, 0.25));
            draw_circle(x + 8.0, y + 4.0, 8.0, c::LEAF_LO);
            draw_circle(x + 8.0, y + 3.0, 7.0, c::LEAF);
            draw_circle(x + 6.0, y + 1.0, 3.0, c::LEAF_HI);
        }
        Tile::Bush => {
            draw_circle(x + 8.0, y + 10.0, 6.0, c::LEAF_LO);
            draw_circle(x + 8.0, y + 9.0, 5.0, c::LEAF);
            r(x + 5.0, y + 6.0, 2.0, 2.0, c::LEAF_HI);
        }
        Tile::Roof => {
            // Roof tiles overhang upward a little.
            r(x, y - 4.0, TILE, TILE + 4.0, c::ROOF);
            for i in 0..4 {
                r(x, y - 4.0 + i as f32 * 5.0, TILE, 1.0, c::ROOF_LINE);
            }
            if map.get(tx, ty - 1) != Tile::Roof {
                r(x, y - 5.0, TILE, 1.0, c::ROOF_LINE);
            }
        }
        _ => {}
    }
}

/// Draw the beacon tower at tile (tx, ty).
pub fn draw_beacon(sprite: &str, tx: i32, ty: i32, lit: bool, t: f32) {
    let x = tx as f32 * TILE;
    let y = ty as f32 * TILE;
    let a = assets::get();
    if let Some(sheet) = a.sprite(sprite).or_else(|| a.sprite("beacon")) {
        let foot = vec2(x + 8.0, y + 16.0);
        draw_ellipse(foot.x, foot.y - 1.0, 9.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
        let col = if lit { 1 + ((t * 6.0) as u32) % (sheet.cols - 1).max(1) } else { 0 };
        // Glow and beam behind the tower, so the art stays crisp.
        if lit {
            let light = sheet.light.unwrap_or(vec2(sheet.frame.x / 2.0, 12.0));
            beacon_glow(foot - sheet.anchor + light, t, sheet.frame.x / 16.0);
        }
        sheet.draw(col, 0, foot.x, foot.y, 1.0, None);
        return;
    }
    let stone = Color::from_hex(0xd8d2c4);
    let stone_lo = Color::from_hex(0xa9a293);
    let band = Color::from_hex(0xb5452f);
    draw_ellipse(x + 8.0, y + 15.0, 9.0, 2.0, 0.0, Color::new(0.0, 0.0, 0.0, 0.3));
    // Tower body (tapered).
    r(x + 2.0, y - 4.0, 12.0, 19.0, stone);
    r(x + 3.0, y - 18.0, 10.0, 14.0, stone);
    r(x + 2.0, y + 2.0, 12.0, 3.0, band);
    r(x + 3.0, y - 10.0, 10.0, 3.0, band);
    r(x + 11.0, y - 18.0, 2.0, 33.0, stone_lo);
    r(x + 6.0, y + 8.0, 4.0, 7.0, Color::from_hex(0x4a3324));
    // Lantern room.
    r(x + 1.0, y - 20.0, 14.0, 2.0, Color::from_hex(0x3b3b46));
    let glass = if lit { Color::from_hex(0xffe28a) } else { Color::from_hex(0x3a4258) };
    r(x + 4.0, y - 26.0, 8.0, 6.0, glass);
    r(x + 7.0, y - 26.0, 1.0, 6.0, Color::from_hex(0x3b3b46));
    r(x + 3.0, y - 29.0, 10.0, 3.0, Color::from_hex(0x3b3b46));
    r(x + 7.0, y - 31.0, 2.0, 2.0, Color::from_hex(0x3b3b46));
    if lit {
        beacon_glow(vec2(x + 8.0, y - 23.0), t, 1.0);
    }
}

/// Soft glow and a rotating beam around a lit beacon's lantern at `c`.
fn beacon_glow(c: Vec2, t: f32, size: f32) {
    let pulse = (t * 3.0).sin() * 0.04 + 1.0;
    let size = size.sqrt();
    // Many faint concentric discs approximate a soft radial falloff (gold5 #ffe28a).
    let gold = |a: f32| Color::new(1.0, 0.886, 0.541, a);
    for i in 0..10 {
        let r = (26.0 - i as f32 * 2.3) * pulse * size;
        draw_circle(c.x, c.y, r, gold(0.022 + i as f32 * 0.004));
    }
    // Rotating beam, fading toward its tip.
    let a = t * 1.2;
    let dir = vec2(a.cos(), a.sin() * 0.45);
    let perp = vec2(-dir.y, dir.x);
    for (len, w, alpha) in [(70.0, 9.0, 0.07), (55.0, 6.0, 0.08), (38.0, 3.5, 0.10)] {
        let tip = c + dir * len * size;
        draw_triangle(c, tip + perp * w * size, tip - perp * w * size, gold(alpha));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;
    use std::collections::VecDeque;
    use std::path::Path;

    /// Every NPC must be reachable from the spawn point once all gates are open,
    /// and every challenge giver must be reachable with only *earlier* gates open.
    #[test]
    fn islands_are_connected() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("content");
        let content = Content::load_from(&root).expect("content");
        let only: Vec<String> = std::env::var("LF_ONLY").map(|v| v.split(',').map(|s| s.trim().to_string()).collect()).unwrap_or_default();
        for island in content.islands.iter().filter(|i| only.is_empty() || only.contains(&i.id)) {
            let map = Map::parse(&island.map);
            let gate_of = |cid: &str| {
                island.gates.iter().find(|(_, c)| c.as_str() == cid).map(|(g, _)| g.parse::<u8>().unwrap())
            };
            let reachable = |open: &dyn Fn(u8) -> bool| {
                let mut seen = vec![false; (map.w * map.h) as usize];
                let mut q = VecDeque::from([(island.spawn[0], island.spawn[1])]);
                assert!(!map.solid(island.spawn[0], island.spawn[1], open), "{}: spawn is solid", island.id);
                while let Some((x, y)) = q.pop_front() {
                    if x < 0 || y < 0 || x >= map.w || y >= map.h || map.solid(x, y, open) {
                        continue;
                    }
                    let i = (y * map.w + x) as usize;
                    if seen[i] {
                        continue;
                    }
                    seen[i] = true;
                    q.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
                }
                seen
            };
            let adjacent_reachable = |seen: &Vec<bool>, x: i32, y: i32| {
                [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < map.w && ny < map.h && seen[(ny * map.w + nx) as usize]
                })
            };
            // Walk challenges in order, opening gates as they're solved.
            let mut solved: Vec<String> = vec![];
            for cid in &island.challenges {
                let open = |g: u8| solved.iter().any(|s| gate_of(s) == Some(g));
                let seen = reachable(&open);
                let ch = &content.challenges[cid];
                if ch.giver != "ferrous" {
                    let npc = island.npcs.iter().find(|n| n.id == ch.giver).unwrap();
                    assert!(
                        adjacent_reachable(&seen, npc.pos[0], npc.pos[1]),
                        "{}: giver '{}' of '{}' at {:?} unreachable",
                        island.id,
                        npc.id,
                        cid,
                        npc.pos
                    );
                }
                solved.push(cid.clone());
            }
            let seen = reachable(&|_| true);
            for npc in &island.npcs {
                assert!(adjacent_reachable(&seen, npc.pos[0], npc.pos[1]), "{}: npc '{}' unreachable", island.id, npc.id);
                if npc.sprite != crate::sprites::SpriteKind::Boat {
                    assert!(map.solid(npc.pos[0], npc.pos[1], &|_| true) == false, "{}: npc '{}' stands on a solid tile", island.id, npc.id);
                }
            }
        }
    }
}
