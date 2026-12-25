//! A sketch of a managed form from its description: groups in rows and columns, fields with their titles,
//! flags, switches, buttons, tables with columns and pages as tabs. It shows how the form is built, not how
//! 1C paints it. Everything can be pressed to try it: tabs switch, submenus open, fields take text, flags and
//! switches change, rows of tables are chosen; commands of 1C do not run.
use crate::i18n::tr;
use crate::icons;
use crate::kit;
use crate::theme::{self, alpha, Look};
use eframe::egui::{self, pos2, vec2, Color32, Rect, RichText, Sense, Stroke, StrokeKind};
use onec_1cd::forms::{words, Element, Kind};
use std::collections::HashMap;

const FIELD_H: f32 = 24.0;
const TITLE_W: f32 = 170.0;

/// What was done on the form while trying it, by names of elements.
#[derive(Default)]
pub struct Pages {
    /// The open page of each group of pages.
    open: HashMap<String, usize>,
    /// Text typed into fields.
    text: HashMap<String, String>,
    /// Flags that are on.
    flags: HashMap<String, bool>,
    /// The chosen switch of each group.
    radio: HashMap<String, String>,
    /// The chosen row of each table.
    row: HashMap<String, usize>,
    /// The group the elements being drawn belong to (for switches).
    group: String,
    /// The last command pressed, to say it does not run here.
    pub pressed: Option<String>,
    /// Where each element was drawn on the last frame (screen rects, by name): a drop on the sketch finds its
    /// element here.
    pub rects: Vec<(String, Rect)>,
}

impl Pages {
    /// The innermost element drawn at `pos`.
    pub fn element_at(&self, pos: egui::Pos2) -> Option<(&str, Rect)> {
        self.rects.iter().filter(|(_, r)| r.contains(pos)).min_by(|a, b| a.1.area().total_cmp(&b.1.area())).map(|(n, r)| (n.as_str(), *r))
    }
}

impl Pages {
    pub fn clear(&mut self) {
        *self = Pages::default();
    }
}

/// The form: its command bar on top, the body below.
pub fn show(ui: &mut egui::Ui, els: &[Element], l: &Look, pages: &mut Pages) {
    ui.spacing_mut().item_spacing = vec2(8.0, 6.0);
    pages.group.clear();
    pages.rects.clear();
    for e in els.iter().filter(|e| e.kind == Kind::CommandBar) {
        command_bar(ui, e, l, pages);
        ui.add_space(4.0);
    }
    for e in els.iter().filter(|e| e.kind != Kind::CommandBar) {
        element(ui, e, l, pages);
    }
}

fn element(ui: &mut egui::Ui, e: &Element, l: &Look, pages: &mut Pages) {
    let r = ui.scope(|ui| element_body(ui, e, l, pages)).response.rect;
    pages.rects.push((e.name.clone(), r));
}

fn element_body(ui: &mut egui::Ui, e: &Element, l: &Look, pages: &mut Pages) {
    match &e.kind {
        Kind::Group { horizontal } => group(ui, e, *horizontal, l, pages),
        Kind::Page => column(ui, &e.children, l, pages),
        Kind::Pages => tabs(ui, e, l, pages),
        Kind::CommandBar | Kind::ButtonGroup => command_bar(ui, e, l, pages),
        Kind::Submenu => submenu(ui, e, l, pages),
        Kind::Input | Kind::OtherField => field(ui, e, l, false, pages),
        Kind::Label => field(ui, e, l, true, pages),
        Kind::Check => mark(ui, e, l, false, pages),
        Kind::Radio => mark(ui, e, l, true, pages),
        Kind::Picture | Kind::Image => picture(ui, l),
        Kind::Text => {
            ui.label(
                RichText::new(e.caption())
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text2),
            );
        }
        Kind::Button => {
            if button(ui, &button_caption(e), l).clicked() {
                pages.pressed = Some(button_caption(e));
            }
        }
        Kind::Hyperlink => {
            let r = ui.add(
                egui::Label::new(
                    RichText::new(button_caption(e))
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.accent)
                        .underline(),
                )
                .extend()
                .sense(Sense::click()),
            );
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                pages.pressed = Some(button_caption(e));
            }
        }
        Kind::Table => table(ui, e, l, pages),
        Kind::Unknown => column(ui, &e.children, l, pages),
    }
}

fn column(ui: &mut egui::Ui, items: &[Element], l: &Look, pages: &mut Pages) {
    ui.vertical(|ui| {
        for c in items {
            element(ui, c, l, pages);
        }
    });
}

