//! Low-level painting helpers that egui does not have out of the box:
//! gradients (rounded rects filled with a tiny linear-filtered texture), soft radial blobs and glows.
//! Everything returns `Shape`s so a widget can paint its background after its content is laid out.

use egui::{
    epaint::RectShape, Color32, ColorImage, Context, CornerRadius, Id, Pos2, Rect, Shape, Stroke, StrokeKind,
    TextureHandle, TextureId, TextureOptions,
};

/// Linear interpolation of two colors (premultiplied, gamma space: what the eye expects for UI gradients).
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0.0, 1.0))
}

/// Same color with alpha `a` (0..=1), color channels kept.
pub fn alpha(c: Color32, a: f32) -> Color32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    Color32::from_rgba_unmultiplied(r, g, b, (a.clamp(0.0, 1.0) * 255.0) as u8)
}

/// Hex `0xRRGGBB` to opaque color.
pub const fn hex(rgb: u32) -> Color32 {
    Color32::from_rgb((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8)
}

/// Color from hue (0..1), saturation and value (HSV), for holographic hue shifts.
pub fn hsv(h: f32, s: f32, v: f32) -> Color32 {
    let h = h.rem_euclid(1.0) * 6.0;
    let c = v * s;
    let x = c * (1.0 - ((h % 2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = v - c;
    Color32::from_rgb(((r + m) * 255.0) as u8, ((g + m) * 255.0) as u8, ((b + m) * 255.0) as u8)
}

/// Texture of `w`×`h` texels, cached in egui memory by its colors.
fn grid_texture(ctx: &Context, w: usize, h: usize, px: &[Color32]) -> TextureId {
    let id = Id::unique(("ui_kit_grad", w, h, px));
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t.id();
    }
    let t = ctx.load_texture("ui_kit_grad", ColorImage::new([w, h], px.to_vec()), TextureOptions::LINEAR);
    let tid = t.id();
    ctx.data_mut(|d| d.insert_temp(id, t));
    tid
}

/// UV rect that maps the rect corners onto texel centers, so a 2-texel texture gives an exact linear ramp.
fn center_uv(w: usize, h: usize) -> Rect {
    let (hx, hy) = (0.5 / w as f32, 0.5 / h as f32);
    Rect::from_min_max(Pos2::new(hx, hy), Pos2::new(1.0 - hx, 1.0 - hy))
}

/// Gradient description.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grad<'a> {
    /// Top to bottom through the stops.
    Vertical(&'a [Color32]),
    /// Left to right through the stops.
    Horizontal(&'a [Color32]),
    /// Four corners: top-left, top-right, bottom-left, bottom-right.
    Corners([Color32; 4]),
}

/// Rounded rect filled with a gradient.
pub fn gradient_rect(ctx: &Context, rect: Rect, radius: impl Into<CornerRadius>, g: Grad<'_>) -> Shape {
    let (w, h, px): (usize, usize, Vec<Color32>) = match g {
        Grad::Vertical(s) => (2, s.len().max(2), s.iter().flat_map(|c| [*c, *c]).collect()),
        Grad::Horizontal(s) => (s.len().max(2), 2, s.iter().chain(s.iter()).copied().collect()),
        Grad::Corners(c) => (2, 2, c.to_vec()),
    };
    let px = if px.len() < w * h { vec![px[0]; w * h] } else { px };
    let tex = grid_texture(ctx, w, h, &px);
    Shape::Rect(RectShape::filled(rect, radius, Color32::WHITE).with_texture(tex, center_uv(w, h)))
}

/// White radial falloff texture (alpha = smooth bump), tinted by the fill color when painted.
fn radial_texture(ctx: &Context) -> TextureId {
    const N: usize = 64;
    let id = Id::unique("ui_kit_radial");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t.id();
    }
    let mut px = Vec::with_capacity(N * N);
    for y in 0..N {
        for x in 0..N {
            let dx = (x as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let dy = (y as f32 + 0.5) / N as f32 * 2.0 - 1.0;
            let d = (dx * dx + dy * dy).sqrt().min(1.0);
            let a = (1.0 - d * d).powi(2); // smooth, no visible edge
            px.push(Color32::from_white_alpha((a * 255.0) as u8));
        }
    }
    let t = ctx.load_texture("ui_kit_radial", ColorImage::new([N, N], px), TextureOptions::LINEAR);
    let tid = t.id();
    ctx.data_mut(|d| d.insert_temp(id, t));
    tid
}

/// Soft colored light spot (aurora blobs, glows under buttons). `rect` is the full extent of the light.
pub fn blob(ctx: &Context, rect: Rect, color: Color32) -> Shape {
    let tex = radial_texture(ctx);
    Shape::Rect(
        RectShape::filled(rect, 0, color)
            .with_texture(tex, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0))),
    )
}

/// Glow around a rect: a light spot a bit larger than the rect.
pub fn glow(ctx: &Context, rect: Rect, spread: f32, color: Color32) -> Shape {
    blob(ctx, rect.expand2(egui::vec2(spread * 1.6, spread * 1.6)), color)
}

/// Soft drop shadow.
pub fn shadow(rect: Rect, radius: f32, offset: [i8; 2], blur: u8, spread: u8, color: Color32) -> Shape {
    Shape::Rect(egui::Shadow { offset, blur, spread, color }.as_shape(rect, radius))
}

/// Plain rounded rect with fill and stroke inside the rect.
pub fn rect(rect: Rect, radius: f32, fill: Color32, stroke: Stroke) -> Shape {
    Shape::Rect(RectShape::new(rect, radius, fill, stroke, StrokeKind::Inside))
}

/// Rounded outline only.
pub fn outline(r: Rect, radius: f32, stroke: Stroke) -> Shape {
    rect(r, radius, Color32::TRANSPARENT, stroke)
}

/// Tiny deterministic pseudo-random number in 0..1 (stars, noise) without a dependency.
pub fn rand01(seed: u32) -> f32 {
    let mut x = seed.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15;
    x = x.wrapping_mul(0x2C1B_3C6D);
    x ^= x >> 12;
    x = x.wrapping_mul(0x297A_2D39);
    x ^= x >> 15;
    (x & 0x00FF_FFFF) as f32 / 0x0100_0000 as f32
}
