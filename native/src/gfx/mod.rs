//! gfx/mod.rs
//! Drawing helpers over femtovg with the conventions of a 2D web canvas.

pub mod game;
pub mod gpu;
pub mod skin;

use femtovg::renderer::WGPURenderer;
use femtovg::rgb::RGBA8;
use femtovg::{
    Align, Canvas, Color, CompositeOperation, FontId, ImageFlags, ImageId, Paint, Path, PixelFormat, RenderTarget,
    Solidity,
};
use std::collections::HashMap;

pub type Cv = Canvas<WGPURenderer>;

pub const WHITE: Color = Color {
    r: 1.0,
    g: 1.0,
    b: 1.0,
    a: 1.0,
};
pub const BLACK: Color = Color {
    r: 0.0,
    g: 0.0,
    b: 0.0,
    a: 1.0,
};

pub fn hex(color: &str) -> Color {
    if color.len() == 4 {
        let digits: String = color[1..].chars().flat_map(|c| [c, c]).collect();
        return Color::hex(&digits);
    }
    Color::hex(color)
}

/// Draws an SVG so that its longer side is `size` pixels.
pub fn rasterize(svg: &[u8], size: f32) -> Option<image::RgbaImage> {
    let tree = resvg::usvg::Tree::from_data(svg, &Default::default(), &Default::default()).ok()?;
    let scale = size / tree.size().width().max(tree.size().height());
    let (w, h) = (tree.size().width() * scale, tree.size().height() * scale);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w.ceil() as u32, h.ceil() as u32)?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let (w, h) = (pixmap.width(), pixmap.height());
    let mut data = Vec::with_capacity(pixmap.data().len());
    for pixel in pixmap.pixels() {
        let color = pixel.demultiply();
        data.extend([color.red(), color.green(), color.blue(), color.alpha()]);
    }
    image::RgbaImage::from_raw(w, h, data)
}

/// A colour with an opacity from 0 to 1.
pub fn fade(mut color: Color, alpha: f32) -> Color {
    color.set_alphaf(alpha.clamp(0.0, 1.0) * color.a);
    color
}

pub fn white(alpha: f32) -> Color {
    fade(WHITE, alpha)
}