/// A group: a row or a column; its title when it was given by hand.
fn group(ui: &mut egui::Ui, e: &Element, horizontal: bool, l: &Look, pages: &mut Pages) {
    let titled = !e.title.is_empty()
        && !e.title.starts_with("Группа")
        && e.title != words(e.name.trim_start_matches("Группа"));
    // switches of one choice sit in the nearest group that holds several of them
    let outer = if radios(e) > 1 {
        Some(std::mem::replace(&mut pages.group, e.name.clone()))
    } else {
        None
    };
    ui.vertical(|ui| {
        if titled {
            ui.add_space(4.0);
            ui.label(
                RichText::new(&e.title)
                    .font(kit::medium(theme::T_SMALL))
                    .color(l.text),
            );
            let y = ui.cursor().top();
            ui.painter()
                .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, l.hair));
            ui.add_space(4.0);
        }
        if horizontal {
            ui.horizontal_top(|ui| {
                for c in &e.children {
                    ui.vertical(|ui| element(ui, c, l, pages));
                }
            });
        } else {
            for c in &e.children {
                element(ui, c, l, pages);
            }
        }
    });
    if let Some(o) = outer {
        pages.group = o;
    }
}

/// Switches inside an element.
fn radios(e: &Element) -> usize {
    e.children
        .iter()
        .map(|c| usize::from(c.kind == Kind::Radio) + radios(c))
        .sum()
}

/// Pages as tabs: one is shown, a click on a tab shows another.
fn tabs(ui: &mut egui::Ui, e: &Element, l: &Look, pages: &mut Pages) {
    let shown: Vec<&Element> = e.children.iter().filter(|c| c.kind == Kind::Page).collect();
    if shown.is_empty() {
        return column(ui, &e.children, l, pages);
    }
    let open = pages
        .open
        .get(&e.name)
        .copied()
        .unwrap_or(0)
        .min(shown.len() - 1);
    ui.add_space(4.0);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (k, p) in shown.iter().enumerate() {
            let on = k == open;
            let text = RichText::new(p.caption())
                .font(if on {
                    kit::medium(theme::T_SMALL)
                } else {
                    kit::sans(theme::T_SMALL)
                })
                .color(if on { l.text } else { l.text2 });
            let g = ui.painter().layout_no_wrap(
                text.text().to_string(),
                if on {
                    kit::medium(theme::T_SMALL)
                } else {
                    kit::sans(theme::T_SMALL)
                },
                Color32::PLACEHOLDER,
            );
            let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 28.0), Sense::click());
            let p = ui.painter();
            if on {
                p.rect_filled(rect, 6.0, alpha(l.text, 0.08));
                p.hline(
                    rect.x_range().shrink(6.0),
                    rect.bottom() - 1.0,
                    Stroke::new(2.0, l.accent),
                );
            } else if r.hovered() {
                p.rect_filled(rect, 6.0, alpha(l.text, 0.04));
            }
            p.galley(
                pos2(rect.left() + 10.0, rect.center().y - g.size().y / 2.0),
                g,
                if on { l.text } else { l.text2 },
            );
            if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                pages.open.insert(e.name.clone(), k);
            }
        }
    });
    let y = ui.cursor().top();
    ui.painter()
        .hline(ui.max_rect().x_range(), y, Stroke::new(1.0, l.hair));
    ui.add_space(6.0);
    let page = shown[open];
    column(ui, &page.children, l, pages);
}

/// «Title  [            ]»: an input field that takes text, or a label field (no frame).
fn field(ui: &mut egui::Ui, e: &Element, l: &Look, label: bool, pages: &mut Pages) {
    let title = e.caption();
    ui.horizontal(|ui| {
        let (t, _) = ui.allocate_exact_size(vec2(TITLE_W, FIELD_H), Sense::hover());
        kit::line(
            ui.painter(),
            t.left(),
            t.center().y,
            &title,
            kit::sans(theme::T_SMALL),
            l.text2,
            TITLE_W - 6.0,
        );
        if label {
            let (b, _) = ui.allocate_exact_size(vec2(180.0, FIELD_H), Sense::hover());
            ui.painter().hline(
                b.x_range(),
                b.bottom() - 4.0,
                Stroke::new(1.0, alpha(l.text, 0.12)),
            );
            return;
        }
        let text = pages.text.entry(e.name.clone()).or_default();
        let edit = egui::TextEdit::singleline(text)
            .id_salt(("form-field", &e.name))
            .desired_width(180.0 - 12.0)
            .font(kit::sans(theme::T_SMALL))
            .text_color(l.text)
            .frame(egui::Frame::new())
            .margin(egui::Margin::symmetric(6, 4))
            .align(egui::Align2::LEFT_CENTER);
        let (b, _) = ui.allocate_exact_size(vec2(180.0, FIELD_H), Sense::hover());
        let r = ui.put(b.shrink2(vec2(6.0, 0.0)), edit);
        let p = ui.painter();
        p.rect_filled(b, 5.0, alpha(l.text, 0.04));
        let stroke = if r.has_focus() {
            Stroke::new(1.5, l.accent)
        } else if r.hovered() {
            Stroke::new(1.0, alpha(l.text, 0.3))
        } else {
            Stroke::new(1.0, alpha(l.text, 0.18))
        };
        p.rect_stroke(b, 5.0, stroke, StrokeKind::Inside);
    });
}

