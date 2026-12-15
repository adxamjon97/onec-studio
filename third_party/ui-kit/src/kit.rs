//! A style ("kit"): palette for light and dark mode plus the shape language.
//! The same widgets (`widgets.rs`) draw themselves differently depending on the kit.

use crate::paint::{self, alpha, blob, gradient_rect, mix, Grad};
use egui::{pos2, vec2, Color32, Context, Rect, Shape, Stroke};

/// Light or dark variant of a style.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default)]
pub enum Mode {
    #[default]
    Dark,
    Light,
}

impl Mode {
    pub fn is_dark(self) -> bool {
        self == Mode::Dark
    }
}

/// Window background.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Backdrop {
    /// Flat color (`bg[0]`).
    Solid,
    /// Four-corner gradient (`bg`).
    Gradient,
    /// Gradient with large soft color blobs that drift slowly (liquid glass, aurora).
    Blobs,
    /// Gradient + stars + aurora bands (cosmic).
    Cosmic,
    /// Dark gradient + perspective grid + horizon glow (neon / cyber).
    Grid,
    /// Gradient + iridescent sheen sweeping across (holographic).
    Holo,
}

/// How panels, cards and secondary controls look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Surface {
    /// Translucent layer with a bright rim and a top sheen (liquid glass).
    Glass,
    /// More opaque frosted layer with soft shadow (glassmorphism).
    Frosted,
    /// Flat fill + hairline (minimal, bento).
    Flat,
    /// Same color as the background, extruded by two shadows (neumorphism).
    Neu,
    /// Puffy pastel volume with colored shadow and inner highlight (claymorphism).
    Clay,
    /// Thick black outline and hard offset shadow (neubrutalism).
    Brutal,
    /// Brushed metal gradient (chrome / liquid metal).
    Chrome,
    /// Dark fill with glowing neon outline.
    Neon,
    /// Fill with an animated iridescent border.
    Holo,
}

/// How the primary (accent) button and active states look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Accent {
    /// Solid accent color.
    Solid,
    /// Horizontal gradient `accent` → `accent2` with a soft colored glow.
    Gradient,
    /// Outline + glow, text in accent color (neon).
    Neon,
    /// Hue-shifting rainbow gradient (holographic).
    Holo,
    /// Metal gradient (chrome).
    Metal,
}

/// Colors of one mode.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Palette {
    /// Background corners: top-left, top-right, bottom-left, bottom-right.
    pub bg: [Color32; 4],
    /// Up to three blob / aurora colors.
    pub blobs: [Color32; 3],
    /// Surface fill.
    pub surface: Color32,
    /// Surface outline.
    pub line: Color32,
    pub text: Color32,
    pub text_dim: Color32,
    pub accent: Color32,
    pub accent2: Color32,
    /// Text on accent fills.
    pub on_accent: Color32,
    /// Shadow color (neumorphism: dark side).
    pub shade: Color32,
    /// Highlight color (neumorphism: light side, glass rim).
    pub light: Color32,
}

/// A complete style.
#[derive(Clone, Debug, PartialEq)]
pub struct Kit {
    /// Stable identifier, e.g. `liquid_glass`.
    pub id: &'static str,
    /// Title shown under the sample.
    pub name: &'static str,
    /// One line about the style (Uzbek).
    pub about: &'static str,
    /// Where the style comes from (trend name / reference products).
    pub source: &'static str,
    pub dark: Palette,
    pub light: Palette,
    pub backdrop: Backdrop,
    pub surface: Surface,
    pub accent: Accent,
    /// Corner radius of panels; controls use a share of it.
    pub radius: f32,
    /// Outline width.
    pub stroke: f32,
    /// Text in controls is bold-ish (larger) for brutal / clay styles.
    pub heavy_text: bool,
}

impl Kit {
    pub fn pal(&self, mode: Mode) -> &Palette {
        match mode {
            Mode::Dark => &self.dark,
            Mode::Light => &self.light,
        }
    }

    /// Radius of a control of height `h`: pill for round styles, panel radius otherwise.
    pub fn control_radius(&self, h: f32) -> f32 {
        self.radius.min(h * 0.5)
    }

    /// Set egui's global visuals so stock widgets (text edit, scroll bars, menus) fit the kit.
    pub fn apply(&self, ctx: &Context, mode: Mode) {
        ctx.set_visuals(self.visuals(mode));
    }

