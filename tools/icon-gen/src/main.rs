//! SVG → PNG/ICO icon generator for ZexArch.
//!
//! Usage: `cargo run -p zex-icon-gen -- <input.svg> <output-dir>`
//!
//! Renders the SVG at every size of the design-spec PNG ladder, writes a
//! multi-size `icon.ico`, and adds the Tauri icon conventions
//! (`128x128@2x.png`, `icon.png`). Everything is pure Rust: no external
//! processes, no network.

use std::io::Cursor;
use std::path::Path;
use std::process::ExitCode;

/// PNG ladder and ICO frames required by the design spec (§16.1).
const SIZES: [u32; 7] = [16, 24, 32, 48, 64, 128, 256];

/// Size of the Tauri `icon.png` master.
const LARGE_ICON: u32 = 1024;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

/// Sizes of the PNG ladder, in ascending order.
fn parse_sizes() -> [u32; 7] {
    SIZES
}

/// Renders the SVG document into a square RGBA pixmap of `size` pixels.
fn render_svg(svg: &[u8], size: u32) -> Result<tiny_skia::Pixmap> {
    let tree = resvg::usvg::Tree::from_data(svg, &resvg::usvg::Options::default())?;
    let source = tree.size();
    let scale = size as f32 / source.width().max(source.height());
    let mut pixmap =
        tiny_skia::Pixmap::new(size, size).ok_or("failed to allocate a square pixmap")?;
    resvg::render(
        &tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok(pixmap)
}

/// Encodes a premultiplied pixmap as an 8-bit RGBA PNG.
fn encode_png(pixmap: &tiny_skia::Pixmap) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, pixmap.width(), pixmap.height());
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&straight_rgba(pixmap))?;
    }
    Ok(out)
}

/// Converts tiny-skia's premultiplied RGBA into straight (non-premultiplied)
/// RGBA, which is what PNG stores.
fn straight_rgba(pixmap: &tiny_skia::Pixmap) -> Vec<u8> {
    let mut rgba = Vec::with_capacity(pixmap.data().len());
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        rgba.extend_from_slice(&[color.red(), color.green(), color.blue(), color.alpha()]);
    }
    rgba
}

/// Packs the given PNG payloads into a single multi-size ICO file.
///
/// `(declared_size, png_bytes)` pairs are encoded in the order given.
fn ico_from_pngs(pngs: &[(u32, Vec<u8>)]) -> Result<Vec<u8>> {
    let mut icon_dir = ico::IconDir::new(ico::ResourceType::Icon);
    for (size, png) in pngs {
        let image = ico::IconImage::read_png(Cursor::new(png))?;
        if image.width() != *size || image.height() != *size {
            return Err(format!(
                "PNG frame is {}x{}, expected {size}x{size}",
                image.width(),
                image.height()
            )
            .into());
        }
        icon_dir.add_entry(ico::IconDirEntry::encode(&image)?);
    }

    let mut out = Vec::new();
    icon_dir.write(&mut out)?;
    Ok(out)
}

/// Renders `svg_path` into `out_dir`, creating the directory tree if needed.
fn run(svg_path: &Path, out_dir: &Path) -> Result<()> {
    let svg = std::fs::read(svg_path)?;
    std::fs::create_dir_all(out_dir)?;

    let mut pngs = Vec::with_capacity(SIZES.len());
    for size in parse_sizes() {
        let png = encode_png(&render_svg(&svg, size)?)?;
        std::fs::write(out_dir.join(format!("{size}x{size}.png")), &png)?;
        pngs.push((size, png));
    }

    std::fs::write(out_dir.join("icon.ico"), ico_from_pngs(&pngs)?)?;

    // Tauri conventions. `32x32.png` and `128x128.png` come from the ladder
    // above; these two are the extra frames Tauri expects.
    let master = encode_png(&render_svg(&svg, LARGE_ICON)?)?;
    std::fs::write(out_dir.join("icon.png"), master)?;
    let double = pngs
        .last()
        .map(|(_, png)| png)
        .ok_or("PNG ladder is empty")?;
    std::fs::write(out_dir.join("128x128@2x.png"), double)?;

    Ok(())
}

fn main() -> ExitCode {
    let mut args = std::env::args_os().skip(1);
    let (Some(svg), Some(out_dir), None) = (args.next(), args.next(), args.next()) else {
        eprintln!("usage: zex-icon-gen <input.svg> <output-dir>");
        return ExitCode::from(2);
    };

    match run(Path::new(&svg), Path::new(&out_dir)) {
        Ok(()) => {
            println!("zex-icon-gen: wrote icons to {}", out_dir.to_string_lossy());
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("zex-icon-gen: {error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_sizes_returns_the_png_ladder() {
        assert_eq!(parse_sizes(), [16, 24, 32, 48, 64, 128, 256]);
    }

    #[test]
    fn ico_has_the_expected_header_and_entry_count() {
        let pngs: Vec<(u32, Vec<u8>)> = parse_sizes()
            .iter()
            .map(|&size| (size, solid_png(size)))
            .collect();
        let ico = ico_from_pngs(&pngs).unwrap();

        assert_eq!(&ico[..4], &[0x00, 0x00, 0x01, 0x00]);
        assert_eq!(u16::from_le_bytes([ico[4], ico[5]]), 7);
    }

    #[test]
    fn ico_entries_cover_every_ladder_size() {
        let pngs: Vec<(u32, Vec<u8>)> = parse_sizes()
            .iter()
            .map(|&size| (size, solid_png(size)))
            .collect();
        let ico = ico_from_pngs(&pngs).unwrap();

        let entries = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        let mut sizes = Vec::with_capacity(entries);
        for entry in 0..entries {
            let offset = 6 + entry * 16;
            let width = ico_dimension(ico[offset]);
            let height = ico_dimension(ico[offset + 1]);
            assert_eq!(width, height);
            sizes.push(width);
        }

        assert_eq!(sizes, parse_sizes().to_vec());
    }

    #[test]
    fn run_creates_nested_output_and_tauri_conventions() {
        let temp = tempfile::tempdir().unwrap();
        let svg = temp.path().join("icon.svg");
        std::fs::write(
            &svg,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" viewBox="0 0 8 8">
  <rect width="8" height="8" fill="#171B21"/>
</svg>"##,
        )
        .unwrap();
        let out_dir = temp.path().join("nested").join("deeper").join("icons");

        run(&svg, &out_dir).unwrap();

        let expected_files = parse_sizes()
            .into_iter()
            .map(|size| format!("{size}x{size}.png"))
            .chain([
                "icon.ico".into(),
                "icon.png".into(),
                "128x128@2x.png".into(),
            ]);
        for name in expected_files {
            let path = out_dir.join(&name);
            assert!(path.is_file(), "missing {}", path.display());
            assert!(
                std::fs::metadata(&path).unwrap().len() > 0,
                "empty {}",
                path.display()
            );
        }
    }

    /// Decodes an ICO directory width/height byte (0 means 256).
    fn ico_dimension(byte: u8) -> u32 {
        if byte == 0 {
            256
        } else {
            u32::from(byte)
        }
    }

    /// Encodes a solid RGBA PNG used as fixture input for the ICO tests.
    fn solid_png(size: u32) -> Vec<u8> {
        let mut out = Vec::new();
        {
            let mut encoder = png::Encoder::new(&mut out, size, size);
            encoder.set_color(png::ColorType::Rgba);
            encoder.set_depth(png::BitDepth::Eight);
            let mut writer = encoder.write_header().unwrap();
            let data = vec![0x80_u8; (size * size * 4) as usize];
            writer.write_image_data(&data).unwrap();
        }
        out
    }
}
