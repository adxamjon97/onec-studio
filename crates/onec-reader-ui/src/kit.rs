//! Building blocks of the window. Background, surfaces and accents are painted by the style from the UI catalog
//! (`ui-kit`); here are the controls a data window needs, in that look and with one motion language. They draw
//! themselves only through the style (no colours of their own), so they can move into `ui-kit` later.
use crate::i18n::tr;
use crate::fx::{Fx, Glass};
use crate::icons;
use crate::theme::{self, alpha, mix, Look, CTRL, ENTER, FAST, MENU, ROW};
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontFamily, FontId, Id, Painter, Pos2, Rect, Response,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2,
};
use std::sync::Arc;
use ui_kit::{Mode, Skin};

// ---------- the look of this frame ----------
pub fn set_look(ctx: &egui::Context, l: Look) {
    ctx.data_mut(|d| d.insert_temp(Id::NULL, l));
}

pub fn look(ctx: &egui::Context) -> Look {
    ctx.data(|d| d.get_temp::<Look>(Id::NULL))
        .unwrap_or_else(|| Look::new(&ui_kit::styles::liquid_glass(), Mode::Dark, false, 0.0))
}

/// The catalog's own widgets (switches) in the look of this frame.
pub fn skin(l: &Look) -> Skin<'_> {
    Skin::new(&l.kit, l.mode, l.t)
}

// ---------- fonts ----------
const PLEX_MONO: &[u8] = include_bytes!("../assets/fonts/IBMPlexMono-Regular.ttf");
const LUCIDE: &[u8] = include_bytes!("../assets/fonts/lucide-subset.ttf");
/// Moves a Lucide glyph down to the middle of its line, as a share of the font size (Lucide as its own family).
const ICON_Y: f32 = 0.045;

pub fn sans(size: f32) -> FontId {
    FontId::proportional(size)
}
/// Titles and buttons: the semibold face of the catalog.
pub fn medium(size: f32) -> FontId {
    FontId::new(
        size,
        FontFamily::Name(ui_kit::fonts::SEMIBOLD_FAMILY.into()),
    )
}
/// Text of controls: semibold, and a little larger in styles with heavy text (clay, brutal).
pub fn ctrl(l: &Look, size: f32) -> FontId {
    medium(if l.kit.heavy_text { size + 1.0 } else { size })
}
pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}
fn icon_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("icons".into()))
}

/// Inter from the catalog for text, IBM Plex Mono for numbers and names from the file, Lucide for icons. The fonts
/// built into egui and the system fonts stay as fallbacks for everything else.
pub fn install_fonts(ctx: &egui::Context) {
    use egui::{FontData, FontInsert, FontPriority, FontTweak, InsertFontFamily};
    ui_kit::fonts::install(ctx);
    let first = |family: FontFamily| {
        vec![InsertFontFamily {
            family,
            priority: FontPriority::Highest,
        }]
    };
    ctx.add_font(FontInsert::new(
        "plex-mono",
        FontData::from_static(PLEX_MONO),
        first(FontFamily::Monospace),
    ));
    let tweak = FontTweak {
        y_offset_factor: ICON_Y,
        ..Default::default()
    };
    ctx.add_font(FontInsert::new(
        "lucide",
        FontData::from_static(LUCIDE).tweak(tweak),
        first(FontFamily::Name("icons".into())),
    ));
}

// ---------- egui's own widgets (tables, text fields, menus, hints, scroll bars) in the look ----------
pub fn apply_style(ctx: &egui::Context, l: &Look) {
    use egui::{style::ScrollStyle, CornerRadius, Margin, Shadow, TextStyle};
    ctx.set_theme(if l.dark() {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    });
    let base = l.kit.visuals(l.mode);
    ctx.all_styles_mut(|s| {
        s.visuals = base.clone();
        s.text_styles = [
            (TextStyle::Small, sans(theme::T_META)),
            (TextStyle::Body, sans(theme::T_SMALL)),
            (TextStyle::Button, medium(theme::T_SMALL)),
            (TextStyle::Heading, medium(theme::T_TITLE)),
            (TextStyle::Monospace, mono(12.5)),
        ]
        .into();
        s.animation_time = FAST;
        s.spacing.item_spacing = vec2(theme::S2, theme::S2);
        s.spacing.button_padding = vec2(theme::S3, 6.0);
        s.spacing.menu_margin = Margin::same(6);
        s.spacing.window_margin = Margin::same(16);
        s.spacing.scroll = ScrollStyle {
            bar_width: 6.0,
            floating_width: 4.0,
            handle_min_length: 24.0,
            bar_inner_margin: 2.0,
            bar_outer_margin: 3.0,
            // hidden until the pointer is over the list: the bar shows up while one reads or scrolls it
            dormant_handle_opacity: 0.0,
            active_handle_opacity: 0.30,
            interact_handle_opacity: 0.50,
            dormant_background_opacity: 0.0,
            active_background_opacity: 0.0,
            interact_background_opacity: 0.0,
            ..ScrollStyle::floating()
        };
        s.interaction.tooltip_delay = 0.45;
        let v = &mut s.visuals;
        v.override_text_color = None;
        v.widgets.noninteractive.fg_stroke.color = l.text;
        v.weak_text_color = Some(l.text3);
        v.text_edit_bg_color = Some(Color32::TRANSPARENT);
        v.hyperlink_color = l.accent;
        v.warn_fg_color = l.warn;
        v.error_fg_color = l.bad;
        v.selection.bg_fill = alpha(l.accent, 0.32);
        v.selection.stroke = Stroke::new(1.0, l.accent);
        v.window_fill = l.raised;
        v.window_stroke = Stroke::new(1.0, l.hair);
        v.window_corner_radius = CornerRadius::same(l.r_card() as u8);
        v.menu_corner_radius = CornerRadius::same(l.r_card().min(12.0) as u8);
        let shadow = Color32::from_black_alpha(if l.dark() { 110 } else { 36 });
        v.window_shadow = Shadow {
            offset: [0, 16],
            blur: 40,
            spread: 0,
            color: shadow,
        };
        v.popup_shadow = Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: shadow,
        };
        v.panel_fill = Color32::TRANSPARENT;
        v.table.striped = false;
        v.table.header_fill = Color32::TRANSPARENT;
        v.table.hovered_row_fill = Some(l.hover());
        v.table.selected_row_fill = Some(l.selected());
        v.table.header_stroke = Stroke::new(1.0, alpha(l.text, if l.dark() { 0.12 } else { 0.14 }));
        v.table.row_stroke = Stroke::new(1.0, l.hair);
        v.table.column_stroke = Stroke::NONE;
        v.table.resize_stroke = Some(Stroke::new(1.0, l.hair));
        v.table.cell_margin = Margin::symmetric(theme::S2 as i8, 0);
    });
}

