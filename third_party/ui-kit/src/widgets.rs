//! Themed widgets. A `Skin` = kit + mode + time; every widget asks the kit how to paint itself.
//!
//! ```ignore
//! let skin = Skin::new(&ui_kit::styles::liquid_glass(), Mode::Dark, ui.input(|i| i.time) as f32);
//! skin.backdrop(ui, ui.max_rect());
//! skin.panel(ui, |ui| {
//!     skin.title(ui, "Balans");
//!     if skin.button(ui, "Davom etish", true).clicked() { /* ... */ }
//! });
//! ```

use crate::kit::{Kit, Mode, Palette, Surface};
use crate::paint::{self, alpha, mix};
use egui::{pos2, vec2, Align2, Color32, FontId, Rect, Response, Sense, Shape, Stroke, Ui};

/// A kit applied in one mode at one moment.
#[derive(Clone, Copy)]
pub struct Skin<'a> {
    pub kit: &'a Kit,
    pub mode: Mode,
    /// Animation time in seconds (0 = still).
    pub t: f32,
    /// Size multiplier for all widgets (1.0 = normal desktop size).
    pub scale: f32,
}

impl<'a> Skin<'a> {
    pub fn new(kit: &'a Kit, mode: Mode, t: f32) -> Self {
        Self { kit, mode, t, scale: 1.0 }
    }

    pub fn pal(&self) -> &Palette {
        self.kit.pal(self.mode)
    }

    fn s(&self, v: f32) -> f32 {
        v * self.scale
    }

    fn paint(&self, ui: &Ui, shapes: Vec<Shape>) {
        ui.painter().add(Shape::Vec(shapes));
    }

    /// Fill `rect` with the kit's backdrop.
    pub fn backdrop(&self, ui: &Ui, rect: Rect) {
        self.paint(ui, self.kit.backdrop(ui.ctx(), rect, self.mode, self.t));
    }

