//! Pure-Rust Wi-Fi QR PNG generation (`qrcode` + `image`, zero native DLLs).

use std::io::Cursor;

use image::{DynamicImage, ImageFormat, Rgba, RgbaImage};
use qrcode::{Color, QrCode};

#[derive(Debug, thiserror::Error)]
pub enum QrExportError {
    #[error("failed to encode Wi-Fi QR payload: {0}")]
    Encode(String),
    #[error("failed to encode PNG image: {0}")]
    Image(#[from] image::ImageError),
}

/// Renders a QR code PNG with a 4-module quiet zone on an opaque white background.
pub fn qr_png_bytes(payload: &str) -> Result<Vec<u8>, QrExportError> {
    let code = QrCode::new(payload.as_bytes()).map_err(|e| QrExportError::Encode(e.to_string()))?;
    let modules = code.width();
    let quiet = 4usize;
    let total_modules = modules + quiet * 2;
    let scale = (256usize / total_modules).clamp(4, 16);
    let px = total_modules * scale;

    let mut img = RgbaImage::from_pixel(px as u32, px as u32, Rgba([255, 255, 255, 255]));
    for y in 0..modules {
        for x in 0..modules {
            if code[(x, y)] == Color::Dark {
                for dy in 0..scale {
                    for dx in 0..scale {
                        let ix = ((x + quiet) * scale + dx) as u32;
                        let iy = ((y + quiet) * scale + dy) as u32;
                        img.put_pixel(ix, iy, Rgba([17, 24, 39, 255]));
                    }
                }
            }
        }
    }

    let mut cursor = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(img).write_to(&mut cursor, ImageFormat::Png)?;
    Ok(cursor.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;
    use speed_network_watch_core::wifi_qr::{wifi_qr_payload, WifiSecurity};

    #[test]
    fn renders_valid_png_signature() {
        let secret = speed_network_watch_core::secret::SecretString::new("p@ss;word");
        let payload = wifi_qr_payload("HomeNet", Some(&secret), WifiSecurity::Wpa, false);
        let png = qr_png_bytes(&payload).expect("valid QR PNG");
        assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
        assert!(png.len() > 200);
    }
}
