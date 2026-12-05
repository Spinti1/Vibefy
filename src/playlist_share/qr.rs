use image::{Rgba, RgbaImage};
use qrcode::{Color, EcLevel, QrCode};

const QUIET: u32 = 4;
const MODULE: u32 = 6;
const WHITE: Rgba<u8> = Rgba([255, 255, 255, 255]);
const NAVY: Rgba<u8> = Rgba([5, 24, 35, 255]);

pub fn render(url: &str) -> qrcode::types::QrResult<RgbaImage> {
    let code = QrCode::with_error_correction_level(url.as_bytes(), EcLevel::H)?;
    let width = code.width() as u32;
    let extent = (width + 2 * QUIET) * MODULE;
    let mut pixels = RgbaImage::from_pixel(extent, extent, WHITE);

    // Keep full squares and the original finder patterns. Vary only the dark
    // ink so each module remains well separated from the white background.
    for (index, symbol) in code.into_colors().into_iter().enumerate() {
        if symbol != Color::Dark {
            continue;
        }
        let x = index as u32 % width;
        let y = index as u32 / width;
        let finder = (x < 7 && (y < 7 || y >= width - 7)) || (x >= width - 7 && y < 7);
        let shade = (x + y) * 24 / (2 * width);
        let ink = if finder {
            NAVY
        } else {
            Rgba([7, 29 + shade as u8, 42 + shade as u8, 255])
        };
        square(
            &mut pixels,
            (x + QUIET) * MODULE,
            (y + QUIET) * MODULE,
            MODULE,
            ink,
        );
    }

    // The small, grid-aligned centre badge uses only a fraction of the
    // repair budget and leaves all three corners and the timing lines intact.
    let badge_modules = (width / 5).clamp(3, 9) | 1;
    let start = QUIET + (width - badge_modules) / 2;
    square(
        &mut pixels,
        start * MODULE,
        start * MODULE,
        badge_modules * MODULE,
        WHITE,
    );
    let logo_size = (badge_modules - 2) * MODULE;
    let logo = RgbaImage::from_raw(
        logo_size,
        logo_size,
        crate::util::app_icon_rgba(logo_size as usize),
    )
    .expect("Vibefy icon has the requested dimensions");
    let offset = i64::from((start + 1) * MODULE);
    image::imageops::overlay(&mut pixels, &logo, offset, offset);
    Ok(pixels)
}

fn square(pixels: &mut RgbaImage, x: u32, y: u32, size: u32, color: Rgba<u8>) {
    for row in y..y + size {
        for column in x..x + size {
            pixels.put_pixel(column, row, color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branded_code_preserves_four_blank_modules_and_the_finders() {
        let qr =
            render("https://vibefy-neon.vercel.app/web#share=0123456789abcdef0123456789abcdef")
                .unwrap();
        let quiet = QUIET * MODULE;
        let end = qr.width() - quiet;
        for (x, y, pixel) in qr.enumerate_pixels() {
            if x < quiet || y < quiet || x >= end || y >= end {
                assert_eq!(*pixel, WHITE);
            }
        }
        assert_eq!(*qr.get_pixel(quiet, quiet), NAVY);
        assert_eq!(*qr.get_pixel(end - 1, quiet), NAVY);
        assert_eq!(*qr.get_pixel(quiet, end - 1), NAVY);
        assert!(qr.pixels().any(|pixel| pixel[1] > 140 && pixel[0] < 170));
    }
}
