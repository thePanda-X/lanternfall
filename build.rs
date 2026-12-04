//! Build-time icons, made from the lantern sprite (`assets/sprites/icon_lantern_theme.png`):
//! - raw RGBA at 16, 32 and 64 px in OUT_DIR, for the window icon (`window_conf` in main.rs);
//! - on Windows, an .ico plus version info embedded in the .exe (Explorer, the taskbar,
//!   Properties > Details).

use std::path::{Path, PathBuf};

const ICON_SRC: &str = "assets/sprites/icon_lantern_theme.png";

fn main() {
    println!("cargo:rerun-if-changed={ICON_SRC}");
    println!("cargo:rerun-if-changed=build.rs");
    let out = PathBuf::from(std::env::var_os("OUT_DIR").expect("OUT_DIR"));
    let (w, h, rgba) = decode(Path::new(ICON_SRC));
    // Pad to a square so every size keeps the sprite's proportions.
    let (side, square) = to_square(w, h, &rgba);
    for size in [16, 32, 64] {
        std::fs::write(out.join(format!("icon_{size}.rgba")), resize(side, &square, size)).expect("write icon");
    }

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let ico = out.join("lanternfall.ico");
        let images: Vec<(u32, Vec<u8>)> = [16, 24, 32, 48, 64, 128, 256].iter().map(|&s| (s, encode_png(s, &resize(side, &square, s)))).collect();
        std::fs::write(&ico, ico_file(&images)).expect("write .ico");
        windows_resources(&ico);
    }
}

fn decode(path: &Path) -> (u32, u32, Vec<u8>) {
    let file = std::fs::File::open(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    let mut decoder = png::Decoder::new(file);
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder.read_info().expect("icon PNG header");
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).expect("icon PNG data");
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::GrayscaleAlpha => buf.chunks(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        png::ColorType::Grayscale => buf.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::Indexed => unreachable!("EXPAND turns palettes into RGB(A)"),
    };
    (info.width, info.height, rgba)
}

fn to_square(w: u32, h: u32, rgba: &[u8]) -> (u32, Vec<u8>) {
    let side = w.max(h);
    let (ox, oy) = ((side - w) / 2, (side - h) / 2);
    let mut out = vec![0u8; (side * side * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let s = ((y * w + x) * 4) as usize;
            let d = (((y + oy) * side + x + ox) * 4) as usize;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    (side, out)
}

/// Pixel art: nearest neighbour when growing; when shrinking, average each block (weighted by
/// alpha so transparent pixels don't darken the edges).
fn resize(side: u32, rgba: &[u8], size: u32) -> Vec<u8> {
    let mut out = vec![0u8; (size * size * 4) as usize];
    for y in 0..size {
        for x in 0..size {
            let (x0, x1) = (x * side / size, ((x + 1) * side / size).max(x * side / size + 1));
            let (y0, y1) = (y * side / size, ((y + 1) * side / size).max(y * side / size + 1));
            let mut sum = [0u64; 4];
            let mut n = 0u64;
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let p = &rgba[((sy * side + sx) * 4) as usize..][..4];
                    let a = p[3] as u64;
                    for c in 0..3 {
                        sum[c] += p[c] as u64 * a;
                    }
                    sum[3] += a;
                    n += 1;
                }
            }
            let d = ((y * size + x) * 4) as usize;
            for c in 0..3 {
                out[d + c] = sum[c].checked_div(sum[3]).unwrap_or(0) as u8;
            }
            out[d + 3] = (sum[3] / n) as u8;
        }
    }
    out
}

fn encode_png(size: u32, rgba: &[u8]) -> Vec<u8> {
    let mut bytes = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut bytes, size, size);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().expect("png header");
        w.write_image_data(rgba).expect("png data");
    }
    bytes
}

/// An .ico holding PNG-compressed images (supported since Windows Vista).
fn ico_file(images: &[(u32, Vec<u8>)]) -> Vec<u8> {
    let mut out = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // type: icon
    out.extend_from_slice(&(images.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in images {
        let dim = if *size >= 256 { 0 } else { *size as u8 }; // 0 means 256
        out.extend_from_slice(&[dim, dim, 0, 0]);
        out.extend_from_slice(&1u16.to_le_bytes()); // colour planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in images {
        out.extend_from_slice(data);
    }
    out
}

#[cfg(windows)]
fn windows_resources(ico: &Path) {
    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico.to_str().expect("OUT_DIR is valid UTF-8"))
        .set("ProductName", "Lanternfall")
        .set("FileDescription", "Lanternfall")
        .set("OriginalFilename", "lanternfall.exe")
        .set("InternalName", "lanternfall");
    // A missing resource compiler only costs the icon: warn instead of failing the build.
    if let Err(e) = res.compile() {
        println!("cargo:warning=couldn't embed the Windows icon and version info: {e}");
    }
}

/// Cross-compiling for Windows from elsewhere: no resource compiler here, so no exe icon.
#[cfg(not(windows))]
fn windows_resources(_ico: &Path) {
    println!("cargo:warning=building for Windows on another OS: the .exe gets no icon or version info");
}
