//! Theme picker for any egui app: one "Mavzu" button, a popup with every catalog style,
//! dark / light and the minimal (unslop) switch. The choice is a small value the app keeps and saves.
//!
//! ```ignore
//! // fields of your app
//! theme: ui_kit::Theme,                    // Theme::default() = Bento Minimal, dark
//!
//! // startup (eframe "persistence" feature optional)
//! let theme = cc.storage.and_then(|s| s.get_string(ui_kit::theme::STORAGE_KEY))
//!     .and_then(|s| ui_kit::Theme::parse(&s)).unwrap_or_default();
//!
//! // every frame
//! self.theme.apply(ui.ctx());              // egui::Visuals for stock widgets
//! let kit = self.theme.kit();
//! let skin = self.theme.skin(&kit, ui);    // themed widgets: skin.button(...), skin.panel(...)
//! ui_kit::theme::picker(ui, &mut self.theme);   // the "Mavzu" button, e.g. in the top bar
//!
//! // eframe::App::save
//! storage.set_string(ui_kit::theme::STORAGE_KEY, self.theme.to_string());
//! ```

use crate::kit::{Kit, Mode};
use crate::paint::{self, Grad};
use crate::widgets::Skin;
use crate::styles;
use egui::{vec2, Align2, FontId, Rect, Sense, Stroke, Ui};

/// Key for `eframe::Storage`.
pub const STORAGE_KEY: &str = "ui_kit_theme";

/// The user's theme choice.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Theme {
    /// Style id from `styles::all()`.
    pub id: String,
    pub mode: Mode,
    /// Show the style after `Kit::unslop()`.
    pub minimal: bool,
    /// Allow looping background motion (aurora drift, holo sweep). Off = still picture, no repaint cost.
    pub motion: bool,
}

impl Default for Theme {
    fn default() -> Self {
        Self { id: "bento_minimal".into(), mode: Mode::Dark, minimal: false, motion: false }
    }
}

impl std::fmt::Display for Theme {
    /// `liquid_glass:dark:minimal:motion` — stable text for storage.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mode = if self.mode.is_dark() { "dark" } else { "light" };
        write!(f, "{}:{}", self.id, mode)?;
        if self.minimal {
            write!(f, ":minimal")?;
        }
        if self.motion {
            write!(f, ":motion")?;
        }
        Ok(())
    }
}

impl Theme {
    pub fn new(id: &str, mode: Mode) -> Self {
        Self { id: id.into(), mode, ..Default::default() }
    }

    /// Parse the text written by `to_string()`; unknown style ids give `None`.
    pub fn parse(s: &str) -> Option<Self> {
        let mut it = s.trim().split(':');
        let id = it.next()?;
        styles::by_id(id)?;
        let mut t = Theme::new(id, Mode::Dark);
        for part in it {
            match part {
                "dark" => t.mode = Mode::Dark,
                "light" => t.mode = Mode::Light,
                "minimal" => t.minimal = true,
                "motion" => t.motion = true,
                _ => {}
            }
        }
        Some(t)
    }

    /// The kit to draw with (falls back to Bento Minimal for an unknown id).
    pub fn kit(&self) -> Kit {
        let k = styles::by_id(&self.id).unwrap_or_else(styles::bento_minimal);
        if self.minimal { k.unslop() } else { k }
    }

    /// Set egui visuals for the chosen kit and mode.
    pub fn apply(&self, ctx: &egui::Context) {
        self.kit().apply(ctx, self.mode);
    }

    /// Skin for this frame; asks for a repaint ~30 fps only while motion is on.
    pub fn skin<'a>(&self, kit: &'a Kit, ui: &Ui) -> Skin<'a> {
        let t = if self.motion && !self.minimal {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(33));
            ui.input(|i| i.time) as f32
        } else {
            0.0
        };
        Skin::new(kit, self.mode, t)
    }
}

/// The "Mavzu" button with its popup. Returns true when the theme changed this frame.
pub fn picker(ui: &mut Ui, theme: &mut Theme) -> bool {
    picker_labeled(ui, theme, "Mavzu")
}

/// Same as [`picker`] with your own button text.
pub fn picker_labeled(ui: &mut Ui, theme: &mut Theme, label: &str) -> bool {
    let kit = theme.kit();
    let skin = Skin::new(&kit, theme.mode, 0.0);
    let resp = skin.button(ui, label, false);
    let before = theme.clone();
    let pal = *kit.pal(theme.mode);
    let frame = egui::Frame::NONE
        .fill(paint::mix(pal.bg[0], pal.surface.to_opaque(), 0.6))
        .stroke(Stroke::new(1.0, pal.line))
        .corner_radius(14)
        .inner_margin(12)
        .shadow(egui::Shadow { offset: [0, 8], blur: 28, spread: 0, color: paint::alpha(egui::Color32::BLACK, 0.35) });
    egui::Popup::from_toggle_button_response(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .frame(frame)
        .width(300.0)
        .show(|ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, 6.0);
            ui.horizontal(|ui| {
                if skin.chip(ui, "Qorong'i", theme.mode == Mode::Dark).clicked() {
                    theme.mode = Mode::Dark;
                }
                if skin.chip(ui, "Yorug'", theme.mode == Mode::Light).clicked() {
                    theme.mode = Mode::Light;
                }
                if skin.chip(ui, "Minimal", theme.minimal).clicked() {
                    theme.minimal = !theme.minimal;
                }
                if !theme.minimal && skin.chip(ui, "Harakat", theme.motion).clicked() {
                    theme.motion = !theme.motion;
                }
            });
            ui.add_space(4.0);
            for k in styles::all() {
                let selected = k.id == theme.id;
                let (row, r) = ui.allocate_exact_size(vec2(ui.available_width(), 34.0), Sense::click());
                let p = ui.painter();
                if selected || r.hovered() {
                    p.rect_filled(row, 8.0, paint::alpha(pal.text, if selected { 0.10 } else { 0.05 }));
                }
                // swatch: the style's own background and accent
                let kp = k.pal(theme.mode);
                let sw = Rect::from_center_size(row.left_center() + vec2(20.0, 0.0), vec2(22.0, 22.0));
                p.add(paint::gradient_rect(ui.ctx(), sw, 6, Grad::Corners(kp.bg)));
                p.circle_filled(sw.center(), 5.5, kp.accent);
                p.rect_stroke(sw, 6.0, Stroke::new(1.0, pal.line), egui::StrokeKind::Inside);
                let font = if selected { FontId::new(14.0, crate::fonts::strong_family(ui.ctx())) } else { FontId::proportional(14.0) };
                p.text(row.left_center() + vec2(42.0, 0.0), Align2::LEFT_CENTER, k.name, font, pal.text);
                if selected {
                    p.circle_filled(row.right_center() - vec2(14.0, 0.0), 3.5, pal.accent);
                }
                if r.clicked() {
                    theme.id = k.id.into();
                }
            }
        });
    *theme != before
}
