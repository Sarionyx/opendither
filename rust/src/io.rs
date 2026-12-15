//! Reading and writing images for the CLI and the desktop app.
use crate::engine::{DitherResult, Image};
use std::path::Path;

/// Refuse images over ~89 megapixels (Pillow's decompression-bomb limit): a tiny file can
/// otherwise expand to gigabytes.
pub const MAX_PIXELS: u64 = 89_478_485;

pub fn load(path: &Path) -> Result<Image, String> {
    let reader = || image::ImageReader::open(path).and_then(|r| r.with_guessed_format()).map_err(|e| e.to_string());
    let (w, h) = reader()?.into_dimensions().map_err(|e| e.to_string())?;
    if w as u64 * h as u64 > MAX_PIXELS {
        return Err(format!("image is too large ({w}x{h}, max {MAX_PIXELS} pixels)"));
    }
    let rgba = reader()?.decode().map_err(|e| e.to_string())?.to_rgba8();
    Ok(Image { width: rgba.width() as usize, height: rgba.height() as usize, data: rgba.into_raw() })
}

/// Nearest-neighbour upscale for export.
pub fn upscale(img: &Image, k: usize) -> Image {
    if k <= 1 {
        return img.clone();
    }
    let (w, h) = (img.width * k, img.height * k);
    let mut data = vec![0u8; w * h * 4];
    for y in 0..h {
        for x in 0..w {
            let s = ((y / k) * img.width + x / k) * 4;
            data[(y * w + x) * 4..][..4].copy_from_slice(&img.data[s..s + 4]);
        }
    }
    Image { width: w, height: h, data }
}

/// Saves a result: `.txt` writes the ASCII text, any image extension writes pixels.
pub fn save(res: &DitherResult, path: &Path, scale: usize) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    if ext == "txt" {
        let text = res.text.as_ref().ok_or("only ASCII recipes (ascii: true) can be saved as .txt")?;
        return std::fs::write(path, format!("{text}\n")).map_err(|e| e.to_string());
    }
    if ext == "svg" {
        return std::fs::write(path, crate::engine::to_svg(&upscale(&res.image, scale))).map_err(|e| e.to_string());
    }
    save_image(&upscale(&res.image, scale), path)
}

pub fn save_image(img: &Image, path: &Path) -> Result<(), String> {
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let buf = image::RgbaImage::from_raw(img.width as u32, img.height as u32, img.data.clone()).ok_or("bad image")?;
    let dynimg = image::DynamicImage::ImageRgba8(buf);
    let out = if matches!(ext.as_str(), "jpg" | "jpeg" | "bmp") { image::DynamicImage::ImageRgb8(dynimg.to_rgb8()) } else { dynimg };
    out.save(path).map_err(|e| e.to_string())
}