// ---------- text ----------
/// One line, cut with an ellipsis at `width`.
pub fn elided(p: &Painter, s: &str, font: FontId, color: Color32, width: f32) -> Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(s.to_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width.max(0.0));
    p.layout_job(job)
}

/// Paints one line vertically centred on `y`, starting at `x`; returns its width.
pub fn line(p: &Painter, x: f32, y: f32, s: &str, font: FontId, color: Color32, width: f32) -> f32 {
    let g = elided(p, s, font, color, width);
    let w = g.size().x;
    p.galley(pos2(x, (y - g.size().y / 2.0).round()), g, color);
    w
}

/// The same, right-aligned to `right`.
pub fn line_right(p: &Painter, right: f32, y: f32, s: &str, font: FontId, color: Color32) -> f32 {
    let g = p.layout_no_wrap(s.to_owned(), font, color);
    let w = g.size().x;
    p.galley(pos2(right - w, (y - g.size().y / 2.0).round()), g, color);
    w
}

pub fn icon(p: &Painter, center: Pos2, glyph: char, size: f32, color: Color32) {
    p.text(center, Align2::CENTER_CENTER, glyph, icon_font(size), color);
}

/// A label of a group: small, quiet.
pub fn section(ui: &mut Ui, text: &str) -> Response {
    let l = look(ui.ctx());
    ui.add(
        egui::Label::new(
            egui::RichText::new(text)
                .font(medium(theme::T_META))
                .color(l.text3),
        )
        .selectable(false),
    )
}

/// 1 234 567 with thin spaces.
pub fn num(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push('\u{202f}');
        }
        out.push(c);
    }
    out
}

/// 4,8 ГБ / 12 МБ / 640 КБ.
pub fn bytes(n: u64) -> String {
    let f = n as f64;
    let (v, unit) = if f >= 1073741824.0 {
        (f / 1073741824.0, tr("ГБ"))
    } else if f >= 1048576.0 {
        (f / 1048576.0, tr("МБ"))
    } else {
        (f / 1024.0, tr("КБ"))
    };
    if v >= 100.0 {
        format!("{v:.0} {unit}")
    } else {
        format!("{v:.1} {unit}").replace('.', ",")
    }
}

// ---------- motion of a control ----------
pub struct Motion {
    pub hover: f32,
    pub press: f32,
    /// Keyboard focus only: a ring is not shown after a click.
    pub focus: f32,
}

pub fn motion(ui: &Ui, r: &Response) -> Motion {
    let ctx = ui.ctx();
    let keys = r.has_focus()
        && r.focused_via()
            .is_some_and(|d| d != egui::FocusDirection::None);
    Motion {
        hover: theme::tween_bool(ctx, r.id.with("hover"), r.hovered(), FAST),
        press: theme::tween_bool(ctx, r.id.with("press"), r.is_pointer_button_down_on(), 0.09),
        focus: theme::tween_bool(ctx, r.id.with("focus"), keys, FAST),
    }
}

pub fn focus_ring(p: &Painter, rect: Rect, radius: f32, l: &Look, k: f32) {
    if k > 0.0 {
        p.rect_stroke(
            rect.expand(2.0),
            radius + 2.0,
            Stroke::new(2.0, alpha(l.accent, 0.8 * k)),
            StrokeKind::Outside,
        );
    }
}

