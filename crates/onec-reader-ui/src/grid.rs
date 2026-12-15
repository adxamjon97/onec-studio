//! Records of a table, the card of one record that slides in from the right, and the structure of a table.
use crate::i18n::{tr, trf};
use crate::fx::Fx;
use crate::theme::{self, Look, ENTER, S2, S3, S4};
use crate::{icons, kit, RecordField, View};
use eframe::egui::{self, pos2, vec2, Id, Rect, RichText, Sense};
use egui_extras::{Column, TableBuilder};
use onec_1cd::refs::{self, RefIndex};
use onec_1cd::{Db, Table, Value};
use std::collections::HashMap;

const ROW_H: f32 = 30.0;

/// The full text of every field of a record (what the cells show is cut to fit).
fn full_row(db: &Db, t: &Table, slot: u64) -> Option<Vec<String>> {
    let mut buf = Vec::new();
    t.read_slot(db, slot, &mut buf).ok()?;
    Some(t.decode(&buf).iter().map(|x| t.full_text(db, x)).collect())
}

/// The records as a table; returns the record clicked.
pub fn records(
    ui: &mut egui::Ui,
    db: &Db,
    v: &mut View,
    titles: &[String],
    refs_ix: Option<&RefIndex>,
    l: &Look,
) -> Option<u64> {
    if let Some(e) = &v.live_error {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            kit::icon(
                ui.painter(),
                dot.center(),
                icons::TRIANGLE_ALERT,
                28.0,
                l.bad,
            );
            ui.label(
                RichText::new(tr("Записи не прочитались"))
                    .font(kit::sans(theme::T_BODY))
                    .color(l.text),
            );
            ui.add(
                egui::Label::new(
                    RichText::new(e)
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.text2),
                )
                .wrap(),
            );
        });
        return None;
    }
    let Some(rows) = v.rows().cloned() else {
        // the list of records is still being read: a few quiet placeholder lines
        let t = ui.input(|i| i.time) as f32;
        let w = ui.available_width();
        for i in 0..8 {
            let (rect, _) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
            let k = 0.5 + 0.5 * (t * 2.0 - i as f32 * 0.35).sin();
            let bar = Rect::from_min_size(
                rect.left_center() + vec2(8.0, -5.0),
                vec2(w * (0.35 + 0.1 * ((i * 7) % 5) as f32), 10.0),
            );
            ui.painter()
                .rect_filled(bar, 5.0, theme::alpha(l.text, 0.04 + 0.04 * k));
        }
        // the shimmer runs only while the window is in front; the job itself repaints a few times a second
        if ui.input(|i| i.viewport().focused.unwrap_or(true)) {
            ui.ctx().request_repaint_after_secs(1.0 / 30.0);
        }
        return None;
    };
    if rows.is_empty() {
        ui.add_space(40.0);
        ui.vertical_centered(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
            kit::icon(ui.painter(), dot.center(), icons::SEARCH, 28.0, l.text3);
            let text = if v.found.is_some() {
                tr("Ничего не нашлось")
            } else {
                tr("В таблице нет записей")
            };
            ui.label(
                RichText::new(text)
                    .font(kit::sans(theme::T_BODY))
                    .color(l.text2),
            );
        });
        return None;
    }
    if v.cache.len() > 20_000 {
        v.cache.clear();
    }
    let table = v.table.clone();
    let ncols = table.desc.fields.len();
    let mut clicked = None;
    let selected = v.selected;
    let cache = &mut v.cache;
    // tables that references in the visible cells point to, opened once per frame
    let mut opened: HashMap<usize, Table> = HashMap::new();
    let scroll_to = v
        .scroll_to
        .take()
        .and_then(|s| rows.iter().position(|&r| r == s));
    egui::ScrollArea::horizontal()
        .id_salt(("h", v.index))
        .auto_shrink(false)
        .show(ui, |ui| {
            let mut tb = TableBuilder::new(ui);
            if let Some(i) = scroll_to {
                tb = tb.scroll_to_row(i, Some(egui::Align::Center));
            }
            tb.id_salt(("t", v.index))
                .striped(false)
                .resizable(true)
                .sense(Sense::click())
                .min_scrolled_height(0.0)
                .column(Column::initial(64.0).at_least(40.0).clip(true))
                .columns(Column::initial(160.0).at_least(40.0).clip(true), ncols)
                .header(ROW_H + 2.0, |mut h| {
                    h.col(|ui| {
                        ui.label(
                            RichText::new("№")
                                .font(kit::medium(theme::T_META))
                                .color(l.text3),
                        );
                    });
                    for (f, t) in table.desc.fields.iter().zip(titles) {
                        h.col(|ui| {
                            let r = ui.add(
                                egui::Label::new(
                                    RichText::new(t)
                                        .font(kit::medium(theme::T_META))
                                        .color(l.text2),
                                )
                                .truncate(),
                            );
                            let hint = format!(
                                "{}\n{} {}{}{}",
                                f.name,
                                f.ftype.title(),
                                f.length,
                                if f.precision > 0 {
                                    format!(".{}", f.precision)
                                } else {
                                    String::new()
                                },
                                if f.nullable {
                                    tr(", может быть NULL")
                                } else {
                                    ""
                                }
                            );
                            kit::tip(r, &hint);
                        });
                    }
                })
                .body(|body| {
                    body.rows(ROW_H, rows.len(), |mut row| {
                        let slot = rows[row.index()];
                        row.set_selected(selected == Some(slot));
                        let cells = cache.entry(slot).or_insert_with(|| {
                            let mut buf = Vec::new();
                            match table.read_slot(db, slot, &mut buf) {
                                Ok(()) => table
                                    .desc
                                    .fields
                                    .iter()
                                    .zip(table.decode(&buf))
                                    .map(|(f, x)| {
                                        ref_cell(db, f, &buf, refs_ix, &mut opened)
                                            .unwrap_or_else(|| table.cell_text(db, &x, 120))
                                    })
                                    .collect(),
                                Err(e) => vec![trf("ошибка: {}", &[&format!("{:#}", e)])],
                            }
                        });
                        // Labels here are not selectable: a click on the text must select the row.
                        row.col(|ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(slot.to_string())
                                        .font(kit::mono(11.5))
                                        .color(l.text3),
                                )
                                .selectable(false),
                            );
                        });
                        for c in 0..ncols {
                            let text = cells.get(c).map(String::as_str).unwrap_or("");
                            let (_, r) = row.col(|ui| {
                                ui.add(
                                    egui::Label::new(
                                        // one width for every character: values of a column line up
                                        RichText::new(text).font(kit::mono(12.0)).color(l.text),
                                    )
                                    .selectable(false)
                                    .truncate(),
                                );
                            });
                            // copied values are whole, not cut to the width of the cell
                            r.context_menu(|ui| {
                                if ui.button(tr("Копировать значение")).clicked() {
                                    let full =
                                        full_row(db, &table, slot).and_then(|v| v.get(c).cloned());
                                    ui.ctx().copy_text(full.unwrap_or_else(|| text.to_string()));
                                    ui.close();
                                }
                                if ui.button(tr("Копировать строку")).clicked() {
                                    let full =
                                        full_row(db, &table, slot).unwrap_or_else(|| cells.clone());
                                    ui.ctx().copy_text(full.join("\t"));
                                    ui.close();
                                }
                            });
                        }
                        if row.response().clicked() {
                            clicked = Some(slot);
                        }
                    });
                });
        });
    clicked
}

