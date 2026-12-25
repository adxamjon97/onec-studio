//! The page of a spreadsheet document (.mxl or a template's Template.xml, ST-39d): the cells as 1C draws them
//! (column widths, merged cells, fonts, alignment, borders), parameters in brackets, named areas on the side.
use crate::i18n::tr;
use crate::kit;
use crate::theme::{self, Look, S2, S3};
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, RichText, Stroke};
use onec_convert::sheet::Sheet;
use std::collections::HashMap;
use std::path::PathBuf;

const ROW_H: f32 = 20.0;
const HEAD: f32 = 22.0;
const LEFT: f32 = 40.0;

pub struct MxlView {
    pub path: PathBuf,
    sheet: Sheet,
    /// the named area picked on the side (its rows are marked)
    area: Option<usize>,
    pub close: bool,
}

impl MxlView {
    pub fn new(path: PathBuf, sheet: Sheet) -> MxlView {
        MxlView { path, sheet, area: None, close: false }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, l: &Look) {
        let s = &self.sheet;
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            let name = self.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            ui.label(RichText::new(tr("Табличный документ")).font(kit::medium(theme::T_TITLE)).color(l.text));
            ui.add(egui::Label::new(RichText::new(name).font(kit::sans(theme::T_SMALL)).color(l.text3)).truncate());
            ui.label(
                RichText::new(format!("{} {} · {} {} · {} {}", kit::num(s.height as u64), tr("строк"), kit::num(s.columns() as u64), tr("колонок"), s.areas.len(), tr("областей")))
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text3),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::btn(tr("Закрыть")).show(ui).clicked() {
                    self.close = true;
                }
            });
        });
        ui.add_space(S2);
        let avail = ui.available_rect_before_wrap();
        let side_w = if s.areas.is_empty() { 0.0 } else { 220.0f32.min(avail.width() * 0.3) };
        let side = Rect::from_min_size(avail.min, vec2(side_w, avail.height()));
        let main = Rect::from_min_max(pos2(side.right() + if side_w > 0.0 { S3 } else { 0.0 }, avail.top()), avail.max);
        if side_w > 0.0 {
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::top_down(egui::Align::Min)));
            ui.label(RichText::new(tr("Области")).font(kit::sans(theme::T_META)).color(l.text3));
            ui.add_space(S2);
            egui::ScrollArea::vertical().id_salt("mxl-areas").show(&mut ui, |ui| {
                for (i, a) in self.sheet.areas.iter().enumerate() {
                    let on = self.area == Some(i);
                    let rows = if a.rows.0 == a.rows.1 { format!("{}", a.rows.0 + 1) } else { format!("{}–{}", a.rows.0 + 1, a.rows.1 + 1) };
                    let r = ui.add(
                        egui::Label::new(RichText::new(format!("{}   {rows}", a.name)).font(kit::sans(theme::T_SMALL)).color(if on { l.accent } else { l.text }))
                            .truncate()
                            .sense(egui::Sense::click()),
                    );
                    if r.clicked() {
                        self.area = if on { None } else { Some(i) };
                    }
                }
            });
        }
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(main).layout(egui::Layout::top_down(egui::Align::Min)));
        self.grid(&mut ui, l, main);
    }

    fn grid(&self, ui: &mut egui::Ui, l: &Look, main: Rect) {
        let s = &self.sheet;
        let ncols = s.columns().max(1) + 1;
        // x of the main column set (headers); a row of another set has its own
        let xs = |set: &Option<String>| -> Vec<f32> {
            let mut v = vec![0.0];
            for c in 0..ncols + 1 {
                let w = s.width(set, c).max(8.0);
                v.push(v[c] + w);
            }
            v
        };
        let main_x = xs(&None);
        let sets: HashMap<Option<String>, Vec<f32>> = s.rows.iter().map(|r| (r.columns.clone(), xs(&r.columns))).collect();
        let rows: HashMap<usize, &onec_convert::sheet::Row> = s.rows.iter().map(|r| (r.index, r)).collect();
        let nrows = s.height.max(s.rows.last().map_or(0, |r| r.index + 1));
        // row tops
        let mut ys = vec![0.0f32];
        for r in 0..nrows {
            // the row's own height (large values are in tenths), at least what its biggest font needs
            let own = rows.get(&r).map(|r| r.height).filter(|h| *h > 0.0).map_or(0.0, |h| if h > 60.0 { h / 10.0 } else { h } * 1.33);
            let font = rows.get(&r).map_or(0.0, |r| r.cells.iter().map(|c| c.look.size * 1.33 * 1.5).fold(0.0, f32::max));
            let h = own.max(font).max(ROW_H);
            ys.push(ys[r] + h);
        }
        let total = vec2(LEFT + main_x[ncols], HEAD + ys[nrows]);
        let paper = Color32::from_rgb(0xfb, 0xfb, 0xf8);
        let ink = Color32::from_rgb(0x20, 0x22, 0x26);
        let grid_c = Color32::from_rgb(0xdd, 0xde, 0xe2);
        let area_rows = self.area.and_then(|i| s.areas.get(i)).map(|a| a.rows);
        egui::ScrollArea::both().id_salt("mxl-grid").max_height(main.height()).auto_shrink([false, false]).show(ui, |ui| {
            let (rect, _) = ui.allocate_exact_size(total, egui::Sense::hover());
            let p = ui.painter_at(rect.intersect(ui.clip_rect()));
            let o = rect.min;
            p.rect_filled(Rect::from_min_size(o + vec2(LEFT, HEAD), vec2(main_x[ncols], ys[nrows])), 0.0, paper);
            // headers
            for c in 0..ncols {
                let r = Rect::from_min_max(o + vec2(LEFT + main_x[c], 0.0), o + vec2(LEFT + main_x[c + 1], HEAD));
                p.text(r.center(), Align2::CENTER_CENTER, (c + 1).to_string(), FontId::proportional(11.0), l.text3);
            }
            for x in &main_x[..=ncols] {
                p.vline(o.x + LEFT + x, o.y + HEAD..=o.y + HEAD + ys[nrows], Stroke::new(1.0, grid_c));
            }
            let clip = ui.clip_rect();
            for r in 0..nrows {
                let y0 = o.y + HEAD + ys[r];
                let y1 = o.y + HEAD + ys[r + 1];
                if y1 < clip.top() || y0 > clip.bottom() {
                    continue;
                }
                let marked = area_rows.is_some_and(|(a, b)| r >= a && r <= b);
                let head = Rect::from_min_max(pos2(o.x, y0), pos2(o.x + LEFT, y1));
                p.text(head.center(), Align2::CENTER_CENTER, (r + 1).to_string(), FontId::proportional(11.0), if marked { l.accent } else { l.text3 });
                if marked {
                    p.rect_filled(Rect::from_min_max(pos2(o.x + LEFT, y0), pos2(o.x + LEFT + main_x[ncols], y1)), 0.0, l.accent.gamma_multiply(0.12));
                }
                p.hline(o.x + LEFT..=o.x + LEFT + main_x[ncols], y1, Stroke::new(1.0, grid_c));
                let Some(row) = rows.get(&r) else { continue };
                let x = sets.get(&row.columns).unwrap_or(&main_x);
                for c in &row.cells {
                    let span = s.merges.iter().find(|m| m.row == r && m.col == c.col);
                    let c1 = (c.col + span.map_or(1, |m| m.cols)).min(x.len() - 1);
                    let y_end = span.map_or(y1, |m| o.y + HEAD + ys[(r + m.rows).min(nrows)]);
                    let cell = Rect::from_min_max(pos2(o.x + LEFT + x[c.col.min(x.len() - 1)], y0), pos2(o.x + LEFT + x[c1], y_end));
                    if c.look.border {
                        p.rect_stroke(cell, 0.0, Stroke::new(1.0, Color32::from_gray(90)), egui::StrokeKind::Inside);
                    }
                    let (text, color) = match &c.parameter {
                        Some(pn) if c.text.is_empty() => (format!("[{pn}]"), Color32::from_rgb(0x1f, 0x5f, 0xc8)),
                        _ => (c.text.clone(), if c.look.parameter { Color32::from_rgb(0x1f, 0x5f, 0xc8) } else { ink }),
                    };
                    if text.is_empty() {
                        continue;
                    }
                    let size = if c.look.size > 0.0 { (c.look.size * 1.33).clamp(9.0, 40.0) } else { 13.0 };
                    let font = if c.look.bold { kit::medium(size) } else { kit::sans(size) };
                    let inner = cell.shrink2(vec2(3.0, 1.0));
                    let g = p.layout(text.lines().next().unwrap_or("").to_string(), font, color, f32::INFINITY);
                    let gx = match c.look.align {
                        1 => inner.center().x - g.size().x / 2.0,
                        2 => inner.right() - g.size().x,
                        _ => inner.left(),
                    };
                    // text past its cell runs on when the next cells are empty, as in 1C; clip at the grid's end
                    p.with_clip_rect(Rect::from_min_max(pos2(inner.left(), cell.top()), pos2(o.x + LEFT + main_x[ncols], cell.bottom())))
                        .galley(pos2(gx, inner.center().y - g.size().y / 2.0), g, color);
                }
            }
        });
    }
}
