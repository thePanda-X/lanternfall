//! External art: PNG sprite sheets and tile atlases loaded from `assets/` at startup.
//!
//! Every asset is optional. Whatever is missing falls back to the procedural placeholder
//! drawing in `sprites.rs` / `world.rs`, so art can be swapped in one file at a time.
//! The file formats are described in `art/STYLE.md` (written by the `art/pix.py` toolkit).

use macroquad::prelude::*;
use serde::Deserialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

#[derive(Deserialize)]
struct SheetMeta {
    frame: [f32; 2],
    cols: u32,
    rows: u32,
    anchor: [f32; 2],
    #[serde(default)]
    tint_default: Option<String>,
    #[serde(default)]
    light: Option<[f32; 2]>,
}

pub struct Sheet {
    tex: Texture2D,
    image: Image,
    pub frame: Vec2,
    pub cols: u32,
    pub rows: u32,
    pub anchor: Vec2,
    pub light: Option<Vec2>,
    /// Height above the anchor of the first frame's topmost opaque pixel.
    pub height: f32,
    tint_default: Option<[u8; 3]>,
    /// Recolored copies keyed by tint RGB.
    tinted: RefCell<HashMap<[u8; 3], Texture2D>>,
}

#[derive(Deserialize)]
struct CellMeta {
    rect: [f32; 4],
    anchor: [f32; 2],
}

#[derive(Deserialize)]
struct AtlasMeta {
    cells: HashMap<String, CellMeta>,
}

pub struct Cell {
    pub src: Rect,
    pub anchor: Vec2,
}

pub struct Atlas {
    tex: Texture2D,
    cells: HashMap<String, Cell>,
}

#[derive(Default)]
pub struct Assets {
    sprites: HashMap<String, Sheet>,
    pub ground: Option<Atlas>,
    pub props: Option<Atlas>,
    /// Studio logos shown first on the splash: every PNG in `splash/`, in filename order.
    pub logos: Vec<Logo>,
}

/// A full-screen logo image and the color around it (its top-left pixel), used to fill
/// the rest of the window.
pub struct Logo {
    pub texture: Texture2D,
    pub background: Color,
}

thread_local! {
    static ASSETS: RefCell<Rc<Assets>> = RefCell::new(Rc::new(Assets::default()));
}

/// The loaded assets (empty until `init` runs).
pub fn get() -> Rc<Assets> {
    ASSETS.with(|a| a.borrow().clone())
}

/// Load everything under the assets folder. Problems are logged, never fatal.
pub fn init() {
    let assets = match find_root() {
        Some(root) => Assets::load(&root),
        None => {
            crate::log::warn("[assets] no assets/ folder found, using placeholder art");
            Assets::default()
        }
    };
    ASSETS.with(|a| *a.borrow_mut() = Rc::new(assets));
}

/// The assets folder: next to the executable first (an unrelated `assets/` folder in the
/// directory the game was started from mustn't win), then the working directory, then (debug
/// builds, `cargo run`) the crate root. A folder counts only if it has the game's sprites.
fn find_root() -> Option<PathBuf> {
    let mut candidates = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("assets"));
        }
    }
    candidates.push(PathBuf::from("assets"));
    #[cfg(debug_assertions)]
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("assets"));
    candidates.into_iter().find(|p| p.join("sprites").join("beacon.png").is_file())
}

fn load_png(path: &Path) -> Result<Image, String> {
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Image::from_file_with_format(&bytes, Some(ImageFormat::Png)).map_err(|e| format!("{}: {e}", path.display()))
}

/// Logos larger than this (on either side) are shrunk: some GPUs can't hold textures over 4096
/// px, and a full-screen logo never needs more than this.
const MAX_LOGO_SIZE: u16 = 2048;

/// Shrink `image` by a whole factor (averaging each block of pixels) until it fits in `max`.
fn shrink_to(image: Image, max: u16) -> Image {
    let (w, h) = (image.width as usize, image.height as usize);
    let f = w.max(h).div_ceil(max as usize);
    if f <= 1 {
        return image;
    }
    let (nw, nh) = (w / f, h / f);
    let mut bytes = vec![0u8; nw * nh * 4];
    for y in 0..nh {
        for x in 0..nw {
            let mut sum = [0u32; 4];
            for sy in y * f..(y + 1) * f {
                let row = &image.bytes[(sy * w + x * f) * 4..(sy * w + (x + 1) * f) * 4];
                for px in row.chunks_exact(4) {
                    for c in 0..4 {
                        sum[c] += px[c] as u32;
                    }
                }
            }
            let n = (f * f) as u32;
            let o = (y * nw + x) * 4;
            for c in 0..4 {
                bytes[o + c] = ((sum[c] + n / 2) / n) as u8;
            }
        }
    }
    Image { bytes, width: nw as u16, height: nh as u16 }
}