    /// Panel (card) around the content; takes the full available width.
    pub fn panel<R>(&self, ui: &mut Ui, add: impl FnOnce(&mut Ui) -> R) -> R {
        let idx = ui.painter().add(Shape::Noop);
        let pad = self.s(16.0);
        let r = egui::Frame::NONE.inner_margin(pad).show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            add(ui)
        });
        let rect = r.response.rect;
        let shapes = self.kit.surface(ui.ctx(), rect, self.kit.radius * self.scale.min(1.0), self.mode, 1.0, self.t);
        ui.painter().set(idx, Shape::Vec(shapes));
        r.inner
    }

    /// Paint text. `strong` (and heavy kits) use the semibold family when fonts are installed.
    fn text_at(&self, ui: &Ui, pos: egui::Pos2, anchor: Align2, text: &str, size: f32, color: Color32, strong: bool) -> Rect {
        let g = ui.painter().layout_no_wrap(text.to_owned(), self.font(ui, size, strong), color);
        let rect = anchor.anchor_size(pos, g.size());
        ui.painter().galley(rect.min, g, color);
        rect
    }

    fn font(&self, ui: &Ui, size: f32, strong: bool) -> FontId {
        if strong || self.kit.heavy_text {
            FontId::new(size, crate::fonts::strong_family(ui.ctx()))
        } else {
            FontId::proportional(size)
        }
    }

    /// Text label. `size` in points before scale; `dim` uses the secondary text color.
    pub fn label(&self, ui: &mut Ui, text: &str, size: f32, dim: bool) -> Response {
        let size = self.s(size);
        let color = if dim { self.pal().text_dim } else { self.pal().text };
        let g = ui.painter().layout_no_wrap(text.to_owned(), self.font(ui, size, size >= 16.0 * self.scale), color);
        let (rect, resp) = ui.allocate_exact_size(g.size(), Sense::hover());
        self.text_at(ui, rect.min, Align2::LEFT_TOP, text, size, color, size >= 16.0 * self.scale);
        resp
    }

    /// Section title.
    pub fn title(&self, ui: &mut Ui, text: &str) -> Response {
        self.label(ui, text, 17.0, false)
    }

    /// Primary (accent) or secondary (surface) button.
    pub fn button(&self, ui: &mut Ui, text: &str, primary: bool) -> Response {
        let size = self.s(14.5);
        let g = ui.painter().layout_no_wrap(text.to_owned(), self.font(ui, size, true), Color32::WHITE);
        let h = self.s(40.0);
        let desired = vec2(g.size().x + self.s(36.0), h);
        let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
        let hover = ui.ctx().animate_bool_with_time(resp.id, resp.hovered(), 0.12);
        let press = if resp.is_pointer_button_down_on() { 1.0 } else { 0.0 };
        let rect = if self.kit.surface == Surface::Brutal { rect.translate(vec2(press * 2.0, press * 2.0)) } else { rect.shrink(press) };
        let radius = self.kit.control_radius(h);
        let color = if primary {
            self.paint(ui, self.kit.accent_fill(ui.ctx(), rect, radius, self.mode, hover, self.t));
            self.kit.on_accent(self.mode)
        } else {
            let mut s = self.kit.surface(ui.ctx(), rect, radius, self.mode, 0.5, self.t);
            if hover > 0.0 {
                s.push(paint::rect(rect, radius, alpha(self.pal().text, 0.05 * hover), Stroke::NONE));
            }
            self.paint(ui, s);
            self.pal().text
        };
        self.text_at(ui, rect.center(), Align2::CENTER_CENTER, text, size, color, true);
        resp
    }

    /// Round icon button: `"menu"` and `"bell"` are drawn, anything else is shown as text.
    pub fn icon_button(&self, ui: &mut Ui, glyph: &str) -> Response {
        let d = self.s(36.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(d, d), Sense::click());
        let radius = self.kit.control_radius(d);
        self.paint(ui, self.kit.surface(ui.ctx(), rect, radius, self.mode, 0.5, self.t));
        let c = rect.center();
        match glyph {
            // drawn icons: fonts rarely have them
            "menu" => {
                let w = self.s(7.0);
                for dy in [-5.0, 0.0, 5.0] {
                    let y = c.y + self.s(dy);
                    ui.painter().line_segment([pos2(c.x - w, y), pos2(c.x + w, y)], Stroke::new(self.s(1.8), self.pal().text));
                }
            }
            "bell" => {
                let r = self.s(6.0);
                ui.painter().circle_stroke(c, r, Stroke::new(self.s(1.8), self.pal().text));
                ui.painter().circle_filled(c + vec2(r * 0.7, -r * 0.7), self.s(3.0), self.pal().accent);
            }
            _ => {
                self.text_at(ui, c, Align2::CENTER_CENTER, glyph, self.s(15.0), self.pal().text, false);
            }
        }
        resp
    }

    /// On/off switch.
    pub fn toggle(&self, ui: &mut Ui, on: &mut bool) -> Response {
        let (w, h) = (self.s(46.0), self.s(26.0));
        let (rect, mut resp) = ui.allocate_exact_size(vec2(w, h), Sense::click());
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
        let k = ui.ctx().animate_bool_with_time(resp.id, *on, 0.15);
        let radius = h * 0.5;
        let mut s = self.kit.surface(ui.ctx(), rect, radius, self.mode, -0.5, self.t);
        if k > 0.0 {
            let mut a = self.kit.accent_fill(ui.ctx(), rect, radius, self.mode, 0.0, self.t);
            fade(&mut a, k);
            s.extend(a);
        }
        self.paint(ui, s);
        let knob = h - self.s(6.0);
        let x = rect.left() + self.s(3.0) + knob * 0.5 + (w - knob - self.s(6.0)) * k;
        let kr = Rect::from_center_size(pos2(x, rect.center().y), vec2(knob, knob));
        let knob_fill = match self.kit.surface {
            Surface::Neon => mix(self.pal().text, self.pal().accent, k),
            Surface::Brutal => self.pal().surface,
            _ => Color32::WHITE,
        };
        let mut ks = vec![paint::shadow(kr, knob * 0.5, [0, 2], 6, 0, alpha(Color32::BLACK, 0.25))];
        ks.push(paint::rect(kr, knob * 0.5, knob_fill, if self.kit.surface == Surface::Brutal { Stroke::new(self.kit.stroke, self.pal().line) } else { Stroke::NONE }));
        self.paint(ui, ks);
        resp
    }

    /// Horizontal slider for a value in 0..=1.
    pub fn slider(&self, ui: &mut Ui, value: &mut f32, width: f32) -> Response {
        let h = self.s(22.0);
        let (rect, mut resp) = ui.allocate_exact_size(vec2(width, h), Sense::click_and_drag());
        let track = Rect::from_center_size(rect.center(), vec2(width - h, self.s(6.0)));
        if let Some(p) = resp.interact_pointer_pos() {
            let v = ((p.x - track.left()) / track.width()).clamp(0.0, 1.0);
            if v != *value {
                *value = v;
                resp.mark_changed();
            }
        }
        let tr = track.height() * 0.5;
        let mut s = self.kit.surface(ui.ctx(), track.expand(self.s(1.0)), tr + 1.0, self.mode, -0.3, self.t);
        let filled = Rect::from_min_max(track.min, pos2(track.left() + track.width() * *value, track.bottom()));
        if filled.width() > 1.0 {
            s.extend(self.kit.accent_fill(ui.ctx(), filled, tr, self.mode, 0.0, self.t));
        }
        self.paint(ui, s);
        let kd = self.s(18.0);
        let kr = Rect::from_center_size(pos2(filled.right(), rect.center().y), vec2(kd, kd));
        let mut ks = vec![paint::shadow(kr, kd * 0.5, [0, 2], 8, 0, alpha(Color32::BLACK, 0.3))];
        match self.kit.surface {
            Surface::Brutal => ks.push(paint::rect(kr, kd * 0.5, self.pal().surface, Stroke::new(self.kit.stroke, self.pal().line))),
            Surface::Neon => {
                ks.push(paint::glow(ui.ctx(), kr, 6.0, alpha(self.pal().accent, 0.5)));
                ks.push(paint::rect(kr, kd * 0.5, self.pal().accent, Stroke::NONE));
            }
            _ => ks.push(paint::rect(kr, kd * 0.5, Color32::WHITE, Stroke::new(1.0, alpha(self.pal().accent, 0.5)))),
        }
        self.paint(ui, ks);
        resp
    }

    /// Progress bar, `f` in 0..=1.
    pub fn progress(&self, ui: &mut Ui, f: f32, width: f32) -> Response {
        let h = self.s(8.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(width, h), Sense::hover());
        let mut s = self.kit.surface(ui.ctx(), rect, h * 0.5, self.mode, -0.3, self.t);
        let filled = Rect::from_min_max(rect.min, pos2(rect.left() + rect.width() * f.clamp(0.0, 1.0), rect.bottom()));
        if filled.width() > 1.0 {
            s.extend(self.kit.accent_fill(ui.ctx(), filled, h * 0.5, self.mode, 0.0, self.t));
        }
        self.paint(ui, s);
        resp
    }

    /// Small selectable pill.
    pub fn chip(&self, ui: &mut Ui, text: &str, selected: bool) -> Response {
        let size = self.s(13.0);
        let g = ui.painter().layout_no_wrap(text.to_owned(), self.font(ui, size, false), Color32::WHITE);
        let h = self.s(28.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(g.size().x + self.s(24.0), h), Sense::click());
        let radius = self.kit.control_radius(h);
        let color = if selected {
            self.paint(ui, self.kit.accent_fill(ui.ctx(), rect, radius, self.mode, 0.0, self.t));
            self.kit.on_accent(self.mode)
        } else {
            self.paint(ui, self.kit.surface(ui.ctx(), rect, radius, self.mode, -0.3, self.t));
            self.pal().text_dim
        };
        self.text_at(ui, rect.center(), Align2::CENTER_CENTER, text, size, color, false);
        resp
    }

    /// Avatar circle with initials on the accent fill.
    pub fn avatar(&self, ui: &mut Ui, initials: &str) -> Response {
        let d = self.s(40.0);
        let (rect, resp) = ui.allocate_exact_size(vec2(d, d), Sense::hover());
        self.paint(ui, self.kit.accent_fill(ui.ctx(), rect, d * 0.5, self.mode, 0.0, self.t));
        self.text_at(ui, rect.center(), Align2::CENTER_CENTER, initials, self.s(15.0), self.kit.on_accent(self.mode), true);
        resp
    }

    /// Small line chart with a soft area under the line.
    pub fn sparkline(&self, ui: &mut Ui, values: &[f32], size: egui::Vec2) -> Response {
        let (rect, resp) = ui.allocate_exact_size(size, Sense::hover());
        if values.len() < 2 {
            return resp;
        }
        let (lo, hi) = values.iter().fold((f32::MAX, f32::MIN), |(a, b), v| (a.min(*v), b.max(*v)));
        let span = (hi - lo).max(1e-6);
        let pts: Vec<_> = values
            .iter()
            .enumerate()
            .map(|(i, v)| {
                let x = rect.left() + rect.width() * i as f32 / (values.len() - 1) as f32;
                let y = rect.bottom() - rect.height() * 0.9 * (v - lo) / span;
                pos2(x, y)
            })
            .collect();
        let p = self.pal();
        // area: vertical strips from the line down, fading to transparent
        let mut mesh = egui::Mesh::default();
        let top = alpha(p.accent, if self.mode.is_dark() { 0.35 } else { 0.25 });
        for (i, q) in pts.iter().enumerate() {
            mesh.colored_vertex(*q, top);
            mesh.colored_vertex(pos2(q.x, rect.bottom()), alpha(p.accent, 0.0));
            if i > 0 {
                let b = (i as u32) * 2;
                mesh.add_triangle(b - 2, b - 1, b);
                mesh.add_triangle(b - 1, b, b + 1);
            }
        }
        let width = self.s(2.2);
        let mut s = vec![Shape::mesh(mesh)];
        if matches!(self.kit.surface, Surface::Neon) {
            s.push(Shape::line(pts.clone(), Stroke::new(width * 3.0, alpha(p.accent, 0.25))));
        }
        s.push(Shape::line(pts.clone(), Stroke::new(width, p.accent)));
        let last = *pts.last().unwrap();
        s.push(paint::glow(ui.ctx(), Rect::from_center_size(last, vec2(8.0, 8.0)), 6.0, alpha(p.accent, 0.6)));
        s.push(Shape::circle_filled(last, self.s(4.0), p.accent));
        s.push(Shape::circle_stroke(last, self.s(4.0), Stroke::new(1.5, p.text)));
        self.paint(ui, s);
        resp
    }
}

/// Multiply the alpha of all shapes by `k` (fade in an accent over a track).
fn fade(shapes: &mut [Shape], k: f32) {
    for s in shapes {
        match s {
            Shape::Rect(r) => {
                r.fill = r.fill.gamma_multiply(k);
                r.stroke.color = r.stroke.color.gamma_multiply(k);
            }
            Shape::Vec(v) => fade(v, k),
            _ => {}
        }
    }
}