/// A reference in a cell: the record it points to for people, or «—» for the empty reference.
fn ref_cell(
    db: &Db,
    f: &onec_1cd::FieldDesc,
    rec: &[u8],
    ix: Option<&RefIndex>,
    opened: &mut HashMap<usize, Table>,
) -> Option<String> {
    if !refs::is_ref_field(f) || refs::is_own_id(f) {
        return None;
    }
    let Some(id) = refs::ref_value(f, rec) else {
        return matches!(Value::decode(f, rec), Value::Bin(_)).then(|| "—".to_string());
    };
    let (ti, slot) = ix?.find(&id)?;
    let t = opened.entry(ti).or_insert_with(|| Table::open(db, ti));
    Some(refs::presentation(db, t, slot))
}

/// Reads the record for the card once; the card is painted from this every frame.
fn read_record(db: &Db, t: &Table, slot: u64, rx: &Refs) -> Result<Vec<RecordField>, String> {
    let mut buf = Vec::new();
    t.read_slot(db, slot, &mut buf)
        .map_err(|e| format!("{e:#}"))?;
    Ok(t.desc
        .fields
        .iter()
        .zip(t.decode(&buf))
        .map(|(f, x)| match x {
            Value::Blob {
                idx,
                len,
                text: false,
            } if len > 0 => RecordField {
                text: String::new(),
                blob: Some((idx, len as u64)),
                mono: false,
                link: None,
                own: false,
            },
            _ => {
                let mut text = t.full_text(db, &x);
                if let Value::Bin(b) = &x {
                    if let Some(u) = onec_1cd::value::ref_uuid(b) {
                        text = trf("{}\nУИД {}", &[&text, &u]);
                    }
                }
                let own = refs::is_own_id(f) && refs::is_ref_field(f);
                if refs::is_ref_field(f) && matches!(&x, Value::Bin(b) if b.iter().all(|&c| c == 0))
                {
                    return RecordField {
                        text: tr("пустая ссылка").into(),
                        blob: None,
                        mono: false,
                        link: None,
                        own,
                    };
                }
                // a reference to another record: where it points, and that record for people
                let link = (!own && refs::is_ref_field(f))
                    .then(|| refs::ref_value(f, &buf))
                    .flatten()
                    .and_then(|id| rx.index?.find(&id))
                    .map(|(ti, s)| {
                        (
                            ti,
                            s,
                            (rx.name_of)(ti),
                            refs::presentation(db, &Table::open(db, ti), s),
                        )
                    })
                    .map(|(ti, s, name, shown)| (ti, s, format!("{name}: {shown}")));
                RecordField {
                    text,
                    blob: None,
                    mono: matches!(x, Value::Bin(_)),
                    link,
                    own,
                }
            }
        })
        .collect())
}

