//! The look of the window. The style itself (background, surfaces, accent, palette) comes from the UI catalog,
//! library `ui-kit` of the ui-catalog project (github.com/adxamjon97/ui-catalog), so that our egui programs look alike. This file adds what a data window
//! needs on top of a style: sizes, motion and the colours of states.
use eframe::egui::{self, Color32};
use ui_kit::kit::{Accent, Backdrop, Palette, Surface};
use ui_kit::{Kit, Mode};

pub use ui_kit::paint::{alpha, hex, mix};

// ---------- sizes: a 4-point grid ----------
pub const S1: f32 = 4.0;
pub const S2: f32 = 8.0;
pub const S3: f32 = 12.0;
pub const S4: f32 = 16.0;
pub const S5: f32 = 20.0;
pub const S6: f32 = 24.0;
pub const S8: f32 = 32.0;

/// Gap between floating panels and the edge of the window.
pub const GAP: f32 = 12.0;
/// Height of the top strip (title, tools, window buttons).
pub const TOP: f32 = 52.0;
/// Rows of lists and menus; controls.
pub const ROW: f32 = 32.0;
pub const CTRL: f32 = 32.0;

// ---------- text sizes ----------
pub const T_META: f32 = 12.0;
pub const T_SMALL: f32 = 13.0;
pub const T_BODY: f32 = 14.0;
pub const T_TITLE: f32 = 17.0;
pub const T_DISPLAY: f32 = 28.0;

// ---------- motion: one curve, three speeds ----------
pub const FAST: f32 = 0.14;
pub const MENU: f32 = 0.20;
pub const ENTER: f32 = 0.36;

/// The only easing curve of the window: cubic-bezier(0.22, 1, 0.36, 1), a quick start and a soft landing.
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let (x1, y1, x2, y2) = (0.22, 1.0, 0.36, 1.0);
    let bez = |s: f32, a: f32, b: f32| {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    };
    let slope = |s: f32, a: f32, b: f32| {
        let u = 1.0 - s;
        3.0 * u * u * a + 6.0 * u * s * (b - a) + 3.0 * s * s * (1.0 - b)
    };
    // x(s) = t solved by Newton's method; x is monotonic for these control points
    let mut s = t;
    for _ in 0..8 {
        let d = slope(s, x1, x2);
        if d.abs() < 1e-6 {
            break;
        }
        s = (s - (bez(s, x1, x2) - t) / d).clamp(0.0, 1.0);
    }
    bez(s, y1, y2)
}

#[derive(Clone, Copy, PartialEq)]
struct Tween {
    from: f32,
    to: f32,
    t0: f64,
}

/// A value that glides to `target` along [`ease`] in `dur` seconds. A new target starts from where the value is now;
/// a value seen for the first time starts at `initial`.
fn tween_from(ctx: &egui::Context, id: egui::Id, target: f32, dur: f32, initial: f32) -> f32 {
    let now = ctx.input(|i| i.time);
    let at = |tw: &Tween| {
        let k = if dur <= 0.0 {
            1.0
        } else {
            ((now - tw.t0) / dur as f64).clamp(0.0, 1.0) as f32
        };
        (tw.from + (tw.to - tw.from) * ease(k), k)
    };
    let old = ctx.data(|d| d.get_temp::<Tween>(id));
    let tw = match old {
        Some(tw) if (tw.to - target).abs() <= 1e-4 => tw,
        Some(tw) => Tween {
            from: at(&tw).0,
            to: target,
            t0: now,
        },
        None => Tween {
            from: initial,
            to: target,
            t0: now,
        },
    };
    if old != Some(tw) {
        ctx.data_mut(|d| d.insert_temp(id, tw));
    }
    let (v, k) = at(&tw);
    if k < 1.0 && (tw.from - tw.to).abs() > 1e-4 {
        ctx.request_repaint();
    }
    v
}

/// [`tween_from`] that does not animate the first value it is given.
pub fn tween(ctx: &egui::Context, id: egui::Id, target: f32, dur: f32) -> f32 {
    tween_from(ctx, id, target, dur, target)
}

/// 0..1 for a yes/no state, starting at 0. Costs nothing for things that were never switched on.
pub fn tween_bool(ctx: &egui::Context, id: egui::Id, on: bool, dur: f32) -> f32 {
    if !on && ctx.data(|d| d.get_temp::<Tween>(id)).is_none() {
        return 0.0;
    }
    tween_from(ctx, id, if on { 1.0 } else { 0.0 }, dur, 0.0)
}