fn texture(image: &Image) -> Texture2D {
    let tex = Texture2D::from_image(image);
    tex.set_filter(FilterMode::Nearest);
    tex
}

fn hex_rgb(s: &str) -> Option<[u8; 3]> {
    let v = u32::from_str_radix(s.trim_start_matches('#'), 16).ok()?;
    Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
}

/// The three magenta keys artists paint garments with (see `art/pix.py`).
const KEY_HI: [u8; 3] = [0xff, 0x7f, 0xff];
const KEY_MID: [u8; 3] = [0xff, 0x00, 0xff];
const KEY_LO: [u8; 3] = [0x9f, 0x00, 0x9f];

/// Ramp derived from a tint color. Must match `tint_ramp` in `art/pix.py`.
pub fn tint_ramp(mid: [u8; 3]) -> [[u8; 3]; 3] {
    // Integer math so the Python toolkit computes identical colors.
    let mix = |a: [u8; 3], b: [u8; 3], pct: u32| {
        let m = |x: u8, y: u8| ((x as u32 * (100 - pct) + y as u32 * pct + 50) / 100) as u8;
        [m(a[0], b[0]), m(a[1], b[1]), m(a[2], b[2])]
    };
    [mix(mid, [0xff, 0xf4, 0xd6], 35), mid, mix(mid, [0x1d, 0x1b, 0x26], 40)]
}

fn recolor(image: &Image, tint: [u8; 3]) -> Image {
    let [hi, mid, lo] = tint_ramp(tint);
    let mut out = image.clone();
    for px in out.bytes.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let rgb = [px[0], px[1], px[2]];
        let new = if rgb == KEY_HI {
            hi
        } else if rgb == KEY_MID {
            mid
        } else if rgb == KEY_LO {
            lo
        } else {
            continue;
        };
        px[..3].copy_from_slice(&new);
    }
    out
}

impl Assets {
    fn load(root: &Path) -> Assets {
        let mut assets = Assets::default();
        let sprite_dir = root.join("sprites");
        if let Ok(entries) = std::fs::read_dir(&sprite_dir) {
            for e in entries.flatten() {
                let path = e.path();
                if path.extension().and_then(|x| x.to_str()) != Some("json") {
                    continue;
                }
                let name = path.file_stem().unwrap().to_string_lossy().to_string();
                match Sheet::load(&path, &path.with_extension("png")) {
                    Ok(s) => {
                        assets.sprites.insert(name, s);
                    }
                    Err(err) => crate::log::warn(&format!("[assets] sprite {name}: {err}")),
                }
            }
        }
        for (slot, name) in [(&mut assets.ground, "ground"), (&mut assets.props, "props")] {
            let json = root.join("tiles").join(format!("{name}.json"));
            if json.exists() {
                match Atlas::load(&json, &json.with_extension("png")) {
                    Ok(a) => *slot = Some(a),
                    Err(err) => crate::log::warn(&format!("[assets] tiles {name}: {err}")),
                }
            }
        }
        let mut logos: Vec<PathBuf> = std::fs::read_dir(root.join("splash"))
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        logos.retain(|p| p.extension().and_then(|x| x.to_str()).is_some_and(|x| x.eq_ignore_ascii_case("png")));
        logos.sort();
        for path in logos {
            match load_png(&path) {
                Ok(image) => {
                    let background = image.get_pixel(0, 0);
                    let texture = Texture2D::from_image(&shrink_to(image, MAX_LOGO_SIZE));
                    // Smooth art, not pixel art.
                    texture.set_filter(FilterMode::Linear);
                    assets.logos.push(Logo { texture, background });
                }
                Err(err) => crate::log::warn(&format!("[assets] splash logo: {err}")),
            }
        }
        assets
    }

    pub fn sprite(&self, name: &str) -> Option<&Sheet> {
        self.sprites.get(name)
    }
}