// ---------- surfaces ----------
/// Blur of the background under a see-through surface; the style paints its own tint, rim and outline on top.
fn blur(opacity: f32) -> Glass {
    Glass {
        blur: 24.0,
        tint: [0.0; 4],
        saturation: 1.3,
        brightness: 0.0,
        refraction: 10.0,
        bevel: 12.0,
        dispersion: 0.25,
        rim: 0.0,
        rim_holo: 0.0,
        border: [0.0; 4],
        shadow: 0.0,
        shadow_blur: 0.0,
        shadow_y: 0.0,
        opacity,
        ..Glass::default()
    }
}

/// Real blur under see-through surfaces; `READER_GLASS=0` turns it off (slow software OpenGL, comparisons).
fn glass_on(fx: &Fx) -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| std::env::var_os("READER_GLASS").is_none_or(|v| v != "0")) && fx.available()
}

/// Paints the style's surface; `base` goes between its shadow and its fill (a solid or calming layer).
fn paint_surface(
    p: &Painter,
    fx: &Fx,
    rect: Rect,
    radius: f32,
    depth: f32,
    base: Option<Color32>,
    opacity: f32,
) {
    let l = look(p.ctx());
    let mut p = p.clone();
    p.multiply_opacity(opacity);
    let shapes = l.kit.surface(p.ctx(), rect, radius, l.mode, depth, l.t);
    let (shadows, rest): (Vec<Shape>, Vec<Shape>) = shapes
        .into_iter()
        .partition(|s| matches!(s, Shape::Rect(r) if r.blur_width > 0.0));
    p.add(Shape::Vec(shadows));
    if depth > 0.0 && l.see_through() && glass_on(fx) {
        fx.glass(&p, rect, radius, &blur(1.0)); // the painter already carries the opacity
    }
    if let Some(c) = base {
        p.rect_filled(rect, radius, c);
    }
    p.add(Shape::Vec(rest));
}

/// A card or a control of the style: `depth` 1 = panel, 0.5 = control, below 0 = pressed in (fields, tracks).
pub fn surface(p: &Painter, fx: &Fx, rect: Rect, radius: f32, depth: f32) {
    paint_surface(p, fx, rect, radius, depth, None, 1.0);
}

/// A floating panel of the window. On see-through styles a share of the window colour goes under the data.
pub fn panel(p: &Painter, fx: &Fx, rect: Rect) {
    let l = look(p.ctx());
    let k = l.calm();
    paint_surface(
        p,
        fx,
        rect,
        l.r_panel(),
        1.0,
        (k > 0.0).then(|| alpha(l.bg, k)),
        1.0,
    );
}

/// Something that floats over content (menus, notifications, the record card): solid enough that the text under it
/// does not show through.
pub fn float_surface(p: &Painter, fx: &Fx, rect: Rect, radius: f32, opacity: f32) {
    let l = look(p.ctx());
    let base = if l.see_through() && glass_on(fx) {
        alpha(l.bg, 0.68)
    } else {
        l.raised
    };
    paint_surface(p, fx, rect, radius, 1.0, Some(base), opacity);
}

pub fn hairline(p: &Painter, x: impl Into<egui::Rangef>, y: f32, l: &Look) {
    p.hline(x, y, Stroke::new(1.0, l.hair));
}

// ---------- buttons ----------
#[derive(Clone, Copy, PartialEq)]
enum Kind {
    /// The one main action of a view: the accent of the style.
    Solid,
    /// An ordinary action: a small surface of the style.
    Soft,
    /// Toolbar and icon buttons: nothing until hovered.
    Ghost,
}

pub struct Btn<'a> {
    text: &'a str,
    icon: Option<char>,
    kind: Kind,
    small: bool,
    enabled: bool,
    on: bool,
    tone: Option<Color32>,
    tip: Option<&'a str>,
}

pub fn btn(text: &str) -> Btn<'_> {
    Btn {
        text,
        icon: None,
        kind: Kind::Soft,
        small: false,
        enabled: true,
        on: false,
        tone: None,
        tip: None,
    }
}

/// A square button with only an icon; the hint says what it does.
pub fn icon_btn<'a>(glyph: char, tip: &'a str) -> Btn<'a> {
    Btn {
        text: "",
        icon: Some(glyph),
        kind: Kind::Ghost,
        small: false,
        enabled: true,
        on: false,
        tone: None,
        tip: Some(tip),
    }
}