/// A flag (square) or a switch (circle) with its title; a click changes it. Switches of one group are one
/// choice.
fn mark(ui: &mut egui::Ui, e: &Element, l: &Look, round: bool, pages: &mut Pages) {
    let on = if round {
        pages.radio.get(&pages.group).is_some_and(|n| *n == e.name)
    } else {
        pages.flags.get(&e.name).copied().unwrap_or(false)
    };
    let r = ui
        .horizontal(|ui| {
            let (b, _) = ui.allocate_exact_size(vec2(16.0, FIELD_H), Sense::hover());
            let r = Rect::from_center_size(b.center(), vec2(14.0, 14.0));
            let p = ui.painter();
            if on {
                p.rect_filled(r, if round { 7.0 } else { 3.0 }, l.accent);
                if round {
                    p.circle_filled(r.center(), 3.0, Color32::WHITE);
                } else {
                    p.line(
                        vec![
                            pos2(r.left() + 3.0, r.center().y),
                            pos2(r.center().x - 1.0, r.bottom() - 3.5),
                            pos2(r.right() - 3.0, r.top() + 3.5),
                        ],
                        Stroke::new(1.8, Color32::WHITE),
                    );
                }
            } else {
                p.rect_stroke(
                    r,
                    if round { 7.0 } else { 3.0 },
                    Stroke::new(1.3, alpha(l.text, 0.45)),
                    StrokeKind::Inside,
                );
            }
            ui.label(
                RichText::new(e.caption())
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text),
            );
        })
        .response
        .interact(Sense::click());
    if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
        if round {
            pages.radio.insert(pages.group.clone(), e.name.clone());
        } else {
            pages.flags.insert(e.name.clone(), !on);
        }
    }
}

fn picture(ui: &mut egui::Ui, l: &Look) {
    let (b, _) = ui.allocate_exact_size(vec2(40.0, 28.0), Sense::hover());
    let p = ui.painter();
    p.rect_stroke(
        b,
        4.0,
        Stroke::new(1.0, alpha(l.text, 0.2)),
        StrokeKind::Inside,
    );
    kit::icon(p, b.center(), icons::LAYOUT_GRID, 13.0, l.text3);
}

fn button(ui: &mut egui::Ui, text: &str, l: &Look) -> egui::Response {
    let g = ui.painter().layout_no_wrap(
        text.to_string(),
        kit::sans(theme::T_SMALL),
        Color32::PLACEHOLDER,
    );
    let (b, r) = ui.allocate_exact_size(vec2(g.size().x + 20.0, 26.0), Sense::click());
    let p = ui.painter();
    let fill = if r.is_pointer_button_down_on() {
        0.16
    } else if r.hovered() {
        0.11
    } else {
        0.07
    };
    p.rect_filled(b, 6.0, alpha(l.text, fill));
    p.rect_stroke(
        b,
        6.0,
        Stroke::new(1.0, alpha(l.text, 0.16)),
        StrokeKind::Inside,
    );
    p.galley(
        pos2(b.left() + 10.0, b.center().y - g.size().y / 2.0),
        g,
        l.text,
    );
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A submenu: a button that opens the list of its commands.
fn submenu(ui: &mut egui::Ui, e: &Element, l: &Look, pages: &mut Pages) {
    let r = button(ui, &format!("{} ▾", e.caption()), l);
    egui::Popup::menu(&r).show(|ui| {
        ui.set_min_width(180.0);
        let mut any = false;
        fn walk(ui: &mut egui::Ui, e: &Element, pages: &mut Pages, any: &mut bool) {
            for c in &e.children {
                match c.kind {
                    Kind::Button | Kind::Hyperlink => {
                        *any = true;
                        if ui.button(button_caption(c)).clicked() {
                            pages.pressed = Some(button_caption(c));
                            ui.close();
                        }
                    }
                    Kind::Submenu => {
                        *any = true;
                        ui.menu_button(c.caption(), |ui| walk(ui, c, pages, &mut true));
                    }
                    Kind::ButtonGroup | Kind::CommandBar | Kind::Unknown => {
                        walk(ui, c, pages, any);
                        ui.separator();
                    }
                    _ => {}
                }
            }
        }
        walk(ui, e, pages, &mut any);
        if !any {
            ui.label(
                RichText::new(tr("Команды подменю заполняются 1С при открытии формы"))
                    .font(kit::sans(theme::T_META))
                    .color(l.text3),
            );
        }
    });
}

/// Buttons bound to commands are named after them: «ФормаЗаписать» is the button «Записать».
fn button_caption(e: &Element) -> String {
    if !e.title.is_empty() {
        return e.title.clone();
    }
    let n = e
        .name
        .strip_prefix("Форма")
        .filter(|r| r.starts_with(char::is_uppercase))
        .unwrap_or(&e.name);
    words(n)
}

/// The buttons and submenus of a command bar in one row.
fn command_bar(ui: &mut egui::Ui, e: &Element, l: &Look, pages: &mut Pages) {
    fn items<'a>(e: &'a Element, out: &mut Vec<&'a Element>) {
        for c in &e.children {
            match c.kind {
                Kind::ButtonGroup | Kind::CommandBar => items(c, out),
                Kind::Button | Kind::Submenu | Kind::Hyperlink => out.push(c),
                _ => {}
            }
        }
    }
    let mut v = Vec::new();
    items(e, &mut v);
    if v.is_empty() {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        for b in v {
            match b.kind {
                Kind::Submenu => submenu(ui, b, l, pages),
                _ => {
                    if button(ui, &button_caption(b), l).clicked() {
                        pages.pressed = Some(button_caption(b));
                    }
                }
            }
        }
    });
}