    /// egui visuals for the kit.
    pub fn visuals(&self, mode: Mode) -> egui::Visuals {
        let p = self.pal(mode);
        let mut v = if mode.is_dark() { egui::Visuals::dark() } else { egui::Visuals::light() };
        let r = egui::CornerRadius::from(self.radius.min(12.0));
        v.override_text_color = Some(p.text);
        v.panel_fill = p.bg[0];
        v.window_fill = mix(p.bg[0], p.surface.to_opaque(), 0.5);
        v.window_stroke = Stroke::new(self.stroke, p.line);
        v.window_corner_radius = egui::CornerRadius::from(self.radius);
        v.extreme_bg_color = mix(p.bg[0], p.text, 0.06);
        v.faint_bg_color = mix(p.bg[0], p.text, 0.03);
        v.hyperlink_color = p.accent;
        v.selection.bg_fill = alpha(p.accent, 0.35);
        v.selection.stroke = Stroke::new(1.0, p.accent);
        for (w, k) in [
            (&mut v.widgets.inactive, 0.06),
            (&mut v.widgets.hovered, 0.12),
            (&mut v.widgets.active, 0.18),
            (&mut v.widgets.open, 0.12),
        ] {
            w.bg_fill = mix(p.bg[0], p.text, k);
            w.weak_bg_fill = w.bg_fill;
            w.bg_stroke = Stroke::new(self.stroke, p.line);
            w.fg_stroke = Stroke::new(1.5, p.text);
            w.corner_radius = r;
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(self.stroke, p.line);
        v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_dim);
        v.widgets.noninteractive.corner_radius = r;
        v
    }

    /// Paint the backdrop into `rect`. `t` is time in seconds (for slow drift); pass 0 for a still picture.
    pub fn backdrop(&self, ctx: &Context, rect: Rect, mode: Mode, t: f32) -> Vec<Shape> {
        let p = self.pal(mode);
        let mut out = vec![];
        match self.backdrop {
            Backdrop::Solid => out.push(paint::rect(rect, 0.0, p.bg[0], Stroke::NONE)),
            _ => out.push(gradient_rect(ctx, rect, 0, Grad::Corners(p.bg))),
        }
        let (w, h) = (rect.width(), rect.height());
        let s = w.max(h);
        let at = |x: f32, y: f32| pos2(rect.left() + x * w, rect.top() + y * h);
        match self.backdrop {
            Backdrop::Blobs => {
                // three big lights drifting on slow ellipses
                let spots = [(0.18, 0.22, 0.75), (0.85, 0.35, 0.65), (0.45, 0.95, 0.8)];
                for (i, (x, y, r)) in spots.into_iter().enumerate() {
                    let ph = t * 0.12 + i as f32 * 2.1;
                    let c = at(x + 0.06 * ph.cos(), y + 0.05 * (ph * 1.3).sin());
                    out.push(blob(ctx, Rect::from_center_size(c, vec2(s * r, s * r)), p.blobs[i]));
                }
            }
            Backdrop::Cosmic => {
                // aurora: long stretched lights near the top
                for i in 0..3 {
                    let ph = t * 0.08 + i as f32 * 1.7;
                    let c = at(0.2 + 0.3 * i as f32 + 0.05 * ph.sin(), 0.18 + 0.06 * (ph * 1.4).cos());
                    out.push(blob(ctx, Rect::from_center_size(c, vec2(s * 0.9, s * 0.32)), p.blobs[i]));
                }
                // stars
                let n = ((w * h) / 2600.0) as u32;
                for i in 0..n {
                    let x = paint::rand01(i * 3 + 1);
                    let y = paint::rand01(i * 3 + 2);
                    let z = paint::rand01(i * 3 + 3);
                    let tw = 0.55 + 0.45 * (t * (0.8 + z * 2.0) + z * 40.0).sin();
                    let c = alpha(p.light, (0.25 + 0.75 * z) * tw);
                    out.push(Shape::circle_filled(at(x, y), 0.4 + z * 1.1, c));
                }
                // planet glow at the bottom
                out.push(blob(ctx, Rect::from_center_size(at(0.5, 1.15), vec2(s * 1.4, s * 0.7)), p.blobs[2]));
            }
            Backdrop::Grid => {
                let horizon = rect.top() + h * 0.42;
                out.push(blob(ctx, Rect::from_center_size(pos2(rect.center().x, horizon), vec2(w * 1.3, h * 0.5)), p.blobs[0]));
                let line = Stroke::new(1.0, alpha(p.blobs[1], 0.35));
                // horizontal lines get denser near the horizon
                let scroll = (t * 0.25).fract();
                for i in 0..14 {
                    let k = (i as f32 + scroll) / 14.0;
                    let y = horizon + (rect.bottom() - horizon) * k * k;
                    out.push(Shape::line_segment([pos2(rect.left(), y), pos2(rect.right(), y)], line));
                }
                // vertical lines converge to the vanishing point
                let vp = pos2(rect.center().x, horizon);
                for i in -12..=12 {
                    let x = rect.center().x + i as f32 * w / 10.0;
                    out.push(Shape::line_segment([vp, pos2(x, rect.bottom())], line));
                }
                out.push(gradient_rect(
                    ctx,
                    Rect::from_min_max(rect.min, pos2(rect.right(), horizon + 1.0)),
                    0,
                    Grad::Vertical(&[p.bg[0], alpha(p.bg[0], 0.0)]),
                ));
            }
            Backdrop::Holo => {
                let sweep = (t * 0.07).fract();
                for i in 0..3 {
                    let x = (sweep + i as f32 / 3.0).fract() * 1.6 - 0.3;
                    let c = paint::hsv(sweep + i as f32 * 0.33, 0.45, 1.0);
                    let c = if mode.is_dark() { alpha(c, 0.28) } else { alpha(c, 0.55) };
                    out.push(blob(ctx, Rect::from_center_size(at(x, 0.3 + 0.4 * i as f32 / 2.0), vec2(s * 0.8, s * 0.8)), c));
                }
            }
            Backdrop::Solid | Backdrop::Gradient => {}
        }
        out
    }

