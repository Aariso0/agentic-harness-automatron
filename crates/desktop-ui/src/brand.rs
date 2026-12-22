use crate::status::VisualState;
use image::{ImageFormat, RgbaImage};
use std::io::Cursor;

#[derive(Debug, thiserror::Error)]
pub enum BrandError {
    #[error("brand image could not be decoded: {0}")]
    Decode(#[from] image::ImageError),
    #[error("brand image has no visible content")]
    Empty,
}

pub fn tray_icon(source: &[u8], size: u32, tint: Option<[u8; 3]>) -> Result<Vec<u8>, BrandError> {
    let source = image::load_from_memory_with_format(source, ImageFormat::Png)?.to_rgba8();
    let (width, height) = source.dimensions();
    if width == 0 || height == 0 {
        return Err(BrandError::Empty);
    }

    let background = *source.get_pixel(0, 0);
    let mut masked = RgbaImage::new(width, height);
    for (x, y, pixel) in source.enumerate_pixels() {
        let delta = (pixel[0] as i32 - background[0] as i32).unsigned_abs()
            + (pixel[1] as i32 - background[1] as i32).unsigned_abs()
            + (pixel[2] as i32 - background[2] as i32).unsigned_abs();
        let alpha = delta.saturating_sub(30).saturating_mul(8).min(255) as u8;
        let color = tint.unwrap_or([pixel[0], pixel[1], pixel[2]]);
        masked.put_pixel(x, y, image::Rgba([color[0], color[1], color[2], alpha]));
    }

    let (left, top, right, bottom) = content_bounds(&masked).ok_or(BrandError::Empty)?;
    let cropped = image::imageops::crop_imm(&masked, left, top, right - left + 1, bottom - top + 1)
        .to_image();

    let margin = if size > 4 { 1 } else { 0 };
    let available = size.saturating_sub(margin * 2).max(1);
    let scale =
        (available as f32 / cropped.width() as f32).min(available as f32 / cropped.height() as f32);
    let target_width = ((cropped.width() as f32 * scale).round() as u32).max(1);
    let target_height = ((cropped.height() as f32 * scale).round() as u32).max(1);
    let resized = image::imageops::resize(
        &cropped,
        target_width,
        target_height,
        image::imageops::FilterType::Lanczos3,
    );

    let mut canvas = RgbaImage::new(size, size);
    let offset_x = (size - target_width) / 2;
    let offset_y = (size - target_height) / 2;
    for (x, y, pixel) in resized.enumerate_pixels() {
        canvas.put_pixel(x + offset_x, y + offset_y, *pixel);
    }

    let mut bytes = Vec::new();
    canvas.write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)?;
    Ok(bytes)
}

fn content_bounds(image: &RgbaImage) -> Option<(u32, u32, u32, u32)> {
    let mut left = u32::MAX;
    let mut top = u32::MAX;
    let mut right = 0;
    let mut bottom = 0;
    let mut found = false;
    for (x, y, pixel) in image.enumerate_pixels() {
        if pixel[3] > 16 {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
            found = true;
        }
    }
    found.then_some((left, top, right, bottom))
}

pub fn data_url(png: &[u8]) -> String {
    format!("data:image/png;base64,{}", base64_encode(png))
}

fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[((triple >> 18) & 0x3f) as usize] as char);
        out.push(ALPHABET[((triple >> 12) & 0x3f) as usize] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[((triple >> 6) & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[(triple & 0x3f) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

pub fn tooltip(state: VisualState, detail: Option<&str>) -> String {
    match detail {
        Some(detail) if !detail.is_empty() => {
            format!("Automatron · {} · {detail}", state.label())
        }
        _ => format!("Automatron · {}", state.label()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: &[u8] = include_bytes!("../../../assets/logo.png");
    const BLUE: &[u8] = include_bytes!("../../../assets/logo_blue.png");

    fn decoded(png: &[u8]) -> RgbaImage {
        image::load_from_memory_with_format(png, ImageFormat::Png)
            .expect("png")
            .to_rgba8()
    }

    fn opaque_average(image: &RgbaImage) -> [u64; 3] {
        let mut totals = [0_u64; 3];
        let mut count = 0_u64;
        for pixel in image.pixels() {
            if pixel[3] > 128 {
                totals[0] += pixel[0] as u64;
                totals[1] += pixel[1] as u64;
                totals[2] += pixel[2] as u64;
                count += 1;
            }
        }
        if count == 0 {
            return [0, 0, 0];
        }
        [totals[0] / count, totals[1] / count, totals[2] / count]
    }

    #[test]
    fn test_ac11_icons_are_transparent_square_and_non_empty() {
        for source in [RED, BLUE] {
            let png = tray_icon(source, 32, None).expect("icon");
            let image = decoded(&png);
            assert_eq!(image.dimensions(), (32, 32));
            assert_eq!(image.get_pixel(0, 0)[3], 0);
            assert_eq!(image.get_pixel(31, 0)[3], 0);
            assert_eq!(image.get_pixel(0, 31)[3], 0);
            assert_eq!(image.get_pixel(31, 31)[3], 0);
            let visible = image.pixels().filter(|pixel| pixel[3] > 128).count();
            assert!(visible > 40, "icon has {visible} visible pixels");
        }
    }

    #[test]
    fn test_ac11_red_and_blue_icons_differ() {
        let red = opaque_average(&decoded(&tray_icon(RED, 32, None).expect("red")));
        let blue = opaque_average(&decoded(&tray_icon(BLUE, 32, None).expect("blue")));
        assert!(red[0] > red[2], "red icon average {red:?}");
        assert!(blue[2] > blue[0], "blue icon average {blue:?}");
        assert_ne!(red, blue);
    }

    #[test]
    fn test_ac11_grey_tint_is_neutral() {
        let grey = opaque_average(&decoded(
            &tray_icon(RED, 32, Some([154, 154, 160])).expect("grey"),
        ));
        assert!(grey[0].abs_diff(grey[1]) <= 2, "grey average {grey:?}");
        assert!(grey[1].abs_diff(grey[2]) <= 8, "grey average {grey:?}");
    }

    #[test]
    fn test_ac11_tooltip_carries_label_and_detail() {
        assert_eq!(
            tooltip(VisualState::Working, Some("started read_audit_log")),
            "Automatron · Working · started read_audit_log"
        );
        assert_eq!(
            tooltip(VisualState::Offline, None),
            "Automatron · Harness offline"
        );
    }

    #[test]
    fn test_data_url_round_trips_base64() {
        assert_eq!(base64_encode(b"Man"), "TWFu");
        assert_eq!(base64_encode(b"Ma"), "TWE=");
        assert_eq!(base64_encode(b"M"), "TQ==");
        assert!(data_url(b"Man").starts_with("data:image/png;base64,"));
    }
}
