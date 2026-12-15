//! Our own window frame: the top strip moves the window, the edges resize it, three buttons do the rest.
use crate::i18n::tr;
use crate::{icons, kit};
use eframe::egui::{self, pos2, CursorIcon, Id, Rect, ResizeDirection, Sense, ViewportCommand};
use eframe::{egui_glow, glow};
use std::sync::Arc;

/// Radius of the corners of the window with our own frame, in points.
pub const CORNER: f32 = 10.0;

pub fn maximized(ctx: &egui::Context) -> bool {
    ctx.input(|i| i.viewport().maximized.unwrap_or(false))
}

/// Empty space that moves the window when dragged and maximizes it on a double click.
/// Add it before the controls that lie on it, so they stay on top.
pub fn drag_area(ui: &egui::Ui, rect: Rect, id: Id) {
    let ctx = ui.ctx();
    let r = ui.interact(rect, id, Sense::click_and_drag());
    if r.double_clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!maximized(ctx)));
    } else if r.drag_started_by(egui::PointerButton::Primary) {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
}

/// Close, maximize or restore, minimize: in this order, for a right-to-left row.
pub fn buttons(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    if kit::icon_btn(icons::X, tr("Закрыть")).show(ui).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Close);
    }
    let max = maximized(&ctx);
    let (glyph, hint) = if max {
        (icons::COPY, tr("Вернуть размер"))
    } else {
        (icons::SQUARE, tr("Развернуть"))
    };
    if kit::icon_btn(glyph, hint).show(ui).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
    }
    if kit::icon_btn(icons::MINUS, tr("Свернуть")).show(ui).clicked() {
        ctx.send_viewport_cmd(ViewportCommand::Minimized(true));
    }
}

/// Thin zones along the edges of the window that resize it. Add them last, so they lie on top of everything.
pub fn resize_edges(ui: &egui::Ui, full: Rect) {
    let ctx = ui.ctx();
    if maximized(ctx) {
        return;
    }
    let (e, c) = (5.0, 14.0);
    let (l, t, r, b) = (full.left(), full.top(), full.right(), full.bottom());
    let zone = |x0: f32, y0: f32, x1: f32, y1: f32| Rect::from_min_max(pos2(x0, y0), pos2(x1, y1));
    let zones = [
        (
            zone(l, t, r, t + e),
            ResizeDirection::North,
            CursorIcon::ResizeVertical,
        ),
        (
            zone(l, b - e, r, b),
            ResizeDirection::South,
            CursorIcon::ResizeVertical,
        ),
        (
            zone(l, t, l + e, b),
            ResizeDirection::West,
            CursorIcon::ResizeHorizontal,
        ),
        (
            zone(r - e, t, r, b),
            ResizeDirection::East,
            CursorIcon::ResizeHorizontal,
        ),
        (
            zone(l, t, l + c, t + c),
            ResizeDirection::NorthWest,
            CursorIcon::ResizeNwSe,
        ),
        (
            zone(r - c, b - c, r, b),
            ResizeDirection::SouthEast,
            CursorIcon::ResizeNwSe,
        ),
        (
            zone(r - c, t, r, t + c),
            ResizeDirection::NorthEast,
            CursorIcon::ResizeNeSw,
        ),
        (
            zone(l, b - c, l + c, b),
            ResizeDirection::SouthWest,
            CursorIcon::ResizeNeSw,
        ),
    ];
    for (i, (rect, dir, cursor)) in zones.into_iter().enumerate() {
        let r = ui.interact(
            rect,
            Id::unique(("window-edge", i)),
            Sense::click_and_drag(),
        );
        if r.hovered() || r.dragged() {
            ctx.set_cursor_icon(cursor);
        }
        if r.hovered() && ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}

/// Rounds the corners of the window with our own frame: the pixels outside a quarter circle in each corner are
/// cleared to transparent (the window is created transparent). Paint it last, over everything, and a thin outline
/// after it. Nothing is done when maximized or fullscreen: such a window has square corners.
pub fn round_corners(ctx: &egui::Context, l: &crate::theme::Look) {
    let full = ctx.content_rect();
    if maximized(ctx) || ctx.input(|i| i.viewport().fullscreen.unwrap_or(false)) {
        return;
    }
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Debug,
        egui::Id::NULL.with("corners"),
    ));
    let cb = egui_glow::CallbackFn::new(move |info, _painter| {
        use glow::HasContext as _;
        let gl = _painter.gl();
        let [w, h] = info.screen_size_px;
        let r = (CORNER * info.pixels_per_point).round() as i32;
        let (w, h) = (w as i32, h as i32);
        if r <= 0 || w < 2 * r || h < 2 * r {
            return;
        }
        unsafe {
            gl.enable(glow::SCISSOR_TEST);
            gl.clear_color(0.0, 0.0, 0.0, 0.0);
            for k in 0..r {
                // distance of this row from the centre of the corner circle, measured at the middle of the pixel
                let dy = r as f32 - k as f32 - 0.5;
                let cut =
                    (r as f32 - (r as f32 * r as f32 - dy * dy).max(0.0).sqrt()).round() as i32;
                if cut <= 0 {
                    continue;
                }
                // GL counts rows from the bottom: row k from the top is h - 1 - k
                for y in [h - 1 - k, k] {
                    gl.scissor(0, y, cut, 1);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                    gl.scissor(w - cut, y, cut, 1);
                    gl.clear(glow::COLOR_BUFFER_BIT);
                }
            }
        }
    });
    painter.add(egui::PaintCallback {
        rect: full,
        callback: Arc::new(cb),
    });
    painter.rect_stroke(
        full.shrink(0.5),
        CORNER,
        egui::Stroke::new(1.0, l.hair),
        egui::StrokeKind::Middle,
    );
}