impl<'a> Btn<'a> {
    pub fn icon(mut self, glyph: char) -> Self {
        self.icon = Some(glyph);
        self
    }
    pub fn solid(mut self) -> Self {
        self.kind = Kind::Solid;
        self
    }
    pub fn ghost(mut self) -> Self {
        self.kind = Kind::Ghost;
        self
    }
    pub fn small(mut self) -> Self {
        self.small = true;
        self
    }
    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }
    /// Held down: the thing this button opens is open, or the option is on.
    pub fn on(mut self, on: bool) -> Self {
        self.on = on;
        self
    }
    pub fn tone(mut self, color: Color32) -> Self {
        self.tone = Some(color);
        self
    }
    pub fn tip(mut self, tip: &'a str) -> Self {
        self.tip = Some(tip);
        self
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let l = look(ui.ctx());
        let h = if self.small { 28.0 } else { CTRL };
        let pad = if self.small { 10.0 } else { theme::S4 };
        let isz = if self.small { 15.0 } else { 16.0 };
        let galley = (!self.text.is_empty()).then(|| {
            ui.painter().layout_no_wrap(
                self.text.to_owned(),
                ctrl(&l, theme::T_SMALL),
                Color32::PLACEHOLDER,
            )
        });
        let tw = galley.as_ref().map_or(0.0, |g| g.size().x);
        let w = match (self.icon.is_some(), tw > 0.0) {
            (true, false) => h,
            (true, true) => pad - 2.0 + isz + 6.0 + tw + pad,
            _ => pad * 2.0 + tw,
        };
        let (rect, r) = ui.allocate_exact_size(
            vec2(w, h),
            if self.enabled {
                Sense::click()
            } else {
                Sense::hover()
            },
        );
        if ui.is_rect_visible(rect) {
            let m = motion(ui, &r);
            let mut p = ui.painter().clone();
            if !self.enabled {
                p.multiply_opacity(0.4);
            }
            let ctx = ui.ctx();
            let rect = rect.scale_from_center(1.0 - 0.03 * m.press);
            let radius = l.r_ctrl(h);
            let on = if self.on { 1.0 } else { 0.0 };
            let fg = match self.kind {
                Kind::Solid => {
                    p.add(Shape::Vec(
                        l.kit.accent_fill(ctx, rect, radius, l.mode, m.hover, l.t),
                    ));
                    l.on_accent
                }
                Kind::Soft => {
                    p.add(Shape::Vec(
                        l.kit.surface(ctx, rect, radius, l.mode, 0.5, l.t),
                    ));
                    p.rect_filled(rect, radius, alpha(l.text, 0.05 * m.hover + 0.04 * m.press));
                    l.text
                }
                Kind::Ghost => {
                    p.rect_filled(
                        rect,
                        radius,
                        alpha(l.text, (0.08 * m.hover + 0.05 * m.press).max(0.10 * on)),
                    );
                    mix(l.text2, l.text, m.hover.max(on))
                }
            };
            let fg = self.tone.unwrap_or(fg);
            focus_ring(&p, rect, radius, &l, m.focus);
            let cy = rect.center().y;
            match (self.icon, galley) {
                (Some(g), None) => icon(&p, rect.center(), g, isz + 1.0, fg),
                (Some(g), Some(text)) => {
                    let x = rect.left() + pad - 2.0;
                    icon(&p, pos2(x + isz / 2.0, cy), g, isz, fg);
                    p.galley_with_override_text_color(
                        pos2(x + isz + 6.0, (cy - text.size().y / 2.0).round()),
                        text,
                        fg,
                    );
                }
                (None, Some(text)) => {
                    let at = pos2(
                        rect.center().x - text.size().x / 2.0,
                        (cy - text.size().y / 2.0).round(),
                    );
                    p.galley_with_override_text_color(at, text, fg);
                }
                (None, None) => {}
            }
        }
        let r = if self.enabled {
            r.on_hover_cursor(egui::CursorIcon::PointingHand)
        } else {
            r
        };
        match self.tip {
            Some(text) => tip(r, text),
            None => r,
        }
    }
}

// ---------- small things ----------
pub fn tip(r: Response, text: &str) -> Response {
    r.on_hover_ui(|ui| {
        let l = look(ui.ctx());
        ui.set_max_width(360.0);
        ui.label(
            egui::RichText::new(text)
                .font(sans(theme::T_META))
                .color(l.text),
        );
    })
}

/// A key on the keyboard, for shortcuts next to the things they trigger.
pub fn keycap(ui: &mut Ui, key: &str) {
    let l = look(ui.ctx());
    let g = ui
        .painter()
        .layout_no_wrap(key.to_owned(), mono(11.0), l.text3);
    let (rect, _) =
        ui.allocate_exact_size(vec2((g.size().x + 10.0).max(20.0), 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, 5.0, alpha(l.text, 0.05));
    p.rect_stroke(rect, 5.0, Stroke::new(1.0, l.hair), StrokeKind::Inside);
    p.galley(
        pos2(
            rect.center().x - g.size().x / 2.0,
            (rect.center().y - g.size().y / 2.0).round(),
        ),
        g,
        l.text3,
    );
}

/// A small label in a pill: a type code, a state.
pub fn chip(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let l = look(ui.ctx());
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), mono(11.0), color);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 12.0, 20.0), Sense::hover());
    let p = ui.painter();
    p.rect_filled(rect, l.r_ctrl(20.0).min(6.0), alpha(color, 0.13));
    p.galley(
        pos2(
            rect.left() + 6.0,
            (rect.center().y - g.size().y / 2.0).round(),
        ),
        g,
        color,
    );
    r
}