    /// Paint a surface (panel, card, secondary control). `depth` 1.0 = panel, 0.5 = small control,
    /// negative = pressed in (inputs, tracks).
    pub fn surface(&self, ctx: &Context, rect: Rect, radius: f32, mode: Mode, depth: f32, t: f32) -> Vec<Shape> {
        let p = self.pal(mode);
        let d = depth.abs();
        let inset = depth < 0.0;
        let mut out = vec![];
        let sw = Stroke::new(self.stroke, p.line);
        match self.surface {
            Surface::Glass => {
                if !inset {
                    out.push(paint::shadow(rect, radius, [0, (10.0 * d) as i8], (40.0 * d) as u8, 0, p.shade));
                }
                out.push(paint::rect(rect, radius, p.surface, Stroke::NONE));
                // sheen: light from the top-left, fading out
                let top = alpha(p.light, if inset { 0.0 } else { 0.22 });
                out.push(gradient_rect(ctx, rect, radius, Grad::Corners([top, alpha(p.light, 0.06), alpha(p.light, 0.03), alpha(p.light, 0.0)])));
                out.push(paint::outline(rect, radius, Stroke::new(self.stroke, p.line)));
                // bright rim on the upper edge
                out.push(Shape::line_segment(
                    [pos2(rect.left() + radius, rect.top() + 0.8), pos2(rect.right() - radius, rect.top() + 0.8)],
                    Stroke::new(1.0, alpha(p.light, if inset { 0.1 } else { 0.55 })),
                ));
            }
            Surface::Frosted => {
                if !inset {
                    out.push(paint::shadow(rect, radius, [0, (8.0 * d) as i8], (32.0 * d) as u8, 0, p.shade));
                }
                out.push(paint::rect(rect, radius, p.surface, sw));
            }
            Surface::Flat => {
                let fill = if inset { mix(p.surface, p.text, 0.05) } else { p.surface };
                if !inset && d >= 1.0 {
                    out.push(paint::shadow(rect, radius, [0, 2], 8, 0, p.shade));
                }
                out.push(paint::rect(rect, radius, fill, sw));
            }
            Surface::Neu => {
                let o = (6.0 * d).max(2.0) as i8;
                let b = (16.0 * d).max(5.0) as u8;
                if inset {
                    // pressed in: darker fill + shading via gradient
                    out.push(paint::rect(rect, radius, p.surface, Stroke::NONE));
                    out.push(gradient_rect(ctx, rect, radius, Grad::Corners([alpha(p.shade, 0.9), alpha(p.shade, 0.25), alpha(p.shade, 0.25), alpha(p.light, 0.5)])));
                } else {
                    out.push(paint::shadow(rect, radius, [o, o], b, 0, p.shade));
                    out.push(paint::shadow(rect, radius, [-o, -o], b, 0, p.light));
                    out.push(paint::rect(rect, radius, p.surface, Stroke::NONE));
                }
            }
            Surface::Clay => {
                if inset {
                    out.push(paint::rect(rect, radius, mix(p.surface, p.shade, 0.25), Stroke::NONE));
                } else {
                    out.push(paint::shadow(rect, radius, [0, (12.0 * d) as i8], (28.0 * d) as u8, 0, p.shade));
                    out.push(paint::rect(rect, radius, p.surface, Stroke::NONE));
                    // inner volume: light top, slightly darker bottom
                    out.push(gradient_rect(ctx, rect.shrink(2.0), radius, Grad::Vertical(&[alpha(p.light, 0.75), alpha(p.light, 0.0), alpha(p.shade, 0.18)])));
                }
            }
            Surface::Brutal => {
                let o = (6.0 * d).max(3.0);
                if !inset {
                    out.push(paint::rect(rect.translate(vec2(o, o)), radius, p.shade, Stroke::NONE));
                }
                out.push(paint::rect(rect, radius, p.surface, Stroke::new(self.stroke, p.line)));
            }
            Surface::Chrome => {
                if !inset {
                    out.push(paint::shadow(rect, radius, [0, 6], 20, 0, p.shade));
                }
                let stops = [mix(p.surface, p.light, 0.35), p.surface, mix(p.surface, p.shade, 0.35), mix(p.surface, p.light, 0.15)];
                out.push(gradient_rect(ctx, rect, radius, Grad::Vertical(&stops)));
                out.push(paint::outline(rect, radius, Stroke::new(self.stroke, p.line)));
            }
            Surface::Neon => {
                if !inset && d >= 1.0 {
                    out.push(paint::glow(ctx, rect, 10.0, alpha(p.accent, 0.12)));
                }
                out.push(paint::rect(rect, radius, p.surface, Stroke::new(self.stroke, alpha(p.line, if inset { 0.5 } else { 1.0 }))));
            }
            Surface::Holo => {
                if !inset {
                    out.push(paint::shadow(rect, radius, [0, 8], 30, 0, p.shade));
                }
                let h = (t * 0.08).fract();
                let stops = [paint::hsv(h, 0.55, 1.0), paint::hsv(h + 0.25, 0.55, 1.0), paint::hsv(h + 0.5, 0.55, 1.0), paint::hsv(h + 0.75, 0.55, 1.0)];
                let border = self.stroke.max(1.0) + if inset { 0.0 } else { 0.5 };
                out.push(gradient_rect(ctx, rect, radius, Grad::Corners(stops)));
                out.push(paint::rect(rect.shrink(border), (radius - border).max(0.0), p.surface, Stroke::NONE));
                out.push(gradient_rect(ctx, rect.shrink(border), (radius - border).max(0.0), Grad::Corners([alpha(stops[0], 0.18), alpha(stops[1], 0.06), alpha(stops[2], 0.04), alpha(stops[3], 0.14)])));
            }
        }
        out
    }