/// What the card needs to follow references: the index of references (once read) and the title of a table.
pub struct Refs<'a> {
    pub index: Option<&'a RefIndex>,
    pub name_of: &'a dyn Fn(usize) -> String,
}

/// What the user asked for in the card.
#[derive(Default)]
pub struct DrawerOut {
    /// Saving binary data failed: the error text.
    pub error: Option<String>,
    /// Show this record of this table.
    pub jump: Option<(usize, u64)>,
    /// Look where the record is used.
    pub find_usage: bool,
}

/// The card of the chosen record, sliding in over the records (from `top` down).
#[allow(clippy::too_many_arguments)]
pub fn drawer(
    ctx: &egui::Context,
    fx: &Fx,
    panel: Rect,
    top: f32,
    db: &Db,
    v: &mut View,
    titles: &[String],
    rx: &Refs,
    l: &Look,
) -> DrawerOut {
    let mut out = DrawerOut::default();
    let id = Id::NULL.with("record-drawer");
    if let Some(s) = v.selected {
        if v.record.as_ref().is_none_or(|(slot, _)| *slot != s) {
            v.record = Some((s, read_record(db, &v.table, s, rx)));
        }
    }
    let a = theme::tween_bool(
        ctx,
        id.with("open"),
        v.selected.is_some(),
        if v.selected.is_some() {
            ENTER
        } else {
            theme::MENU
        },
    );
    if a <= 0.001 {
        v.record = None;
        return out;
    }
    // the last record shown stays while the card slides away
    let Some((slot, fields)) = v.record.as_ref() else {
        return out;
    };
    let slot = *slot;
    let w = 440.0f32.min(panel.width() * 0.62);
    let top = top.max(panel.top() + 8.0);
    let rect = Rect::from_min_size(
        pos2(panel.right() - w - 8.0 + (1.0 - a) * (w + 24.0), top),
        vec2(w, (panel.bottom() - 8.0 - top).max(80.0)),
    );
    let t = &v.table;
    let has_id = t
        .desc
        .fields
        .iter()
        .any(|f| refs::is_own_id(f) && refs::is_ref_field(f));
    let searching = v
        .used_job
        .as_ref()
        .filter(|(s, _)| *s == slot)
        .map(|(_, j)| j.progress.clone());
    let used = v.used.as_ref().filter(|u| u.slot == slot);
    let mut close = false;
    egui::Area::new(id)
        .order(egui::Order::Middle)
        .fixed_pos(rect.min)
        .constrain(false)
        .show(ctx, |ui| {
            ui.set_clip_rect(panel);
            kit::float_surface(ui.painter(), fx, rect, l.r_card(), 1.0);
            // the card takes its whole place: the mouse over it does not reach the records under it
            ui.allocate_rect(rect, Sense::click());
            let mut ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(rect.shrink(S4))
                    .layout(egui::Layout::top_down(egui::Align::Min)),
            );
            ui.set_clip_rect(rect.intersect(panel));
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(trf("Запись {}", &[&kit::num(slot)]))
                        .font(kit::medium(theme::T_TITLE))
                        .color(l.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::icon_btn(icons::X, tr("Закрыть (Esc)")).show(ui).clicked() {
                        close = true;
                    }
                    if let Ok(fields) = fields {
                        if kit::icon_btn(icons::COPY, tr("Копировать запись"))
                            .show(ui)
                            .clicked()
                        {
                            let text: Vec<String> = titles
                                .iter()
                                .zip(fields)
                                .map(|(n, f)| format!("{n}\t{}", f.text))
                                .collect();
                            ui.ctx().copy_text(text.join("\n"));
                        }
                    }
                    if has_id
                        && kit::icon_btn(
                            icons::LINK,
                            tr("Где используется: записи всей базы, которые ссылаются на эту"),
                        )
                        .enabled(searching.is_none())
                        .show(ui)
                        .clicked()
                    {
                        out.find_usage = true;
                    }
                });
            });
            ui.add_space(S2);
            let fields = match fields {
                Ok(f) => f,
                Err(e) => {
                    ui.label(
                        RichText::new(trf("Запись не читается: {}", &[&e]))
                            .font(kit::sans(theme::T_SMALL))
                            .color(l.bad),
                    );
                    return;
                }
            };
            egui::ScrollArea::vertical()
                .id_salt(("record", v.index, slot))
                .auto_shrink(false)
                .show(&mut ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 4.0;
                    // room for the scroll bar on the right
                    ui.set_max_width(ui.available_width() - 12.0);
                    if let Some(p) = &searching {
                        ui.label(
                            RichText::new(tr("Ищу, где используется…"))
                                .font(kit::sans(theme::T_SMALL))
                                .color(l.text2),
                        );
                        let (r, _) =
                            ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
                        kit::progress(ui, Id::NULL.with(("used-progress", slot)), r, p.fraction());
                        ui.add_space(S3);
                    }
                    if let Some(u) = used {
                        usage_list(ui, u, l, &mut out);
                        ui.add_space(S3);
                    }
                    for ((f, title), x) in t.desc.fields.iter().zip(titles).zip(fields) {
                        let top = ui.cursor().top();
                        kit::hairline(ui.painter(), ui.max_rect().x_range(), top, l);
                        ui.add_space(S2);
                        ui.horizontal(|ui| {
                            let r = ui.add(
                                egui::Label::new(
                                    RichText::new(title)
                                        .font(kit::sans(theme::T_META))
                                        .color(l.text2),
                                )
                                .truncate(),
                            );
                            kit::tip(r, &format!("{title}\n{}", f.name));
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    kit::chip(ui, f.ftype.code(), l.text3);
                                },
                            );
                        });
                        if let Some((ti, s, shown)) = &x.link {
                            if link_line(ui, shown, l).clicked() {
                                out.jump = Some((*ti, *s));
                            }
                        }
                        match x.blob {
                            Some((idx, len)) => {
                                ui.horizontal(|ui| {
                                    let text = trf("двоичные данные, {}", &[&kit::bytes(len)]);
                                    ui.label(
                                        RichText::new(text)
                                            .font(kit::sans(theme::T_SMALL))
                                            .color(l.text),
                                    );
                                    if kit::btn(tr("Сохранить…"))
                                        .icon(icons::DOWNLOAD)
                                        .small()
                                        .show(ui)
                                        .clicked()
                                    {
                                        if let Some(p) = rfd::FileDialog::new()
                                            .set_file_name("data.bin")
                                            .save_file()
                                        {
                                            let r = t
                                                .read_blob(db, idx)
                                                .and_then(|b| Ok(std::fs::write(&p, b)?));
                                            if let Err(e) = r {
                                                out.error = Some(format!("{}: {e:#}", p.display()));
                                            }
                                        }
                                    }
                                });
                            }
                            None => {
                                let font = if x.mono {
                                    kit::mono(if x.link.is_some() { 11.0 } else { 12.0 })
                                } else {
                                    kit::sans(theme::T_SMALL)
                                };
                                let (shown, color) = if x.text.is_empty() {
                                    (tr("пусто"), l.text3)
                                } else {
                                    (
                                        x.text.as_str(),
                                        if x.link.is_some() { l.text3 } else { l.text },
                                    )
                                };
                                ui.add(
                                    egui::Label::new(RichText::new(shown).font(font).color(color))
                                        .wrap()
                                        .selectable(true),
                                );
                            }
                        }
                        ui.add_space(S2);
                    }
                });
        });
    if close {
        v.selected = None;
    }
    out
}