/// A table: its command bar, a header with the columns and a few empty rows.
fn table(ui: &mut egui::Ui, e: &Element, l: &Look, pages: &mut Pages) {
    ui.add_space(2.0);
    ui.label(
        RichText::new(e.caption())
            .font(kit::medium(theme::T_SMALL))
            .color(l.text),
    );
    for c in e.children.iter().filter(|c| c.kind == Kind::CommandBar) {
        command_bar(ui, c, l, pages);
    }
    let mut cols: Vec<String> = Vec::new();
    fn columns(e: &Element, out: &mut Vec<String>) {
        for c in &e.children {
            match c.kind {
                Kind::CommandBar | Kind::Button | Kind::Submenu | Kind::ButtonGroup => {}
                Kind::Group { .. } | Kind::Unknown => columns(c, out),
                _ => out.push(c.caption()),
            }
        }
    }
    columns(e, &mut cols);
    // columns are named after their table: «ТоварыНоменклатура» is the column «Номенклатура»
    let own = words(&e.name);
    for c in cols.iter_mut() {
        if let Some(rest) = c
            .strip_prefix(&own)
            .map(str::trim)
            .filter(|r| !r.is_empty())
        {
            let mut ch = rest.chars();
            *c = ch
                .next()
                .map(|f| f.to_uppercase().chain(ch).collect())
                .unwrap_or_default();
        }
    }
    if cols.is_empty() {
        cols.push(String::new());
    }
    let col_w = 130.0;
    let w = col_w * cols.len() as f32;
    let rows = 4;
    let (rect, r) = ui.allocate_exact_size(vec2(w, 26.0 + rows as f32 * 22.0), Sense::click());
    // a click on a row chooses it
    if let Some(pos) = r.interact_pointer_pos().filter(|_| r.clicked()) {
        let k = ((pos.y - rect.top() - 26.0) / 22.0).floor();
        if k >= 0.0 {
            pages.row.insert(e.name.clone(), k as usize);
        }
    }
    let p = ui.painter();
    if let Some(&k) = pages.row.get(&e.name) {
        let y = rect.top() + 26.0 + k as f32 * 22.0;
        p.rect_filled(
            Rect::from_min_size(pos2(rect.left() + 1.0, y), vec2(w - 2.0, 22.0)),
            2.0,
            alpha(l.accent, 0.22),
        );
    }
    p.rect_stroke(
        rect,
        4.0,
        Stroke::new(1.0, alpha(l.text, 0.18)),
        StrokeKind::Inside,
    );
    let head = Rect::from_min_size(rect.min, vec2(w, 26.0));
    p.rect_filled(head, 4.0, alpha(l.text, 0.07));
    for (k, c) in cols.iter().enumerate() {
        let x = rect.left() + k as f32 * col_w;
        if k > 0 {
            p.vline(x, rect.y_range(), Stroke::new(1.0, alpha(l.text, 0.1)));
        }
        kit::line(
            p,
            x + 8.0,
            head.center().y,
            c,
            kit::medium(theme::T_META),
            l.text2,
            col_w - 14.0,
        );
    }
    for r in 1..rows {
        let y = head.bottom() + r as f32 * 22.0;
        p.hline(rect.x_range(), y, Stroke::new(1.0, alpha(l.text, 0.06)));
    }
}