    /// Paint an accent fill (primary button, active toggle). `hover` 0..1.
    pub fn accent_fill(&self, ctx: &Context, rect: Rect, radius: f32, mode: Mode, hover: f32, t: f32) -> Vec<Shape> {
        let p = self.pal(mode);
        let mut out = vec![];
        let lift = 1.0 + 0.25 * hover;
        // thin bars (progress, slider fill): just the color, effects look like smudges at this size
        if rect.height() < 12.0 {
            let fill = match self.accent {
                Accent::Gradient => return vec![gradient_rect(ctx, rect, radius, Grad::Horizontal(&[p.accent, p.accent2]))],
                Accent::Holo => {
                    let h = (t * 0.1).fract();
                    return vec![gradient_rect(ctx, rect, radius, Grad::Horizontal(&[paint::hsv(h, 0.5, 1.0), paint::hsv(h + 0.33, 0.5, 1.0), paint::hsv(h + 0.66, 0.5, 1.0)]))];
                }
                _ => p.accent,
            };
            let stroke = if self.surface == Surface::Brutal { Stroke::new(1.5, p.line) } else { Stroke::NONE };
            return vec![paint::rect(rect, radius, fill, stroke)];
        }
        match self.accent {
            Accent::Solid => match self.surface {
                Surface::Brutal => {
                    let o = 4.0 - 2.0 * hover;
                    out.push(paint::rect(rect.translate(vec2(o, o)), radius, p.shade, Stroke::NONE));
                    out.push(paint::rect(rect, radius, mix(p.accent, p.light, 0.1 * hover), Stroke::new(self.stroke, p.line)));
                }
                Surface::Neu => {
                    let o = (4.0 * lift) as i8;
                    out.push(paint::shadow(rect, radius, [o, o], 12, 0, p.shade));
                    out.push(paint::shadow(rect, radius, [-o, -o], 12, 0, p.light));
                    out.push(gradient_rect(ctx, rect, radius, Grad::Vertical(&[mix(p.accent, p.light, 0.2), p.accent])));
                }
                Surface::Clay => {
                    out.push(paint::shadow(rect, radius, [0, (8.0 * lift) as i8], 18, 0, alpha(p.accent, 0.45)));
                    out.push(paint::rect(rect, radius, p.accent, Stroke::NONE));
                    out.push(gradient_rect(ctx, rect.shrink(2.0), radius, Grad::Vertical(&[alpha(Color32::WHITE, 0.45), alpha(Color32::WHITE, 0.0), alpha(Color32::BLACK, 0.12)])));
                }
                _ => {
                    out.push(paint::rect(rect, radius, mix(p.accent, p.text, 0.12 * hover), Stroke::NONE));
                }
            },
            Accent::Gradient => {
                out.push(paint::glow(ctx, rect.translate(vec2(0.0, 6.0)), 10.0 * lift, alpha(p.accent2, 0.35 + 0.2 * hover)));
                out.push(gradient_rect(ctx, rect, radius, Grad::Horizontal(&[p.accent, p.accent2])));
                // glass highlight on top half
                let top = Rect::from_min_max(rect.min, pos2(rect.right(), rect.center().y));
                out.push(gradient_rect(ctx, top, egui::CornerRadius { nw: radius as u8, ne: radius as u8, sw: 0, se: 0 }, Grad::Vertical(&[alpha(Color32::WHITE, 0.28), alpha(Color32::WHITE, 0.0)])));
            }
            Accent::Neon => {
                let g = if mode.is_dark() { 0.3 } else { 0.12 };
                out.push(paint::glow(ctx, rect, 12.0, alpha(p.accent, g + 0.2 * hover)));
                out.push(paint::rect(rect, radius, alpha(p.accent, 0.12 + 0.1 * hover), Stroke::new(1.6, p.accent)));
            }
            Accent::Holo => {
                let h = (t * 0.1).fract();
                out.push(paint::glow(ctx, rect.translate(vec2(0.0, 5.0)), 10.0, alpha(paint::hsv(h + 0.6, 0.6, 1.0), 0.35)));
                let c = [paint::hsv(h, 0.5, 1.0), paint::hsv(h + 0.2, 0.5, 1.0), paint::hsv(h + 0.55, 0.5, 1.0), paint::hsv(h + 0.8, 0.5, 1.0)];
                out.push(gradient_rect(ctx, rect, radius, Grad::Corners(c)));
                out.push(paint::outline(rect, radius, Stroke::new(1.0, alpha(Color32::WHITE, 0.6))));
            }
            Accent::Metal => {
                out.push(paint::shadow(rect, radius, [0, 4], 12, 0, p.shade));
                let stops = [mix(p.accent, Color32::WHITE, 0.55), p.accent, mix(p.accent, Color32::BLACK, 0.25), mix(p.accent, Color32::WHITE, 0.25)];
                out.push(gradient_rect(ctx, rect, radius, Grad::Vertical(&stops)));
                out.push(paint::outline(rect, radius, Stroke::new(1.0, alpha(Color32::WHITE, 0.5 + 0.3 * hover))));
            }
        }
        out
    }

