//! The list of tables on the left: search, filters, the overview of the file and one row per table.
use crate::i18n::{tr, trf};
use crate::theme::{self, alpha, mix, Look, ROW};
use crate::{icons, kit, App};
use eframe::egui::{self, pos2, vec2, Id, Rect, Sense, UiBuilder};
use std::sync::Arc;

/// One row of the table list.
pub struct SideItem {
    pub index: usize,
    pub name: String,
    /// The 1C name, or empty.
    pub title: String,
    /// Records: places for records from the size of the table, then live records once the table was opened.
    pub count: Option<u64>,
}

/// What the table list depends on: filter, "hide empty", 1C names on, names read, counting finished.
#[derive(Clone, PartialEq)]
pub struct SideKey(String, bool, bool, bool, bool);

impl App {
    /// The rows of the table list; built again only when what they depend on changed.
    fn side_items(&mut self) -> Arc<Vec<SideItem>> {
        let Some(db) = self.db.clone() else {
            return Arc::default();
        };
        let counting = self.counts_job.is_some();
        let key = SideKey(
            self.filter.to_lowercase(),
            self.settings.hide_empty,
            self.settings.names,
            self.names.is_some(),
            counting,
        );
        if let Some((k, items)) = &self.side_list {
            if *k == key && !counting {
                return items.clone();
            }
        }
        let named = self.settings.names && self.names.is_some();
        if self.table_titles.as_ref().is_none_or(|(n, _)| *n != named) {
            let titles = db
                .tables
                .iter()
                .map(|t| self.table_title(&t.name).unwrap_or_default())
                .collect();
            self.table_titles = Some((named, Arc::new(titles)));
        }
        let titles = self
            .table_titles
            .as_ref()
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        let counts = self.counts.lock().unwrap();
        let f = &key.0;
        let items: Vec<SideItem> = db
            .tables
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let title = titles.get(i).cloned().unwrap_or_default();
                let count = counts.get(i).copied().flatten();
                if key.1 && count == Some(0) {
                    return None;
                }
                if !f.is_empty()
                    && !t.name.to_lowercase().contains(f.as_str())
                    && !title.to_lowercase().contains(f.as_str())
                {
                    return None;
                }
                Some(SideItem {
                    index: i,
                    name: t.name.clone(),
                    title,
                    count,
                })
            })
            .collect();
        drop(counts);
        let items = Arc::new(items);
        self.side_list = Some((key, items.clone()));
        items
    }
}

/// How the options of the list are shown: 'a' pills under the search, 'b' a menu behind a button,
/// 'c' a segmented switch and a names button. `READER_FILTER` picks one for screenshots.
fn filter_style() -> char {
    std::env::var("READER_FILTER")
        .ok()
        .and_then(|s| s.chars().next())
        .filter(|c| "abc".contains(*c))
        .unwrap_or('a')
}

/// Focus id of the search field of the list.
pub fn search_id() -> Id {
    Id::NULL.with("side-search")
}

impl App {
    pub fn sidebar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let Some(db) = self.db.clone() else { return };
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        kit::panel(ui.painter(), &self.fx, rect);
        let inner = rect.shrink(10.0);
        let mut ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        ui.set_clip_rect(rect.shrink(1.0));
        ui.spacing_mut().item_spacing = vec2(6.0, 6.0);