/// The same pill painted at a point (its left edge, centred on `left_mid.y`); returns its width.
pub fn chip_at(p: &Painter, left_mid: Pos2, text: &str, color: Color32) -> f32 {
    let l = look(p.ctx());
    let g = p.layout_no_wrap(text.to_owned(), sans(11.5), color);
    let rect = Rect::from_min_size(
        pos2(left_mid.x, left_mid.y - 10.0),
        vec2(g.size().x + 14.0, 20.0),
    );
    p.rect_filled(rect, l.r_ctrl(20.0), alpha(color, 0.12));
    p.galley(
        pos2(
            rect.left() + 7.0,
            (rect.center().y - g.size().y / 2.0).round(),
        ),
        g,
        color,
    );
    rect.width()
}

/// The catalog's switch with a label; the label can be clicked too. Returns true when the value changed.
pub fn toggle_row(ui: &mut Ui, label: &str, hint: Option<&str>, value: &mut bool) -> bool {
    let l = look(ui.ctx());
    let mut changed = false;
    ui.horizontal(|ui| {
        ui.set_min_height(34.0);
        let room = ui.available_width() - 46.0 - theme::S3;
        let g = elided(ui.painter(), label, sans(theme::T_SMALL), l.text, room);
        let (rect, r) = ui.allocate_exact_size(vec2(room, 34.0), Sense::click());
        ui.painter().galley(
            pos2(rect.left(), (rect.center().y - g.size().y / 2.0).round()),
            g,
            l.text,
        );
        let r = match hint {
            Some(h) => tip(r, h),
            None => r,
        };
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if skin(&l).toggle(ui, value).changed() {
                changed = true;
            }
        });
        if r.clicked() {
            *value = !*value;
            changed = true;
        }
    });
    changed
}

// ---------- tabs ----------
/// Two or three views of one thing; the accent marker slides to the chosen one.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut Ui,
    id: Id,
    value: &mut T,
    items: &[(T, &str)],
) -> bool {
    let l = look(ui.ctx());
    let (h, pad, inset) = (CTRL, theme::S4, 3.0);
    let galleys: Vec<_> = items
        .iter()
        .map(|(_, s)| {
            ui.painter().layout_no_wrap(
                s.to_string(),
                ctrl(&l, theme::T_SMALL),
                Color32::PLACEHOLDER,
            )
        })
        .collect();
    let widths: Vec<f32> = galleys.iter().map(|g| g.size().x + pad * 2.0).collect();
    let (rect, _) = ui.allocate_exact_size(
        vec2(widths.iter().sum::<f32>() + inset * 2.0, h),
        Sense::hover(),
    );
    let p = ui.painter().clone();
    let ctx = ui.ctx().clone();
    p.add(Shape::Vec(l.kit.surface(
        &ctx,
        rect,
        l.r_ctrl(h),
        l.mode,
        -0.3,
        l.t,
    )));
    let mut x = rect.left() + inset;
    let mut cells = Vec::with_capacity(items.len());
    for w in &widths {
        cells.push(Rect::from_min_size(
            pos2(x, rect.top() + inset),
            vec2(*w, h - inset * 2.0),
        ));
        x += w;
    }
    let mut changed = false;
    let responses: Vec<Response> = cells
        .iter()
        .enumerate()
        .map(|(i, c)| {
            ui.interact(*c, id.with(i), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand)
        })
        .collect();
    for (i, r) in responses.iter().enumerate() {
        if r.clicked() && *value != items[i].0 {
            *value = items[i].0;
            changed = true;
        }
    }
    let inner_r = l.r_ctrl(h - inset * 2.0);
    if let Some(cur) = items.iter().position(|(v, _)| v == value) {
        let left = theme::tween(&ctx, id.with("x"), cells[cur].left() - rect.left(), MENU);
        let width = theme::tween(&ctx, id.with("w"), cells[cur].width(), MENU);
        let pill = Rect::from_min_size(
            pos2(rect.left() + left, cells[cur].top()),
            vec2(width, cells[cur].height()),
        );
        p.add(Shape::Vec(
            l.kit.accent_fill(&ctx, pill, inner_r, l.mode, 0.0, l.t),
        ));
    }
    for (i, (g, r)) in galleys.into_iter().zip(&responses).enumerate() {
        let m = motion(ui, r);
        let sel = items[i].0 == *value;
        let color = if sel {
            l.on_accent
        } else {
            mix(l.text2, l.text, m.hover)
        };
        focus_ring(&p, cells[i], inner_r, &l, m.focus);
        let at = pos2(
            cells[i].center().x - g.size().x / 2.0,
            (cells[i].center().y - g.size().y / 2.0).round(),
        );
        p.galley_with_override_text_color(at, g, color);
    }
    changed
}

// ---------- text field with a magnifier ----------
pub struct Field {
    pub response: Response,
    /// Enter was pressed in the field.
    pub submitted: bool,
}