    /// The same style after an "unslop" pass: no blobs, glows, rainbow or neon effects, no looping motion,
    /// opaque surfaces, one solid accent, hairlines, radius at most 16. The palette (identity) stays.
    pub fn unslop(&self) -> Kit {
        let mut k = self.clone();
        k.backdrop = Backdrop::Solid;
        k.surface = match self.surface {
            Surface::Neu | Surface::Brutal => self.surface,
            _ => Surface::Flat,
        };
        k.accent = Accent::Solid;
        k.radius = self.radius.min(16.0);
        k.stroke = if self.surface == Surface::Brutal { 2.0 } else { 1.0 };
        k.heavy_text = false;
        for (p, dark) in [(&mut k.dark, true), (&mut k.light, false)] {
            let bg = p.bg[0];
            p.bg = [bg; 4];
            p.surface = if dark { bg.blend(p.surface).lerp_to_gamma(p.text, 0.04) } else { bg.blend(p.surface).lerp_to_gamma(Color32::WHITE, 0.6) };
            if !matches!(self.surface, Surface::Neu | Surface::Brutal) {
                p.line = alpha(p.text, if dark { 0.09 } else { 0.08 });
                p.shade = if dark { Color32::TRANSPARENT } else { alpha(Color32::BLACK, 0.04) };
            }
            if self.accent == Accent::Neon {
                p.on_accent = bg;
            }
        }
        k
    }

    /// Text color on top of `accent_fill`.
    pub fn on_accent(&self, mode: Mode) -> Color32 {
        let p = self.pal(mode);
        if self.accent == Accent::Neon { p.accent } else { p.on_accent }
    }
}