impl Sheet {
    fn load(json: &Path, png: &Path) -> Result<Sheet, String> {
        let text = std::fs::read_to_string(json).map_err(|e| e.to_string())?;
        let meta: SheetMeta = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let image = load_png(png)?;
        let need = (meta.frame[0] as u32 * meta.cols, meta.frame[1] as u32 * meta.rows);
        if (image.width as u32, image.height as u32) != need {
            return Err(format!("image is {}x{}, metadata says {}x{}", image.width, image.height, need.0, need.1));
        }
        let tint_default = meta.tint_default.as_deref().and_then(hex_rgb);
        // Untinted sheets with keys get their default tint baked in once.
        let base = match tint_default {
            Some(t) => recolor(&image, t),
            None => image.clone(),
        };
        let fw = meta.frame[0] as usize;
        let top = (0..meta.frame[1] as usize)
            .find(|&y| (0..fw).any(|x| image.bytes[(y * image.width as usize + x) * 4 + 3] != 0))
            .unwrap_or(0) as f32;
        Ok(Sheet {
            height: meta.anchor[1] - top,
            tex: texture(&base),
            image,
            frame: vec2(meta.frame[0], meta.frame[1]),
            cols: meta.cols,
            rows: meta.rows,
            anchor: vec2(meta.anchor[0], meta.anchor[1]),
            light: meta.light.map(|l| vec2(l[0], l[1])),
            tint_default,
            tinted: RefCell::new(HashMap::new()),
        })
    }

    fn texture_for(&self, tint: Option<Color>) -> Texture2D {
        let (Some(t), Some(_)) = (tint, self.tint_default) else { return self.tex.clone() };
        let rgb = [(t.r * 255.0).round() as u8, (t.g * 255.0).round() as u8, (t.b * 255.0).round() as u8];
        self.tinted.borrow_mut().entry(rgb).or_insert_with(|| texture(&recolor(&self.image, rgb))).clone()
    }

    /// Draw frame (col, row) with its anchor at (x, y), scaled by `s`.
    pub fn draw(&self, col: u32, row: u32, x: f32, y: f32, s: f32, tint: Option<Color>) {
        self.draw_colored(col, row, x, y, s, tint, WHITE);
    }

    /// Like `draw`, multiplying every pixel by `color` (e.g. dark silhouettes).
    #[allow(clippy::too_many_arguments)]
    pub fn draw_colored(&self, col: u32, row: u32, x: f32, y: f32, s: f32, tint: Option<Color>, color: Color) {
        let col = col.min(self.cols - 1);
        let row = row.min(self.rows - 1);
        let src = Rect::new(col as f32 * self.frame.x, row as f32 * self.frame.y, self.frame.x, self.frame.y);
        draw_texture_ex(
            &self.texture_for(tint),
            (x - self.anchor.x * s).round(),
            (y - self.anchor.y * s).round(),
            color,
            DrawTextureParams { source: Some(src), dest_size: Some(self.frame * s), ..Default::default() },
        );
    }
}

impl Atlas {
    fn load(json: &Path, png: &Path) -> Result<Atlas, String> {
        let text = std::fs::read_to_string(json).map_err(|e| e.to_string())?;
        let meta: AtlasMeta = serde_json::from_str(&text).map_err(|e| e.to_string())?;
        let image = load_png(png)?;
        let cells = meta
            .cells
            .into_iter()
            .map(|(k, c)| {
                (k, Cell { src: Rect::new(c.rect[0], c.rect[1], c.rect[2], c.rect[3]), anchor: vec2(c.anchor[0], c.anchor[1]) })
            })
            .collect();
        Ok(Atlas { tex: texture(&image), cells })
    }

    fn blit(&self, c: &Cell, x: f32, y: f32) {
        draw_texture_ex(&self.tex, x, y, WHITE, DrawTextureParams { source: Some(c.src), dest_size: Some(c.src.size()), ..Default::default() });
    }

    /// Draw a ground cell at a tile's top-left. Returns false if the cell doesn't exist.
    pub fn tile(&self, name: &str, tx: i32, ty: i32) -> bool {
        let Some(c) = self.cells.get(name) else { return false };
        self.blit(c, tx as f32 * 16.0, ty as f32 * 16.0);
        true
    }

    /// Draw a prop with its anchor on the tile's bottom-center.
    pub fn prop(&self, name: &str, tx: i32, ty: i32) -> bool {
        let Some(c) = self.cells.get(name) else { return false };
        let x = tx as f32 * 16.0 + 8.0 - c.anchor.x;
        let y = ty as f32 * 16.0 + 16.0 - c.anchor.y;
        self.blit(c, x.round(), y.round());
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tint_ramp_matches_python_toolkit() {
        // Values computed with art/pix.py tint_ramp("#c0533a").
        let [hi, mid, lo] = tint_ramp([0xc0, 0x53, 0x3a]);
        assert_eq!(mid, [0xc0, 0x53, 0x3a]);
        assert_eq!(hi, [0xd6, 0x8b, 0x71]);
        assert_eq!(lo, [0x7f, 0x3d, 0x32]);
    }
}
