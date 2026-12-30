//! backdrop.rs
//! Blurred album art behind the select and play screens.

use image::{Rgba, RgbaImage, imageops};

const WIDTH: f32 = 480.0;
const SCREEN_WIDTH: f32 = 1920.0; // the blur sizes are in pixels of a screen this wide

pub struct Look {
    pub blur: f32,
    pub saturate: f32,
    pub scale: f32,
    pub light: f32,
}

pub const IDLE: Look = Look {
    blur: 30.0,
    saturate: 1.1,
    scale: 1.3,
    light: 0.5,
};
pub const LEAVE: Look = Look {
    blur: 10.0,
    saturate: 1.0,
    scale: 1.05,
    light: 0.3,
};

pub struct Blurred {
    pub idle: RgbaImage,
    pub leave: RgbaImage,
}

fn blur(source: &RgbaImage, look: &Look) -> RgbaImage {
    let mut picture = imageops::blur(source, look.blur * WIDTH / SCREEN_WIDTH);
    if look.saturate != 1.0 {
        for Rgba([r, g, b, _]) in picture.pixels_mut() {
            let gray = 0.2126 * *r as f32 + 0.7152 * *g as f32 + 0.0722 * *b as f32;
            for channel in [r, g, b] {
                *channel = (gray + (*channel as f32 - gray) * look.saturate).clamp(0.0, 255.0) as u8;
            }
        }
    }
    picture
}

pub fn blur_album(album: &RgbaImage, aspect: f32) -> Blurred {
    let (w, h) = (WIDTH, (WIDTH / aspect).clamp(90.0, WIDTH * 2.0));
    let cover = (w / album.width() as f32).max(h / album.height() as f32);
    let (cw, ch) = ((w / cover) as u32, (h / cover) as u32);
    let (x, y) = (
        (album.width() - cw.min(album.width())) / 2,
        (album.height() - ch.min(album.height())) / 2,
    );
    let crop = imageops::crop_imm(album, x, y, cw.max(1), ch.max(1)).to_image();
    let small = imageops::resize(&crop, w as u32, h as u32, imageops::FilterType::Triangle);
    Blurred {
        idle: blur(&small, &IDLE),
        leave: blur(&small, &LEAVE),
    }
}