pub fn black(alpha: f32) -> Color {
    fade(BLACK, alpha)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Family {
    Montserrat,
    Metropolis,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Font {
    pub family: Family,
    pub weight: u16,
    pub size: f32,
    pub spacing: f32,
    pub italic: bool,
}

pub fn mont(weight: u16, size: f32) -> Font {
    Font {
        family: Family::Montserrat,
        weight,
        size,
        spacing: 0.0,
        italic: false,
    }
}

pub fn metro(weight: u16, size: f32) -> Font {
    Font {
        family: Family::Metropolis,
        ..mont(weight, size)
    }
}

impl Font {
    pub fn spaced(self, spacing: f32) -> Font {
        Font { spacing, ..self }
    }

    pub fn italic(self) -> Font {
        Font { italic: true, ..self }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Base {
    Top,
    Middle,
    Bottom,
    Alphabetic,
}

const EM_ASCENT: f32 = 0.794; // of the em square of Montserrat, which sets the canvas baselines
const EM_DESCENT: f32 = 0.206;

impl Base {
    fn shift(self, size: f32) -> f32 {
        match self {
            Base::Top => size * EM_ASCENT,
            Base::Middle => size * (EM_ASCENT - EM_DESCENT) / 2.0,
            Base::Bottom => -size * EM_DESCENT,
            Base::Alphabetic => 0.0,
        }
    }
}

/// An image with its size in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    pub id: ImageId,
    pub w: f32,
    pub h: f32,
}

pub struct Gfx {
    pub cv: Cv,
    pub w: f32,
    pub h: f32,
    /// Opacity of everything drawn, on top of `alpha`.
    pub opacity: f32,
    montserrat: Vec<FontId>,
    metropolis: Vec<(u16, FontId)>,
    icons: HashMap<(&'static str, u32), Picture>,
}

const MONTSERRAT: &[u8] = include_bytes!("../../assets/fonts/Montserrat.ttf");
const MONTSERRAT_EXT: &[u8] = include_bytes!("../../assets/fonts/Montserrat-Ext.ttf");
const PRETENDARD: &[u8] = include_bytes!("../../assets/fonts/Pretendard.ttf");
const METROPOLIS: [(u16, &[u8]); 5] = [
    (400, include_bytes!("../../assets/fonts/Metropolis-400.ttf")),
    (500, include_bytes!("../../assets/fonts/Metropolis-500.ttf")),
    (600, include_bytes!("../../assets/fonts/Metropolis-600.ttf")),
    (700, include_bytes!("../../assets/fonts/Metropolis-700.ttf")),
    (800, include_bytes!("../../assets/fonts/Metropolis-800.ttf")),
];

const MAX_FALLBACK_FONTS: usize = 8; // the length of femtovg's font list

fn system_fonts() -> Vec<Vec<u8>> {
    #[cfg(windows)]
    let paths: Vec<std::path::PathBuf> = {
        let root = std::env::var_os("WINDIR").map_or_else(|| "C:\\Windows".into(), std::path::PathBuf::from);
        ["YuGothM.ttc", "meiryo.ttc", "msgothic.ttc", "msyh.ttc", "seguisym.ttf"]
            .iter()
            .map(|name| root.join("Fonts").join(name))
            .collect()
    };
    #[cfg(not(windows))]
    let paths: Vec<std::path::PathBuf> = [
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/opentype/ipafont-gothic/ipag.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    ]
    .iter()
    .map(Into::into)
    .collect();
    paths.iter().filter_map(|path| std::fs::read(path).ok()).collect()
}

impl Gfx {
    pub fn new(renderer: WGPURenderer) -> Gfx {
        let mut cv = Canvas::new(renderer).expect("canvas");
        let mut montserrat: Vec<FontId> = [MONTSERRAT, MONTSERRAT_EXT, PRETENDARD]
            .iter()
            .map(|data| cv.add_font_mem(data).expect("embedded font"))
            .collect();
        montserrat.extend(system_fonts().iter().filter_map(|data| cv.add_font_mem(data).ok()));
        let metropolis = METROPOLIS
            .iter()
            .map(|(weight, data)| (*weight, cv.add_font_mem(data).expect("embedded font")))
            .collect();
        Gfx {
            cv,
            w: 1.0,
            h: 1.0,
            opacity: 1.0,
            montserrat,
            metropolis,
            icons: HashMap::new(),
        }
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.w = width as f32;
        self.h = height as f32;
        self.cv.set_size(width, height, 1.0);
        for (_, icon) in self.icons.drain() {
            self.cv.delete_image(icon.id);
        }
    }

    /* ---- Shapes ------------------------------------------------------------- */

    pub fn alpha(&mut self, alpha: f64) {
        self.cv.set_global_alpha(alpha.clamp(0.0, 1.0) as f32 * self.opacity);
    }

    /// Draws with an opacity shared by everything inside.
    pub fn faded(&mut self, opacity: f32, draw: impl FnOnce(&mut Gfx)) {
        let before = self.opacity;
        self.opacity = before * opacity.clamp(0.0, 1.0);
        self.cv.save();
        self.alpha(1.0);
        draw(self);
        self.cv.restore();
        self.opacity = before;
    }

    pub fn lighter(&mut self) {
        self.cv.global_composite_operation(CompositeOperation::Lighter);
    }

    pub fn saved(&mut self, draw: impl FnOnce(&mut Gfx)) {
        self.cv.save();
        draw(self);
        self.cv.restore();
    }

    pub fn fill(&mut self, path: &Path, paint: &Paint) {
        self.cv.fill_path(path, paint);
    }

    pub fn stroke(&mut self, path: &Path, paint: &Paint, width: f32) {
        self.cv.stroke_path(path, &paint.clone().with_line_width(width));
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, paint: &Paint) {
        let mut path = Path::new();
        path.rect(x, y, w, h);
        self.cv.fill_path(&path, paint);
    }

    pub fn round_rect(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, paint: &Paint) {
        let mut path = Path::new();
        path.rounded_rect(x, y, w, h, r);
        self.cv.fill_path(&path, paint);
    }

    pub fn round_rect_line(&mut self, x: f32, y: f32, w: f32, h: f32, r: f32, width: f32, paint: &Paint) {
        let mut path = Path::new();
        path.rounded_rect(x + width / 2.0, y + width / 2.0, w - width, h - width, r - width / 2.0);
        self.stroke(&path, paint, width);
    }

    pub fn circle(&mut self, x: f32, y: f32, r: f32, paint: &Paint) {
        let mut path = Path::new();
        path.circle(x, y, r);
        self.cv.fill_path(&path, paint);
    }

    pub fn ring(&mut self, x: f32, y: f32, r: f32, width: f32, paint: &Paint) {
        let mut path = Path::new();
        path.circle(x, y, r);
        self.stroke(&path, paint, width);
    }

    /* ---- Images ------------------------------------------------------------- */

    pub fn upload(&mut self, image: &image::RgbaImage) -> Option<Picture> {
        let pixels: Vec<RGBA8> = image
            .pixels()
            .map(|p| RGBA8::new(p.0[0], p.0[1], p.0[2], p.0[3]))
            .collect();
        let source = femtovg::imgref::Img::new(pixels.as_slice(), image.width() as usize, image.height() as usize);
        let id = self.cv.create_image(source, ImageFlags::GENERATE_MIPMAPS).ok()?;
        Some(Picture {
            id,
            w: image.width() as f32,
            h: image.height() as f32,
        })
    }

    pub fn delete(&mut self, picture: Picture) {
        self.cv.delete_image(picture.id);
    }

    pub fn image(&mut self, picture: Picture, x: f32, y: f32, w: f32, h: f32) {
        let mut path = Path::new();
        path.rect(x, y, w, h);
        self.image_in(picture, (x, y, w, h), &path);
    }

    /// Fills a path with an image stretched over `frame`.
    pub fn image_in(&mut self, picture: Picture, frame: (f32, f32, f32, f32), path: &Path) {
        let (x, y, w, h) = frame;
        self.cv.fill_path(path, &Paint::image(picture.id, x, y, w, h, 0.0, 1.0));
    }

    /// Fills a rounded rectangle with an image scaled to cover it.
    pub fn image_cover(&mut self, picture: Picture, x: f32, y: f32, w: f32, h: f32, r: f32) {
        let scale = (w / picture.w).max(h / picture.h);
        let (iw, ih) = (picture.w * scale, picture.h * scale);
        let mut path = Path::new();
        path.rounded_rect(x, y, w, h, r);
        self.image_in(picture, (x + (w - iw) / 2.0, y + (h - ih) / 2.0, iw, ih), &path);
    }

    /// Draws once into an image of its own.
    pub fn layer(&mut self, w: f32, h: f32, draw: impl FnOnce(&mut Gfx, f32, f32)) -> Option<Picture> {
        let (w, h) = (w.ceil().max(1.0), h.ceil().max(1.0));
        let id = self
            .cv
            .create_image_empty(
                w as usize,
                h as usize,
                PixelFormat::Rgba8,
                ImageFlags::PREMULTIPLIED | LAYER_FLIP,
            )
            .ok()?;
        let opacity = std::mem::replace(&mut self.opacity, 1.0);
        self.cv.save();
        self.cv.reset();
        self.cv.set_render_target(RenderTarget::Image(id));
        self.cv
            .clear_rect(0, 0, w as u32, h as u32, Color::rgbaf(0.0, 0.0, 0.0, 0.0));
        draw(self, w, h);
        self.cv.set_render_target(RenderTarget::Screen);
        self.cv.restore();
        self.opacity = opacity;
        Some(Picture { id, w, h })
    }

    /// A single colour SVG icon as a white mask, rasterised at `size` pixels.
    pub fn icon(&mut self, name: &'static str, svg: &'static [u8], size: f32) -> Option<Picture> {
        let size = size.round().max(1.0) as u32;
        if let Some(icon) = self.icons.get(&(name, size)) {
            return Some(*icon);
        }
        let picture = self.upload(&rasterize(svg, size as f32)?)?;
        self.icons.insert((name, size), picture);
        Some(picture)
    }

    /* ---- Text --------------------------------------------------------------- */

    fn font_paint(&self, font: Font, paint: &Paint) -> Paint {
        let mut paint = paint.clone();
        let mut ids = Vec::with_capacity(MAX_FALLBACK_FONTS);
        if font.family == Family::Metropolis {
            let nearest = self
                .metropolis
                .iter()
                .min_by_key(|(weight, _)| weight.abs_diff(font.weight));
            ids.extend(nearest.map(|(_, id)| *id));
        }
        ids.extend(self.montserrat.iter().copied());
        ids.truncate(MAX_FALLBACK_FONTS);
        paint.set_font(&ids);
        paint.set_font_weight(font.weight as f32);
        paint.set_font_size(font.size);
        paint.set_letter_spacing(font.spacing);
        if font.italic {
            paint.set_font_slant(12.0);
        }
        paint
    }

    pub fn measure(&self, text: &str, font: Font) -> f32 {
        let paint = self.font_paint(font, &Paint::color(WHITE));
        self.cv.measure_text(0.0, 0.0, text, &paint).map_or(0.0, |m| m.width())
    }

    pub fn text_paint(&mut self, text: &str, x: f32, y: f32, font: Font, align: Align, base: Base, paint: &Paint) {
        if text.is_empty() {
            return;
        }
        let paint = self.font_paint(font, paint).with_text_align(align);
        let _ = self.cv.fill_text(x, y + base.shift(font.size), text, &paint);
    }

    pub fn text(&mut self, text: &str, x: f32, y: f32, font: Font, align: Align, base: Base, color: Color) {
        self.text_paint(text, x, y, font, align, base, &Paint::color(color));
    }

    pub fn text_line(
        &mut self,
        text: &str,
        x: f32,
        y: f32,
        font: Font,
        align: Align,
        base: Base,
        width: f32,
        paint: &Paint,
    ) {
        let paint = self
            .font_paint(font, paint)
            .with_text_align(align)
            .with_line_width(width)
            .with_line_join(femtovg::LineJoin::Round);
        let _ = self.cv.stroke_text(x, y + base.shift(font.size), text, &paint);
    }

    /// The text cut to a width, ending in an ellipsis when it does not fit.
    pub fn fit(&self, text: &str, font: Font, width: f32) -> String {
        if self.measure(text, font) <= width {
            return text.to_string();
        }
        let mut end = text.len();
        while end > 0 {
            end = text[..end].char_indices().next_back().map_or(0, |(i, _)| i);
            let cut = format!("{}…", text[..end].trim_end());
            if self.measure(&cut, font) <= width {
                return cut;
            }
        }
        "…".to_string()
    }

    /// The text broken into lines at spaces, or anywhere in a word longer than a line.
    pub fn wrap(&self, text: &str, font: Font, width: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for paragraph in text.split('\n') {
            let mut line = String::new();
            for word in paragraph.split_inclusive(' ') {
                if self.measure(&format!("{line}{}", word.trim_end()), font) <= width {
                    line.push_str(word);
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line).trim_end().to_string());
                }
                for c in word.chars() {
                    line.push(c);
                    if self.measure(line.trim_end(), font) > width && line.chars().count() > 1 {
                        line.pop();
                        lines.push(std::mem::take(&mut line));
                        line.push(c);
                    }
                }
            }
            lines.push(line.trim_end().to_string());
        }
        lines
    }
}

const LAYER_FLIP: ImageFlags = ImageFlags::empty();

/// A clockwise arc from `a0` to `a1`, continuing the current sub-path like the canvas does.
pub fn arc(path: &mut Path, x: f64, y: f64, r: f64, a0: f64, a1: f64) {
    path.arc(x as f32, y as f32, r as f32, a0 as f32, a1 as f32, Solidity::Hole);
}