/// A reference that can be followed: the record it points to, in the accent colour, with an arrow.
fn link_line(ui: &mut egui::Ui, text: &str, l: &Look) -> egui::Response {
    let w = ui.available_width();
    let galley = ui.painter().layout(
        text.to_string(),
        kit::sans(theme::T_SMALL),
        l.accent,
        w - 24.0,
    );
    let (rect, r) = ui.allocate_exact_size(vec2(w, galley.size().y + 6.0), Sense::click());
    let m = kit::motion(ui, &r);
    let p = ui.painter();
    p.rect_filled(
        rect.expand2(vec2(4.0, 0.0)),
        6.0,
        theme::alpha(l.accent, 0.10 * m.hover),
    );
    kit::focus_ring(p, rect.expand2(vec2(4.0, 0.0)), 6.0, l, m.focus);
    kit::icon(
        p,
        pos2(
            rect.left() + 8.0,
            rect.top() + 3.0 + galley.rows.first().map_or(8.0, |r| r.height() / 2.0),
        ),
        icons::ARROW_UP_RIGHT,
        13.0,
        l.accent,
    );
    p.galley(pos2(rect.left() + 20.0, rect.top() + 3.0), galley, l.accent);
    kit::tip(
        r.on_hover_cursor(egui::CursorIcon::PointingHand),
        tr("Открыть эту запись"),
    )
}