        // search and what the list shows
        let style = filter_style();
        let busy = self.names_job.is_some();
        let mut filter_btn = Rect::NOTHING;
        let mut search_rect = Rect::NOTHING;
        ui.horizontal(|ui| {
            let w = if style == 'b' {
                ui.available_width() - theme::CTRL - 6.0
            } else if style == 'c' {
                ui.available_width() - theme::CTRL - 6.0
            } else {
                ui.available_width()
            };
            search_rect = kit::search(ui, search_id(), &mut self.filter, tr("Найти таблицу"), w)
                .response
                .rect;
            if style == 'b' {
                let r = kit::icon_btn(icons::LIST_FILTER, tr("Что показывать"))
                    .on(self.filter_open || !self.settings.names || self.settings.hide_empty)
                    .show(ui);
                if r.clicked() {
                    self.filter_open = !self.filter_open;
                }
                filter_btn = r.rect;
            } else if style == 'c' {
                let r = kit::icon_btn(
                    icons::TAG,
                    tr("Имена 1С: Справочник.Номенклатура вместо _Reference212"),
                )
                .on(self.settings.names)
                .show(ui);
                if r.clicked() {
                    self.settings.names = !self.settings.names;
                }
                filter_btn = r.rect;
            }
        });
        match style {
            'a' => {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.0;
                    let r = kit::pill_toggle(ui, icons::TAG, tr("Имена 1С"), &mut self.settings.names);
                    kit::tip(r.clone(), tr("Справочник.Номенклатура вместо _Reference212"));
                    filter_btn = r.rect;
                    let mut only = self.settings.hide_empty;
                    let r = kit::pill_toggle(ui, icons::DATABASE, tr("С записями"), &mut only);
                    kit::tip(r, tr("Скрыть таблицы без записей"));
                    self.settings.hide_empty = only;
                });
            }
            'c' => {
                let mut v = self.settings.hide_empty;
                if kit::segmented(
                    &mut ui,
                    Id::NULL.with("side-which"),
                    &mut v,
                    &[(false, tr("Все таблицы")), (true, tr("С записями"))],
                ) {
                    self.settings.hide_empty = v;
                }
            }
            _ => {}
        }
        if busy && filter_btn != Rect::NOTHING {
            // a small pulsing dot while the names are read
            let c = filter_btn.right_top() + vec2(-5.0, 5.0);
            let t = ctx.input(|i| i.time) as f32;
            ui.painter()
                .circle_filled(c, 3.0 + (t * 4.0).sin().abs(), l.accent);
            ctx.request_repaint_after_secs(1.0 / 20.0);
        }

        // the list
        let radius = l.r_ctrl(ROW).min(10.0);
        let items = self.side_items();
        let total = db.tables.len();
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(8.0);
            kit::section(ui, tr("ТАБЛИЦЫ"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_space(8.0);
                let text = if items.len() == total {
                    kit::num(items.len() as u64)
                } else {
                    trf("{} из {}", &[&kit::num(items.len() as u64), &kit::num(total as u64)])
                };
                ui.label(
                    egui::RichText::new(text)
                        .font(kit::mono(11.5))
                        .color(l.text3),
                );
            });
        });
        let cur = self.view.as_ref().map(|v| v.index);
        let cur_pos = cur.and_then(|c| items.iter().position(|x| x.index == c));
        let mut clicked = None;
        let row_h = ROW;
        ui.spacing_mut().item_spacing.y = 0.0;
        if items.is_empty() {
            ui.add_space(24.0);
            ui.vertical_centered(|ui| {
                let text = egui::RichText::new(tr("Ничего не нашлось"))
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text3);
                ui.label(text);
            });
        } else {
            // studio: rows are TREE_H high with no gap: show_rows counts the gap of the Ui too, so
            // with a gap it drew fewer rows than fit and the bottom of the list stayed empty
            ui.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("tables")
                .auto_shrink(false)
                .show_rows(&mut ui, row_h, items.len(), |ui, range| {
                    let w = ui.available_width();
                    let origin = ui.cursor().top() - range.start as f32 * row_h;
                    let p = ui.painter().clone();
                    // the marker of the chosen table slides from row to row
                    if let Some(pos) = cur_pos {
                        let y = theme::tween(
                            &ctx,
                            Id::NULL.with("side-pill"),
                            pos as f32 * row_h,
                            theme::MENU,
                        );
                        let pill = Rect::from_min_size(
                            pos2(ui.cursor().left(), origin + y),
                            vec2(w, row_h),
                        );
                        if pill.intersects(ui.clip_rect()) {
                            p.rect_filled(pill.shrink2(vec2(0.0, 1.0)), radius, l.selected());
                            let bar = Rect::from_min_size(
                                pill.left_center() - vec2(0.0, 7.0),
                                vec2(3.0, 14.0),
                            );
                            p.rect_filled(bar, 1.5, l.accent);
                        }
                    }
                    for it in &items[range] {
                        let (rect, r) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
                        let m = kit::motion(ui, &r);
                        let sel = cur == Some(it.index);
                        if !sel {
                            p.rect_filled(
                                rect.shrink2(vec2(0.0, 1.0)),
                                radius,
                                alpha(l.text, 0.05 * m.hover),
                            );
                        }
                        kit::focus_ring(&p, rect.shrink2(vec2(0.0, 1.0)), radius, &l, m.focus);
                        let text = if it.title.is_empty() {
                            it.name.as_str()
                        } else {
                            it.title.as_str()
                        };
                        let color = if sel {
                            l.text
                        } else if it.count == Some(0) {
                            l.text3
                        } else {
                            mix(l.text2, l.text, 0.55 + 0.45 * m.hover)
                        };
                        let count = it.count.map_or("…".to_string(), kit::num);
                        let cw = kit::line_right(
                            &p,
                            rect.right() - 16.0,
                            rect.center().y,
                            &count,
                            kit::mono(11.5),
                            l.text3,
                        );
                        let font = kit::sans(theme::T_SMALL);
                        kit::line(
                            &p,
                            rect.left() + 12.0,
                            rect.center().y,
                            text,
                            font,
                            color,
                            rect.width() - cw - 30.0,
                        );
                        let tip = if it.title.is_empty() {
                            trf("{}\nзаписей: {}", &[&it.name, &count])
                        } else {
                            trf("{}\n{}\nзаписей: {}", &[&it.title, &it.name, &count])
                        };
                        let r = kit::tip(r.on_hover_cursor(egui::CursorIcon::PointingHand), &tip);
                        if r.clicked() {
                            clicked = Some(it.index);
                        }
                    }
                });
        }
        if let Some(i) = clicked {
            self.goto = None;
            self.select_table(&ctx, i);
        }

        // what the list shows
        let mut open = self.filter_open;
        let (names, hide) = (&mut self.settings.names, &mut self.settings.hide_empty);
        let names_state = match (&self.names_job, &self.names_error) {
            (Some(j), _) => Some(trf("читаю имена… {}%", &[&format!("{:.0}", j.progress.fraction() * 100.0)])),
            (None, Some(e)) => Some(trf("имён нет: {}", &[&e])),
            _ => None,
        };
        kit::popover(
            &ctx,
            &self.fx,
            Id::NULL.with("filter-pop"),
            &mut open,
            Rect::from_min_max(pos2(inner.left(), filter_btn.top()), filter_btn.max),
            false,
            filter_btn.right() - inner.left(),
            |ui| {
                let l = kit::look(ui.ctx());
                let hint = |ui: &mut egui::Ui, s: &str| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(s)
                                .font(kit::sans(theme::T_META))
                                .color(l.text3),
                        )
                        .wrap(),
                    );
                };
                ui.add_space(2.0);
                ui.label(
                    egui::RichText::new(tr("ПОКАЗЫВАТЬ"))
                        .font(kit::medium(theme::T_META))
                        .color(l.text3),
                );
                ui.add_space(4.0);
                kit::toggle_row(ui, tr("Имена 1С"), None, names);
                hint(ui, tr("Справочник.Номенклатура вместо _Reference212"));
                if let Some(s) = &names_state {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(s)
                                .font(kit::sans(theme::T_META))
                                .color(l.text3),
                        )
                        .truncate(),
                    );
                }
                ui.add_space(6.0);
                kit::toggle_row(ui, tr("Скрыть пустые"), None, hide);
                hint(ui, tr("Таблицы без записей не показывать"));
                ui.add_space(4.0);
                false
            },
        );
        self.filter_open = open;
    }
}

/// The gap between the list and the page: dragging it changes the width of the list.
pub fn splitter(ui: &mut egui::Ui, width: &mut f32, side: Rect, max: f32, l: &Look) {
    let zone = Rect::from_min_max(
        pos2(side.right() + 1.0, side.top() + 20.0),
        pos2(side.right() + theme::GAP - 1.0, side.bottom() - 20.0),
    );
    let r = ui.interact(zone, Id::NULL.with("splitter"), Sense::drag());
    let k = theme::tween_bool(
        ui.ctx(),
        Id::NULL.with("splitter-hover"),
        r.hovered() || r.dragged(),
        theme::FAST,
    );
    if k > 0.0 {
        let x = zone.center().x;
        ui.painter().vline(
            x,
            zone.shrink2(vec2(0.0, 40.0)).y_range(),
            egui::Stroke::new(2.0, alpha(l.accent, 0.6 * k)),
        );
    }
    if r.hovered() || r.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
    }
    if r.dragged() {
        *width = (side.width() + r.drag_delta().x).clamp(220.0, max);
    }
}