pub fn search(ui: &mut Ui, id: Id, text: &mut String, hint: &str, width: f32) -> Field {
    let l = look(ui.ctx());
    let (rect, _) = ui.allocate_exact_size(vec2(width, CTRL), Sense::hover());
    let focused = ui.ctx().memory(|m| m.has_focus(id));
    let f = theme::tween_bool(ui.ctx(), id.with("focus"), focused, FAST);
    let p = ui.painter().clone();
    let radius = l.r_ctrl(CTRL);
    p.add(Shape::Vec(l.kit.surface(
        ui.ctx(),
        rect,
        radius,
        l.mode,
        -0.3,
        l.t,
    )));
    if f > 0.0 {
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, alpha(l.accent, 0.8 * f)),
            StrokeKind::Inside,
        );
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(3.0, alpha(l.accent, 0.18 * f)),
            StrokeKind::Outside,
        );
    }
    icon(
        &p,
        pos2(rect.left() + 18.0, rect.center().y),
        icons::SEARCH,
        15.0,
        mix(l.text3, l.text2, f),
    );
    let clear = !text.is_empty();
    let right = rect.right() - if clear { 30.0 } else { 12.0 };
    // the text field is one line high, centred in the box
    let line_h = ui.ctx().fonts_mut(|f| f.row_height(&sans(theme::T_SMALL)));
    let cy = rect.center().y;
    let inner = Rect::from_min_max(
        pos2(rect.left() + 34.0, cy - line_h / 2.0),
        pos2(right, cy + line_h / 2.0),
    );
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(egui::Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(sans(theme::T_SMALL))
        .text_color(l.text)
        .hint_text(
            egui::RichText::new(hint.to_owned())
                .font(sans(theme::T_SMALL))
                .color(l.text3),
        )
        .desired_width(inner.width());
    // in a child: `put` would move the cursor to the end of the text part, and what follows in a row would be
    // laid over the «×» (the cursor stays after the whole box, where `allocate_exact_size` put it)
    let response = ui
        .new_child(egui::UiBuilder::new().max_rect(inner).layout(egui::Layout::centered_and_justified(egui::Direction::TopDown)))
        .add(edit);
    let submitted = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    if clear {
        let x = Rect::from_center_size(
            pos2(rect.right() - 17.0, rect.center().y),
            Vec2::splat(22.0),
        );
        let r = ui.interact(x, id.with("clear"), Sense::click());
        let m = motion(ui, &r);
        p.rect_filled(x, 11.0, alpha(l.text, 0.10 * m.hover));
        icon(
            &p,
            x.center(),
            icons::X,
            14.0,
            mix(l.text3, l.text, m.hover),
        );
        if tip(r, tr("Очистить")).clicked() {
            text.clear();
            response.request_focus();
        }
    }
    Field {
        response,
        submitted,
    }
}

// ---------- progress ----------
/// A thin line that fills from the left; the value glides instead of jumping.
pub fn progress(ui: &Ui, id: Id, rect: Rect, fraction: f32) {
    let l = look(ui.ctx());
    let f = theme::tween(ui.ctx(), id, fraction.clamp(0.0, 1.0), 0.25);
    let p = ui.painter();
    let r = rect.height() / 2.0;
    p.add(Shape::Vec(l.kit.surface(
        ui.ctx(),
        rect,
        r,
        l.mode,
        -0.3,
        l.t,
    )));
    if f > 0.0 {
        let done = Rect::from_min_size(
            rect.min,
            vec2((rect.width() * f).max(rect.height()), rect.height()),
        );
        p.add(Shape::Vec(l.kit.accent_fill(
            ui.ctx(),
            done,
            r,
            l.mode,
            0.0,
            l.t,
        )));
    }
}

// ---------- floating card under a button ----------
/// Shows `add` in a card under `anchor`. A click elsewhere or Esc closes it; `add` returns true to close it itself.
#[allow(clippy::too_many_arguments)]
pub fn popover(
    ctx: &egui::Context,
    fx: &Fx,
    id: Id,
    open: &mut bool,
    anchor: Rect,
    align_right: bool,
    width: f32,
    add: impl FnOnce(&mut Ui) -> bool,
) {
    let a = theme::tween_bool(ctx, id.with("open"), *open, MENU);
    if !*open && a <= 0.001 {
        return;
    }
    let l = look(ctx);
    let pad = 8.0;
    let x = if align_right {
        anchor.right() - width
    } else {
        anchor.left()
    };
    let pos = pos2(x, anchor.bottom() + 8.0 - (1.0 - a) * 6.0);
    // the card is sized by its content, so the surface under it uses the size of the previous frame
    let size: Option<Vec2> = ctx.data(|d| d.get_temp(id.with("size")));
    let shown = if size.is_some() { a } else { 0.0 };
    let out = egui::Area::new(id)
        .order(egui::Order::Foreground)
        .fixed_pos(pos)
        .show(ctx, |ui| {
            if let Some(size) = size {
                float_surface(
                    ui.painter(),
                    fx,
                    Rect::from_min_size(pos, size),
                    l.r_card(),
                    shown,
                );
            }
            ui.set_opacity(shown);
            egui::Frame::NONE
                .inner_margin(pad)
                .show(ui, |ui| {
                    ui.set_width(width - pad * 2.0);
                    ui.spacing_mut().item_spacing.y = 2.0;
                    add(ui)
                })
                .inner
        });
    let rect = out.response.rect;
    if size != Some(rect.size()) {
        ctx.data_mut(|d| d.insert_temp(id.with("size"), rect.size()));
        ctx.request_repaint();
    }
    if *open {
        let esc = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        let away = ctx.input(|i| {
            i.pointer.any_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| !rect.contains(p) && !anchor.contains(p))
        });
        if out.inner || esc || away {
            *open = false;
        }
    }
}