/// The places where the record is used, grouped by table; a click opens the place.
fn usage_list(ui: &mut egui::Ui, u: &crate::Used, l: &Look, out: &mut DrawerOut) {
    let head = if u.rows.is_empty() {
        tr("Нигде не используется").to_string()
    } else {
        trf("Используется: {}{}", &[&kit::num(u.rows.len() as u64), &if u.more { tr(" и больше") } else { "" }])
    };
    ui.label(
        RichText::new(head)
            .font(kit::medium(theme::T_SMALL))
            .color(l.text),
    );
    let mut last = None;
    for row in &u.rows {
        if last != Some(row.table) {
            last = Some(row.table);
            ui.add_space(4.0);
            ui.label(
                RichText::new(&row.table_title)
                    .font(kit::sans(theme::T_META))
                    .color(l.text2),
            );
        }
        let text = trf("запись {} · {}", &[&kit::num(row.slot), &row.field_title]);
        if link_line(ui, &text, l).clicked() {
            out.jump = Some((row.table, row.slot));
        }
    }
}

/// Fields, indexes and the description of a table.
pub fn structure(ui: &mut egui::Ui, t: &Table, titles: &[String], l: &Look) {
    egui::ScrollArea::both()
        .id_salt(("structure", t.name()))
        .auto_shrink(false)
        .show(ui, |ui| {
            let obj = |n: u32| {
                if n == 0 {
                    tr("нет").to_string()
                } else {
                    n.to_string()
                }
            };
            let f = &t.desc.files;
            let meta = trf("Запись {} байт · мест под записи: {} · объекты: данные {}, тексты {}, индексы {}", &[&t.desc.record_len, &kit::num(t.record_slots()), &obj(f[0]), &obj(f[1]), &obj(f[2])]);
            ui.label(
                RichText::new(meta)
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text2),
            );
            ui.add_space(S3);
            let head = |ui: &mut egui::Ui, s: &str| {
                ui.label(
                    RichText::new(s)
                        .font(kit::medium(theme::T_META))
                        .color(l.text3),
                );
            };
            egui::Grid::new("fields")
                .num_columns(6)
                .spacing(vec2(S4 + 4.0, 8.0))
                .show(ui, |ui| {
                    for h in [tr("Поле"), tr("Имя 1С"), tr("Тип"), tr("Длина"), tr("Точность"), "NULL"]
                    {
                        head(ui, h);
                    }
                    ui.end_row();
                    for (f, title) in t.desc.fields.iter().zip(titles) {
                        ui.label(RichText::new(&f.name).font(kit::mono(12.0)).color(l.text));
                        let shown = if title != &f.name { title.as_str() } else { "" };
                        ui.label(
                            RichText::new(shown)
                                .font(kit::sans(theme::T_SMALL))
                                .color(l.text),
                        );
                        ui.horizontal(|ui| {
                            kit::chip(ui, f.ftype.code(), l.accent);
                            ui.label(
                                RichText::new(f.ftype.title())
                                    .font(kit::sans(theme::T_SMALL))
                                    .color(l.text2),
                            );
                        });
                        ui.label(
                            RichText::new(f.length.to_string())
                                .font(kit::mono(12.0))
                                .color(l.text2),
                        );
                        ui.label(
                            RichText::new(f.precision.to_string())
                                .font(kit::mono(12.0))
                                .color(l.text2),
                        );
                        ui.label(
                            RichText::new(if f.nullable { tr("да") } else { "" })
                                .font(kit::sans(theme::T_SMALL))
                                .color(l.text2),
                        );
                        ui.end_row();
                    }
                });
            ui.add_space(S4);
            kit::section(ui, tr("ИНДЕКСЫ"));
            if t.desc.indexes.is_empty() {
                ui.label(
                    RichText::new(tr("нет"))
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.text3),
                );
            }
            for ix in &t.desc.indexes {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(&ix.name).font(kit::mono(12.0)).color(l.text));
                    if ix.unique {
                        kit::chip(ui, tr("уникальный"), l.ok);
                    }
                    ui.label(
                        RichText::new(ix.fields.join(", "))
                            .font(kit::sans(theme::T_SMALL))
                            .color(l.text2),
                    );
                });
            }
            ui.add_space(S4);
            egui::CollapsingHeader::new(
                RichText::new(tr("Описание в файле"))
                    .font(kit::medium(theme::T_SMALL))
                    .color(l.text2),
            )
            .id_salt("desc")
            .show(ui, |ui| {
                ui.add(
                    egui::Label::new(
                        RichText::new(&t.desc.text)
                            .font(kit::mono(12.0))
                            .color(l.text2),
                    )
                    .wrap()
                    .selectable(true),
                );
            });
        });
}