/// WCAG contrast ratio of two opaque colours.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let lum = |c: Color32| {
        let ch = |v: u8| {
            let v = v as f32 / 255.0;
            if v <= 0.03928 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
    };
    let (x, y) = (lum(a), lum(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

/// `c` moved towards `toward` just enough to reach the contrast `min` on `bg`.
fn readable(c: Color32, toward: Color32, bg: Color32, min: f32) -> Color32 {
    for k in 0..=20 {
        let m = mix(c, toward, k as f32 / 20.0);
        if contrast(bg.blend(m), bg) >= min {
            return m;
        }
    }
    toward
}

// ---------- one style of the catalog, as the window paints it ----------
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The style as painted: after the minimal pass when `minimal` is on.
    pub kit: Kit,
    pub mode: Mode,
    pub minimal: bool,
    /// Clock of the slow background motion; it stands still when motion is off.
    pub t: f32,
    /// The colour behind everything.
    pub bg: Color32,
    /// Text: main, secondary, hints and units.
    pub text: Color32,
    pub text2: Color32,
    pub text3: Color32,
    pub accent: Color32,
    pub on_accent: Color32,
    /// Outline of surfaces (from the style) and separators inside panels.
    pub line: Color32,
    pub hair: Color32,
    /// Solid fill for things that float over content: menus, hints, notifications.
    pub raised: Color32,
    pub ok: Color32,
    pub warn: Color32,
    pub bad: Color32,
}

impl Look {
    pub fn new(kit: &Kit, mode: Mode, minimal: bool, t: f32) -> Look {
        let kit = if minimal { kit.unslop() } else { kit.clone() };
        let p = *kit.pal(mode);
        let dark = mode.is_dark();
        let bg = p.bg[0];
        let base = bg.blend(p.surface);
        let raised = if dark {
            mix(base, p.text, 0.05)
        } else {
            mix(base, Color32::WHITE, 0.75)
        };
        let (ok, warn, bad) = if dark {
            (hex(0x4ADE80), hex(0xFBBF24), hex(0xF87171))
        } else {
            (hex(0x15803D), hex(0xB45309), hex(0xDC2626))
        };
        // some styles keep their secondary text very light; on a data window it must stay readable
        let a = p.surface.a() as f32 / 255.0;
        let calm = if p.surface.a() < 235 {
            (0.62 - a * 0.7).clamp(0.0, 0.5)
        } else {
            0.0
        };
        let panel = base.blend(alpha(bg, calm));
        let text2 = readable(p.text_dim, p.text, panel, 4.6);
        let text3 = readable(mix(p.text_dim, panel, 0.3), p.text, panel, 3.0);
        Look {
            bg,
            text: p.text,
            text2,
            text3,
            accent: p.accent,
            on_accent: kit.on_accent(mode),
            line: p.line,
            hair: alpha(p.text, if dark { 0.07 } else { 0.08 }),
            raised,
            ok,
            warn,
            bad,
            kit,
            mode,
            minimal,
            t,
        }
    }

    pub fn pal(&self) -> &Palette {
        self.kit.pal(self.mode)
    }

    pub fn dark(&self) -> bool {
        self.mode.is_dark()
    }

    pub fn hover(&self) -> Color32 {
        alpha(self.text, 0.06)
    }

    pub fn pressed(&self) -> Color32 {
        alpha(self.text, 0.10)
    }

    /// The chosen row of a list or a table.
    pub fn selected(&self) -> Color32 {
        alpha(self.accent, if self.dark() { 0.24 } else { 0.16 })
    }

    /// Radius of floating panels.
    pub fn r_panel(&self) -> f32 {
        self.kit.radius.min(26.0)
    }

    /// Radius of cards inside a panel: the panel's radius less the padding, so the corners run in parallel.
    pub fn r_card(&self) -> f32 {
        (self.r_panel() - 10.0).clamp(4.0, 16.0)
    }

    /// Radius of a control of height `h`: a pill for round styles.
    pub fn r_ctrl(&self, h: f32) -> f32 {
        self.kit.control_radius(h)
    }

    /// Surfaces let the background through: a real blur under them is worth its cost.
    pub fn see_through(&self) -> bool {
        self.pal().surface.a() < 235
    }

    /// Share of the window colour laid under data on a see-through panel, so that rows stay readable over bright
    /// backgrounds (0 for solid surfaces).
    pub fn calm(&self) -> f32 {
        let a = self.pal().surface.a();
        if a < 235 {
            (0.62 - a as f32 / 255.0 * 0.7).clamp(0.0, 0.5)
        } else {
            0.0
        }
    }

    /// The background or the surfaces of this style move by themselves.
    pub fn moving(&self) -> bool {
        !self.minimal
            && (matches!(
                self.kit.backdrop,
                Backdrop::Blobs | Backdrop::Cosmic | Backdrop::Grid | Backdrop::Holo
            ) || self.kit.surface == Surface::Holo
                || self.kit.accent == Accent::Holo)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ease_is_a_soft_landing() {
        assert_eq!(ease(0.0), 0.0);
        assert!((ease(1.0) - 1.0).abs() < 1e-5);
        assert!(ease(0.25) > 0.6, "quick start: {}", ease(0.25));
        let mut last = 0.0;
        for i in 1..=100 {
            let v = ease(i as f32 / 100.0);
            assert!(v >= last - 1e-5, "monotonic at {i}");
            last = v;
        }
    }

    /// Text on a panel of every style of the catalog, in both modes, with and without the minimal pass.
    #[test]
    fn text_is_readable_in_every_style() {
        for kit in ui_kit::styles::all() {
            for mode in [Mode::Dark, Mode::Light] {
                for minimal in [false, true] {
                    let l = Look::new(&kit, mode, minimal, 0.0);
                    // a panel: the surface over the window colour, then the calming layer under data
                    let panel = l.bg.blend(l.pal().surface).blend(alpha(l.bg, l.calm()));
                    let on = |c: Color32| contrast(panel.blend(c), panel);
                    let name = format!("{} {mode:?} minimal={minimal}", kit.id);
                    assert!(on(l.text) >= 7.0, "{name}: text {}", on(l.text));
                    assert!(on(l.text2) >= 4.5, "{name}: secondary text {}", on(l.text2));
                    assert!(on(l.text3) >= 2.9, "{name}: hints {}", on(l.text3));
                    assert!(
                        contrast(l.raised.blend(l.text), l.raised) >= 7.0,
                        "{name}: text on menus"
                    );
                }
            }
        }
    }

    #[test]
    fn minimal_pass_stops_motion() {
        for kit in ui_kit::styles::all() {
            assert!(
                !Look::new(&kit, Mode::Dark, true, 0.0).moving(),
                "{}",
                kit.id
            );
        }
        assert!(Look::new(&ui_kit::styles::cosmic_aurora(), Mode::Dark, false, 0.0).moving());
    }
}