/// A row of a popover: an action or an option with a tick.
pub fn menu_item(ui: &mut Ui, glyph: Option<char>, label: &str, checked: Option<bool>) -> Response {
    let l = look(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    let m = motion(ui, &r);
    let p = ui.painter().clone();
    let radius = l.r_ctrl(ROW).min(10.0);
    p.rect_filled(rect, radius, alpha(l.text, 0.08 * m.hover + 0.04 * m.press));
    focus_ring(&p, rect, radius, &l, m.focus);
    let mut x = rect.left() + 10.0;
    if let Some(g) = glyph {
        icon(
            &p,
            pos2(x + 8.0, rect.center().y),
            g,
            16.0,
            mix(l.text2, l.text, m.hover),
        );
        x += 26.0;
    }
    let room = rect.right() - x - if checked.is_some() { 30.0 } else { 10.0 };
    line(
        &p,
        x,
        rect.center().y,
        label,
        sans(theme::T_SMALL),
        l.text,
        room,
    );
    if checked == Some(true) {
        icon(
            &p,
            pos2(rect.right() - 18.0, rect.center().y),
            icons::CHECK,
            16.0,
            l.accent,
        );
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

// ---------- messages that appear and leave on their own ----------
#[derive(Clone, Copy, PartialEq)]
pub enum Tone {
    Info,
    Ok,
    Bad,
}

struct Toast {
    id: u64,
    tone: Tone,
    title: String,
    text: String,
    /// When it leaves on its own; errors stay until closed.
    until: Option<f64>,
    leaving: bool,
    shown: f32,
}

#[derive(Default)]
pub struct Toasts {
    items: Vec<Toast>,
    next: u64,
}

impl Toasts {
    pub fn push(
        &mut self,
        ctx: &egui::Context,
        tone: Tone,
        title: impl Into<String>,
        text: impl Into<String>,
    ) {
        let now = ctx.input(|i| i.time);
        self.next += 1;
        let until = (tone != Tone::Bad).then_some(now + 8.0);
        self.items.push(Toast {
            id: self.next,
            tone,
            title: title.into(),
            text: text.into(),
            until,
            leaving: false,
            shown: 0.0,
        });
        let live = self.items.iter().filter(|x| !x.leaving).count();
        if live > 4 {
            if let Some(old) = self.items.iter_mut().find(|x| !x.leaving) {
                old.leaving = true;
            }
        }
        ctx.request_repaint();
    }

    pub fn show(&mut self, ctx: &egui::Context, fx: &Fx) {
        let l = look(ctx);
        let now = ctx.input(|i| i.time);
        let screen = ctx.content_rect();
        let (w, gap, edge) = (380.0, theme::S2, theme::S4 + 4.0);
        let mut bottom = screen.bottom() - edge;
        for toast in self.items.iter_mut().rev() {
            let id = Id::NULL.with(("toast", toast.id));
            let a = theme::tween_bool(
                ctx,
                id.with("a"),
                !toast.leaving,
                if toast.leaving { FAST } else { ENTER },
            );
            toast.shown = a;
            let size: Option<Vec2> = ctx.data(|d| d.get_temp(id.with("size")));
            let h = size.map_or(0.0, |s| s.y);
            let shown = if size.is_some() { a } else { 0.0 };
            let pos = pos2(screen.right() - edge - w, bottom - h + (1.0 - a) * 12.0);
            let mut close = false;
            let out = egui::Area::new(id)
                .order(egui::Order::Foreground)
                .fixed_pos(pos)
                .show(ctx, |ui| {
                    if let Some(size) = size {
                        float_surface(
                            ui.painter(),
                            fx,
                            Rect::from_min_size(pos, size),
                            l.r_card(),
                            shown,
                        );
                    }
                    ui.set_opacity(shown);
                    egui::Frame::NONE
                        .inner_margin(egui::Margin::symmetric(14, 12))
                        .show(ui, |ui| {
                            ui.set_width(w - 28.0);
                            ui.spacing_mut().item_spacing = vec2(6.0, 4.0);
                            ui.horizontal(|ui| {
                                let (dot, _) =
                                    ui.allocate_exact_size(vec2(16.0, 28.0), Sense::hover());
                                let (glyph, color) = match toast.tone {
                                    Tone::Info => (icons::INFO, l.text2),
                                    Tone::Ok => (icons::CHECK, l.ok),
                                    Tone::Bad => (icons::TRIANGLE_ALERT, l.bad),
                                };
                                icon(ui.painter(), dot.center(), glyph, 16.0, color);
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if icon_btn(icons::X, tr("Закрыть")).small().show(ui).clicked()
                                        {
                                            close = true;
                                        }
                                        if !toast.text.is_empty()
                                            && icon_btn(icons::COPY, tr("Копировать текст"))
                                                .small()
                                                .show(ui)
                                                .clicked()
                                        {
                                            ui.ctx().copy_text(format!(
                                                "{}\n{}",
                                                toast.title, toast.text
                                            ));
                                        }
                                        ui.with_layout(
                                            egui::Layout::left_to_right(egui::Align::Center),
                                            |ui| {
                                                let title = egui::RichText::new(&toast.title)
                                                    .font(medium(theme::T_SMALL))
                                                    .color(l.text);
                                                ui.add(egui::Label::new(title).truncate());
                                            },
                                        );
                                    },
                                );
                            });
                            if !toast.text.is_empty() {
                                let text = egui::RichText::new(&toast.text)
                                    .font(sans(theme::T_META))
                                    .color(l.text2);
                                ui.add(egui::Label::new(text).wrap());
                            }
                        });
                });
            let rect = out.response.rect;
            if size != Some(rect.size()) {
                ctx.data_mut(|d| d.insert_temp(id.with("size"), rect.size()));
                ctx.request_repaint();
            }
            // a message under the pointer stays
            if ctx.pointer_hover_pos().is_some_and(|p| rect.contains(p)) {
                toast.until = toast.until.map(|u| u.max(now + 2.0));
            }
            match toast.until {
                Some(u) if now >= u => toast.leaving = true,
                Some(u) => ctx.request_repaint_after_secs((u - now) as f32 + 0.02),
                None => {}
            }
            if close {
                toast.leaving = true;
            }
            bottom -= (h + gap) * a;
        }
        self.items.retain(|x| !(x.leaving && x.shown <= 0.001));
    }
}

/// A pill that is on or off: an option that is always in sight (e.g. «Имена 1С» under a search field).
pub fn pill_toggle(ui: &mut Ui, glyph: char, text: &str, on: &mut bool) -> Response {
    let l = look(ui.ctx());
    let h = 26.0;
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(theme::T_META), Color32::PLACEHOLDER);
    let w = g.size().x + 14.0 + 16.0 + 6.0;
    let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    let m = motion(ui, &r);
    let p = ui.painter();
    let radius = l.r_ctrl(h);
    if *on {
        p.rect_filled(rect, radius, alpha(l.accent, 0.16 + 0.06 * m.hover));
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1.0, alpha(l.accent, 0.55)),
            StrokeKind::Inside,
        );
    } else {
        p.rect_filled(rect, radius, alpha(l.text, 0.04 + 0.05 * m.hover));
        p.rect_stroke(rect, radius, Stroke::new(1.0, l.hair), StrokeKind::Inside);
    }
    let fg = if *on { l.text } else { l.text2 };
    icon(
        p,
        pos2(rect.left() + 7.0 + 8.0, rect.center().y),
        if *on { icons::CHECK } else { glyph },
        13.0,
        if *on { l.accent } else { l.text3 },
    );
    p.galley(
        pos2(
            rect.left() + 7.0 + 16.0 + 6.0,
            (rect.center().y - g.size().y / 2.0).round(),
        ),
        g,
        fg,
    );
    focus_ring(p, rect, radius, &l, m.focus);
    if r.clicked() {
        *on = !*on;
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A pill that is on or off with a coloured dot instead of an icon: a filter by kind («Блокирующие 120»),
/// the colour being the kind's. Returns true when the value changed.
pub fn dot_toggle(ui: &mut Ui, color: Color32, text: &str, on: &mut bool) -> bool {
    let l = look(ui.ctx());
    let h = CTRL;
    let g = ui
        .painter()
        .layout_no_wrap(text.to_owned(), sans(theme::T_SMALL), Color32::PLACEHOLDER);
    let w = g.size().x + 12.0 + 8.0 + 8.0 + 12.0;
    let (rect, r) = ui.allocate_exact_size(vec2(w, h), Sense::click());
    if ui.is_rect_visible(rect) {
        let m = motion(ui, &r);
        let p = ui.painter();
        let radius = l.r_ctrl(h);
        if *on {
            p.rect_filled(rect, radius, alpha(l.accent, 0.14 + 0.06 * m.hover));
            p.rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, alpha(l.accent, 0.55)),
                StrokeKind::Inside,
            );
        } else {
            p.rect_filled(rect, radius, alpha(l.text, 0.04 + 0.05 * m.hover));
            p.rect_stroke(rect, radius, Stroke::new(1.0, l.hair), StrokeKind::Inside);
        }
        let dot = pos2(rect.left() + 12.0 + 4.0, rect.center().y);
        p.circle_filled(dot, 4.0, if *on { color } else { alpha(color, 0.55) });
        p.galley(
            pos2(
                rect.left() + 12.0 + 8.0 + 8.0,
                (rect.center().y - g.size().y / 2.0).round(),
            ),
            g,
            if *on { l.text } else { l.text2 },
        );
        focus_ring(p, rect, radius, &l, m.focus);
    }
    let changed = r.clicked();
    if changed {
        *on = !*on;
    }
    r.on_hover_cursor(egui::CursorIcon::PointingHand);
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_read_well() {
        assert_eq!(num(0), "0");
        assert_eq!(num(1234567), "1\u{202f}234\u{202f}567");
        assert_eq!(bytes(5 * 1073741824 / 2), "2,5 ГБ");
        assert_eq!(bytes(640 * 1024), "640 КБ");
    }
}
