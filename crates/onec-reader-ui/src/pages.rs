//! The pages of the window: welcome, overview of the file, a table; and what floats over them (style, report).
use crate::i18n::{tr, trf};
use crate::theme::{self, alpha, mix, ENTER, S2, S3, S4, S6};
use crate::{graph, grid, icons, kit, App, Done, Tab, Work};
use eframe::egui::{self, pos2, vec2, Id, Rect, Sense, UiBuilder};
use onec_1cd::{check, config, export};

/// Focus id of the search field of a table.
pub fn search_id() -> Id {
    Id::NULL.with("table-search")
}

/// A page slides up a little and fades in when it changes.
fn enter(ui: &mut egui::Ui, key: impl std::hash::Hash + std::fmt::Debug) -> f32 {
    let id = Id::NULL.with("page-enter");
    let h = egui::Id::NULL.with(key);
    let last: Option<Id> = ui.data(|d| d.get_temp(id));
    if last != Some(h) {
        ui.data_mut(|d| d.insert_temp(id, h));
        ui.ctx().animate_value_with_time(id.with("a"), 0.0, 0.0);
    }
    let a = ui.ctx().animate_value_with_time(id.with("a"), 1.0, ENTER);
    let k = theme::ease(a);
    ui.set_opacity(k);
    k
}

impl App {
    // ---------- no file yet ----------
    pub fn welcome(&mut self, ui: &mut egui::Ui, body: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        let w = 460.0f32.min(body.width() - 40.0);
        let mut recent = self.recent();
        // only as many recent files as the window has room for
        let room = ((body.height() - 20.0 - 56.0 - 352.0) / 44.0)
            .floor()
            .max(0.0) as usize;
        recent.truncate(room);
        let h = 300.0
            + if recent.is_empty() {
                0.0
            } else {
                52.0 + recent.len() as f32 * 44.0
            };
        let card = Rect::from_center_size(body.center(), vec2(w, h.min(body.height() - 20.0)));
        let k = enter(ui, "welcome");
        let card = card.translate(vec2(0.0, (1.0 - k) * 12.0));
        kit::panel(ui.painter(), &self.fx, card);
        let mut ui = ui.new_child(
            UiBuilder::new()
                .max_rect(card.shrink(28.0))
                .layout(egui::Layout::top_down(egui::Align::Center)),
        );
        ui.set_clip_rect(card);
        ui.add_space(8.0);
        let (mark, _) = ui.allocate_exact_size(vec2(64.0, 64.0), Sense::hover());
        ui.painter().add(egui::Shape::Vec(l.kit.accent_fill(
            &ctx,
            mark,
            l.r_ctrl(64.0).min(20.0),
            l.mode,
            0.0,
            l.t,
        )));
        kit::icon(
            ui.painter(),
            mark.center(),
            icons::DATABASE,
            32.0,
            l.on_accent,
        );
        ui.add_space(S4);
        ui.label(
            egui::RichText::new(tr("Чтение базы"))
                .font(kit::medium(theme::T_DISPLAY))
                .color(l.text),
        );
        ui.add_space(2.0);
        let sub = tr("Файловые базы 1С (.1CD), .cf, .cfe, .epf, .erf, выгрузка XML и проект EDT — без 1С, только чтение.");
        ui.add(
            egui::Label::new(
                egui::RichText::new(sub)
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text2),
            )
            .wrap(),
        );
        ui.add_space(S6);
        ui.horizontal(|ui| {
            let bw = 360.0 + 50.0;
            ui.add_space(((ui.available_width() - bw) / 2.0).max(0.0));
            if kit::btn(tr("Открыть файл…"))
                .icon(icons::FOLDER_OPEN)
                .solid()
                .show(ui)
                .clicked()
            {
                self.pick_file(&ctx);
            }
            if kit::btn(tr("Открыть папку…"))
                .icon(icons::FOLDER)
                .tip(tr("Выгрузка XML (Configuration.xml) или проект 1C:EDT"))
                .show(ui)
                .clicked()
            {
                self.pick_folder(&ctx);
            }
            ui.add_space(4.0);
            kit::keycap(ui, "Ctrl O");
        });
        ui.add_space(S2);
        ui.label(
            egui::RichText::new(tr("или перетащите файл в окно"))
                .font(kit::sans(theme::T_META))
                .color(l.text3),
        );
        if !recent.is_empty() {
            ui.add_space(S6);
            ui.with_layout(egui::Layout::top_down(egui::Align::Min), |ui| {
                kit::section(ui, tr("НЕДАВНИЕ"));
                ui.add_space(2.0);
                for path in recent {
                    let (rect, r) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                    let m = kit::motion(ui, &r);
                    let p = ui.painter();
                    p.rect_filled(
                        rect,
                        l.r_ctrl(40.0).min(10.0),
                        alpha(l.text, 0.06 * m.hover),
                    );
                    kit::focus_ring(p, rect, l.r_ctrl(40.0).min(10.0), &l, m.focus);
                    kit::icon(
                        p,
                        pos2(rect.left() + 18.0, rect.center().y),
                        icons::DATABASE,
                        16.0,
                        mix(l.text3, l.accent, m.hover),
                    );
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    let dir = path
                        .parent()
                        .map(|d| d.display().to_string())
                        .unwrap_or_default();
                    let x = rect.left() + 38.0;
                    kit::line(
                        p,
                        x,
                        rect.center().y - 8.0,
                        &name,
                        kit::medium(theme::T_SMALL),
                        l.text,
                        rect.width() - 48.0,
                    );
                    kit::line(
                        p,
                        x,
                        rect.center().y + 9.0,
                        &dir,
                        kit::sans(theme::T_META),
                        l.text3,
                        rect.width() - 48.0,
                    );
                    if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        self.open(&ctx, path.clone());
                    }
                }
            });
        }
    }

    // ---------- the page beside the list ----------
    pub fn content(&mut self, ui: &mut egui::Ui, rect: Rect) {
        kit::panel(ui.painter(), &self.fx, rect);
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(S4 + 4.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        child.set_clip_rect(rect.shrink(1.0));
        if self.view.is_some() {
            self.table_page(&mut child, rect);
        } else if self.code_open {
            self.code_page(&mut child);
        } else {
            self.overview(&mut child);
        }
    }

    fn overview(&mut self, ui: &mut egui::Ui) {
        let Some(db) = self.db.clone() else { return };
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        enter(ui, "overview");
        let name = db
            .path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        ui.label(
            egui::RichText::new(name)
                .font(kit::medium(24.0))
                .color(l.text),
        );
        ui.add(
            egui::Label::new(
                egui::RichText::new(db.path.display().to_string())
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text3),
            )
            .truncate(),
        );
        ui.add_space(S4);

        // what can be done with the whole file
        let busy = self.task.is_some();
        let mut work: Option<(&str, Work)> = None;
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            let d = db.clone();
            if kit::btn(tr("Проверить"))
                .icon(icons::SHIELD_CHECK)
                .solid()
                .enabled(!busy)
                .tip(tr("Страницы и объекты всех таблиц"))
                .show(ui)
                .clicked()
            {
                work = Some((
                    tr("Проверка целостности"),
                    Box::new(move |p| {
                        let r = check::check(&d, false, p)?;
                        Ok(Done {
                            bad: r.errors() > 0,
                            text: r.to_text(),
                        })
                    }),
                ));
            }
            let d = db.clone();
            if kit::btn(tr("Полная проверка"))
                .icon(icons::SCAN_SEARCH)
                .enabled(!busy)
                .tip(tr("Ещё и каждая запись, тексты и двоичные данные (долго)"))
                .show(ui)
                .clicked()
            {
                work = Some((
                    tr("Полная проверка"),
                    Box::new(move |p| {
                        let r = check::check(&d, true, p)?;
                        Ok(Done {
                            bad: r.errors() > 0,
                            text: r.to_text(),
                        })
                    }),
                ));
            }
            if kit::btn(tr("Конфигурация .cf"))
                .icon(icons::FILE_DOWN)
                .enabled(!busy)
                .tip(tr("Сохранить конфигурацию базы (таблица CONFIG)"))
                .show(ui)
                .clicked()
            {
                if let Some(out) = rfd::FileDialog::new()
                    .add_filter(tr("Конфигурация"), &["cf"])
                    .set_file_name("1Cv8.cf")
                    .save_file()
                {
                    let d = db.clone();
                    work = Some((
                        tr("Сохранение конфигурации"),
                        Box::new(move |p| {
                            let t = config::main_table(&d).unwrap_or("CONFIG");
                            let n = config::save_cf(&d, t, &out, p)?;
                            Done::ok(trf("Сохранено файлов конфигурации: {}\n{}", &[&n, &out.display()]))
                        }),
                    ));
                }
            }
            if kit::btn(tr("Спасти данные"))
                .icon(icons::LIFE_BUOY)
                .enabled(!busy)
                .tip(tr("Все таблицы в CSV; нечитаемые записи пропускаются"))
                .show(ui)
                .clicked()
            {
                if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                    let d = db.clone();
                    let nm = if self.settings.names {
                        self.names.clone()
                    } else {
                        None
                    };
                    work = Some((
                        tr("Спасение данных"),
                        Box::new(move |p| {
                            let r = export::salvage(&d, &dir, nm.as_deref(), p)?;
                            Done::ok(trf("{}\nПапка: {}", &[&r, &dir.display()]))
                        }),
                    ));
                }
            }
        });
        if let Some((title, f)) = work {
            self.start_task(&ctx, title, f);
        }
        ui.add_space(S6);

        // figures of the file
        let counts = self.counts.lock().unwrap().clone();
        let known = counts.iter().filter(|c| c.is_some()).count();
        let records: u64 = counts.iter().flatten().sum();
        let filled = counts.iter().flatten().filter(|c| **c > 0).count();
        let tiles: [(char, &str, String, String); 4] = [
            (
                icons::HARD_DRIVE,
                tr("Размер"),
                kit::bytes(db.file_len),
                trf("страница {} КБ", &[&(db.page_size / 1024)]),
            ),
            (
                icons::LAYERS,
                tr("Формат"),
                db.version.as_str().to_string(),
                tr("файловая база 1С").into(),
            ),
            (
                icons::TABLE_2,
                tr("Таблиц"),
                kit::num(db.tables.len() as u64),
                trf("с записями {}", &[&kit::num(filled as u64)]),
            ),
            (
                icons::ROWS_3,
                tr("Записей"),
                if known < counts.len() {
                    format!("≈ {}", kit::num(records))
                } else {
                    kit::num(records)
                },
                if known < counts.len() {
                    trf("считаю… {}%", &[&(known * 100 / counts.len().max(1))])
                } else {
                    tr("по размеру таблиц, с удалёнными").into()
                },
            ),
        ];
        let gap = S3;
        let cols = if ui.available_width() > 760.0 { 4 } else { 2 };
        let tw = (ui.available_width() - gap * (cols as f32 - 1.0)) / cols as f32;
        let th = 104.0;
        let top = ui.cursor().top();
        let left = ui.cursor().left();
        for (i, (glyph, label, value, note)) in tiles.iter().enumerate() {
            let (c, r) = (i % cols, i / cols);
            let rect = Rect::from_min_size(
                pos2(left + c as f32 * (tw + gap), top + r as f32 * (th + gap)),
                vec2(tw, th),
            );
            // tiles come in one after another
            let k = theme::tween_bool(
                &ctx,
                Id::NULL.with(("tile", i, db.path.as_os_str())),
                true,
                ENTER + 0.06 * i as f32,
            );
            let rect = rect.translate(vec2(0.0, (1.0 - k) * 10.0));
            let mut p = ui.painter().clone();
            p.multiply_opacity(k);
            kit::surface(&p, &self.fx, rect, l.r_card(), 0.5);
            kit::icon(
                &p,
                rect.left_top() + vec2(26.0, 28.0),
                *glyph,
                18.0,
                l.accent,
            );
            kit::line(
                &p,
                rect.left() + 46.0,
                rect.top() + 28.0,
                label,
                kit::sans(theme::T_META),
                l.text2,
                tw - 56.0,
            );
            kit::line(
                &p,
                rect.left() + 18.0,
                rect.top() + 62.0,
                value,
                kit::medium(22.0),
                l.text,
                tw - 30.0,
            );
            kit::line(
                &p,
                rect.left() + 18.0,
                rect.top() + 88.0,
                note,
                kit::sans(theme::T_META),
                l.text3,
                tw - 30.0,
            );
        }
        let rows = tiles.len().div_ceil(cols);
        ui.add_space(rows as f32 * (th + gap));

        // warnings found while opening
        if !db.warnings.is_empty() {
            ui.add_space(S2);
            kit::section(ui, tr("ЗАМЕЧАНИЯ ПРИ ОТКРЫТИИ"));
            for w in &db.warnings {
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                    kit::icon(
                        ui.painter(),
                        dot.center(),
                        icons::TRIANGLE_ALERT,
                        14.0,
                        l.warn,
                    );
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(w)
                                .font(kit::sans(theme::T_SMALL))
                                .color(l.text2),
                        )
                        .wrap(),
                    );
                });
            }
        } else {
            ui.add_space(S2);
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                kit::icon(ui.painter(), dot.center(), icons::CHECK, 14.0, l.ok);
                let t = tr("Заголовок файла и список таблиц прочитаны без замечаний. Выберите таблицу слева.");
                ui.label(egui::RichText::new(t).font(kit::sans(theme::T_SMALL)).color(l.text2));
            });
        }
    }

    // ---------- a table ----------
    fn table_page(&mut self, ui: &mut egui::Ui, panel: Rect) {
        let Some(db) = self.db.clone() else { return };
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        let (titles, tname, index) = {
            let v = self.view.as_ref().unwrap();
            let titles: Vec<String> = v
                .table
                .desc
                .fields
                .iter()
                .map(|f| self.field_title(&f.name))
                .collect();
            (titles, self.table_title(v.table.name()), v.index)
        };
        enter(ui, ("table", index));
        let use_names = self.settings.names;
        let names = self.names.clone();
        let busy = self.task.is_some();
        let mut work: Option<(String, Work)> = None;
        let v = self.view.as_mut().unwrap();

        // title and tabs
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            let raw = v.table.name().to_string();
            let main = tname.clone().unwrap_or_else(|| raw.clone());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                kit::segmented(
                    ui,
                    Id::NULL.with("tabs"),
                    &mut v.tab,
                    &[
                        (Tab::Data, tr("Данные")),
                        (Tab::Structure, tr("Структура")),
                        (Tab::Links, tr("Связи")),
                    ],
                );
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&main)
                                .font(kit::medium(20.0))
                                .color(l.text),
                        )
                        .truncate(),
                    );
                    if tname.is_some() {
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&raw)
                                    .font(kit::mono(12.0))
                                    .color(l.text3),
                            )
                            .truncate(),
                        );
                    }
                });
            });
        });
        for e in &v.table.errors {
            ui.horizontal(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
                kit::icon(
                    ui.painter(),
                    dot.center(),
                    icons::TRIANGLE_ALERT,
                    14.0,
                    l.bad,
                );
                ui.label(
                    egui::RichText::new(e.to_string())
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.bad),
                );
            });
        }
        ui.add_space(S2);
        if v.tab == Tab::Structure {
            grid::structure(ui, &v.table, &titles, &l);
            return;
        }
        if v.tab == Tab::Links {
            self.links_page(ui, index);
            return;
        }

        // search and export
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = S2;
            let field = kit::search(ui, search_id(), &mut v.search, tr("Найти в записях (Enter)"), 280.0f32.min(ui.available_width() * 0.4));
            let texts = kit::btn(tr("и в текстах")).small().ghost().on(v.search_texts).tip(tr("Искать и в длинных текстах (медленнее)")).show(ui);
            if texts.clicked() {
                v.search_texts = !v.search_texts;
            }
            // a result of another query is not shown as if it were this one
            if field.response.changed() {
                v.found = None;
            }
            let again = texts.clicked() && v.found.is_some();
            if (field.submitted || again) && !v.search.is_empty() {
                if let Some(live) = v.live.clone() {
                    let (d, t, q, tx) = (db.clone(), v.table.clone(), v.search.clone(), v.search_texts);
                    v.search_job = Some(crate::jobs::Job::spawn(&ctx, tr("поиск"), move |p| t.search(&d, &live, &q, tx, p)));
                    v.selected = None;
                }
            }
            if v.search.is_empty() && v.found.is_some() {
                v.found = None;
            }
            if let Some(j) = &v.search_job {
                let (bar, _) = ui.allocate_exact_size(vec2(90.0, 4.0), Sense::hover());
                kit::progress(ui, Id::NULL.with("search-progress"), bar, j.progress.fraction());
                if kit::icon_btn(icons::X, tr("Остановить поиск")).small().show(ui).clicked() {
                    j.cancel();
                }
            }
            let total = v.live.as_ref().map(|x| x.len());
            let status = match (total, &v.found) {
                (None, _) => match &v.live_job {
                    Some(j) => trf("читаю записи… {}%", &[&format!("{:.0}", j.progress.fraction() * 100.0)]),
                    None => String::new(),
                },
                (Some(t), None) => trf("Записей: {}", &[&kit::num(t as u64)]),
                (Some(t), Some(f)) => trf("Найдено {} из {}", &[&kit::num(f.len() as u64), &kit::num(t as u64)]),
            };
            ui.label(egui::RichText::new(status).font(kit::sans(theme::T_SMALL)).color(l.text2));
            if v.unreadable > 0 {
                kit::chip(ui, &trf("нечитаемых {}", &[&kit::num(v.unreadable)]), l.bad);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let rows = v.rows().cloned();
                for (label, ext, glyph) in [("Excel", "xlsx", icons::FILE_SPREADSHEET), ("CSV", "csv", icons::FILE_DOWN)] {
                    let tip = tr("Выгрузить записи (найденные, если был поиск)");
                    if kit::btn(label).icon(glyph).small().enabled(!busy && rows.is_some()).tip(tip).show(ui).clicked() {
                        let file = format!("{}.{ext}", v.table.name());
                        if let Some(out) = rfd::FileDialog::new().add_filter(ext, &[ext]).set_file_name(&file).save_file() {
                            let (d, t, s) = (db.clone(), v.table.clone(), rows.clone().unwrap());
                            let nm = if use_names { names.clone() } else { None };
                            let xlsx = ext == "xlsx";
                            work = Some((
                                trf("Выгрузка {}", &[&file]),
                                Box::new(move |p| {
                                    let st = if xlsx {
                                        export::to_xlsx(&d, &t, Some(&s), nm.as_deref(), &out, p)?
                                    } else {
                                        export::to_csv(&d, &t, Some(&s), nm.as_deref(), &out, p)?
                                    };
                                    let mut m = trf("Выгружено записей: {}\n{}", &[&st.rows, &out.display()]);
                                    if st.unreadable > 0 {
                                        m += &trf("\nНе прочитано записей: {}", &[&st.unreadable]);
                                    }
                                    if xlsx && st.rows > export::XLSX_ROWS {
                                        m += tr("\nЗаписей больше, чем строк на листе Excel: продолжение на следующих листах.");
                                    }
                                    Done::ok(m)
                                }),
                            ));
                        }
                    }
                }
            });
        });
        ui.add_space(S3);

        // the records; the record card covers only them, the tools above stay in reach
        let grid_top = ui.cursor().top();
        let clicked = grid::records(ui, &db, v, &titles, self.refs.as_deref(), &l);
        if let Some(s) = clicked {
            v.selected = if v.selected == Some(s) { None } else { Some(s) };
        }
        let all_titles = self
            .table_titles
            .as_ref()
            .map(|(_, t)| t.clone())
            .unwrap_or_default();
        let name_of = |i: usize| {
            all_titles
                .get(i)
                .filter(|t| !t.is_empty())
                .cloned()
                .unwrap_or_else(|| db.tables[i].name.clone())
        };
        let rx = grid::Refs {
            index: self.refs.as_deref(),
            name_of: &name_of,
        };
        let v = self.view.as_mut().unwrap();
        let out = grid::drawer(&ctx, &self.fx, panel, grid_top, &db, v, &titles, &rx, &l);
        let error = out.error;
        if out.find_usage {
            self.find_usage(&ctx);
        }
        if let Some((index, slot)) = out.jump {
            self.jump(index, slot);
        }
        if let Some((title, f)) = work {
            self.start_task(&ctx, &title, f);
        }
        if let Some(e) = error {
            self.toasts.push(&ctx, kit::Tone::Bad, tr("Не сохранилось"), e);
        }
    }

    /// The diagram of the table's links.
    fn links_page(&mut self, ui: &mut egui::Ui, index: usize) {
        let l = self.look.clone();
        let Some(db) = self.db.clone() else { return };
        let Some(links) = self.links.clone() else {
            ui.add_space(S3);
            let (text, f) = match (&self.links_job, &self.refs_job) {
                (Some(j), _) => (tr("Читаю связи таблиц…"), j.progress.fraction()),
                (None, Some(j)) => (tr("Читаю ссылки записей…"), j.progress.fraction()),
                _ => (tr("Связи не прочитались"), 0.0),
            };
            ui.label(
                egui::RichText::new(text)
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text2),
            );
            let (r, _) = ui.allocate_exact_size(vec2(320.0, 4.0), Sense::hover());
            kit::progress(ui, Id::NULL.with("links-progress"), r, f);
            return;
        };
        let named = self.settings.names && self.names.is_some();
        if self.view.as_ref().is_some_and(|v| {
            v.graph
                .as_ref()
                .is_none_or(|g| g.center != index || g.named != named)
        }) {
            let raw = |i: usize| db.tables[i].name.clone();
            let title = |i: usize| {
                self.table_title(&db.tables[i].name)
                    .unwrap_or_else(|| db.tables[i].name.clone())
            };
            let field = |t: usize, f: usize| self.field_title(&db.tables[t].fields[f].name);
            let mut g = graph::Graph::build(index, &links, &raw, &title, &field);
            g.named = named;
            self.view.as_mut().unwrap().graph = Some(g);
        }
        ui.horizontal(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(16.0, 18.0), Sense::hover());
            kit::icon(ui.painter(), dot.center(), icons::INFO, 14.0, l.text3);
            let t = "Слева — таблицы, которые ссылаются на эту, справа — на что ссылается она. Связи найдены по первым \
                     200 записям каждой таблицы: у пустых таблиц их не видно.";
            ui.add(egui::Label::new(egui::RichText::new(t).font(kit::sans(theme::T_META)).color(l.text3)).wrap());
        });
        ui.add_space(S2);
        let rect = ui.available_rect_before_wrap();
        ui.painter().rect_stroke(
            rect,
            l.r_card(),
            egui::Stroke::new(1.0, l.hair),
            egui::StrokeKind::Inside,
        );
        let mut open = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(rect.shrink(1.0)), |ui| {
            ui.set_clip_rect(rect.shrink(1.0));
            if let Some(g) = self.view.as_mut().and_then(|v| v.graph.as_mut()) {
                open = graph::show(ui, g, &l);
            }
        });
        if let Some(t) = open {
            let ctx = ui.ctx().clone();
            self.select_table(&ctx, t);
            if let Some(v) = &mut self.view {
                v.tab = Tab::Links;
            }
        }
    }

    // ---------- the look ----------
    pub fn style_popover(&mut self, ctx: &egui::Context) {
        let anchor: Rect = ctx
            .data(|d| d.get_temp(Id::NULL.with("style-anchor")))
            .unwrap_or(Rect::NOTHING);
        let mut open = self.style_open;
        let s = &mut self.settings;
        let id = Id::NULL.with("style-pop");
        kit::popover(ctx, &self.fx, id, &mut open, anchor, true, 320.0, |ui| {
            let l = kit::look(ui.ctx());
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.add_space(4.0);
                let mut light = s.light;
                kit::segmented(
                    ui,
                    id.with("mode"),
                    &mut light,
                    &[(false, tr("Тёмная")), (true, tr("Светлая"))],
                );
                s.light = light;
            });
            ui.add_space(4.0);
            ui.indent("toggles", |ui| {
                ui.set_width(ui.available_width() - 6.0);
                kit::toggle_row(
                    ui,
                    tr("Минимализм"),
                    Some(tr("Плоские поверхности, спокойный фон, без движения")),
                    &mut s.minimal,
                );
                kit::toggle_row(
                    ui,
                    tr("Движение фона"),
                    Some(tr("Медленное движение фона, только когда окно впереди")),
                    &mut s.motion,
                );
                kit::toggle_row(
                    ui,
                    tr("Рамка окна системы"),
                    Some(tr("Рамка и заголовок окна от системы вместо своих")),
                    &mut s.system_frame,
                );
            });
            ui.add_space(6.0);
            kit::hairline(ui.painter(), ui.max_rect().x_range(), ui.cursor().top(), &l);
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.add_space(10.0);
                kit::section(ui, tr("СТИЛЬ ИЗ UI-КАТАЛОГА"));
            });
            let h = (ui.ctx().content_rect().height() - 320.0).clamp(160.0, 12.0 * 42.0);
            egui::ScrollArea::vertical()
                .max_height(h)
                .min_scrolled_height(h)
                .show(ui, |ui| {
                    for kit_style in ui_kit::styles::all() {
                        let mode = if s.light {
                            ui_kit::Mode::Light
                        } else {
                            ui_kit::Mode::Dark
                        };
                        let p = *kit_style.pal(mode);
                        let (rect, r) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                        let m = kit::motion(ui, &r);
                        let chosen = s.style == kit_style.id;
                        let painter = ui.painter();
                        let radius = l.r_ctrl(40.0).min(10.0);
                        painter.rect_filled(
                            rect,
                            radius,
                            alpha(l.text, if chosen { 0.08 } else { 0.06 * m.hover }),
                        );
                        // a swatch: the background of the style with its two accents on it
                        let sw = Rect::from_min_size(
                            pos2(rect.left() + 8.0, rect.center().y - 12.0),
                            vec2(38.0, 24.0),
                        );
                        painter.add(ui_kit::paint::gradient_rect(
                            ui.ctx(),
                            sw,
                            6,
                            ui_kit::paint::Grad::Corners(p.bg),
                        ));
                        painter.circle_filled(pos2(sw.left() + 13.0, sw.center().y), 5.5, p.accent);
                        painter.circle_filled(
                            pos2(sw.left() + 25.0, sw.center().y),
                            5.5,
                            p.accent2,
                        );
                        painter.rect_stroke(
                            sw,
                            6.0,
                            egui::Stroke::new(1.0, l.hair),
                            egui::StrokeKind::Inside,
                        );
                        let fg = if chosen {
                            l.text
                        } else {
                            mix(l.text2, l.text, m.hover)
                        };
                        kit::line(
                            painter,
                            sw.right() + 12.0,
                            rect.center().y,
                            kit_style.name,
                            kit::sans(theme::T_SMALL),
                            fg,
                            rect.width() - 100.0,
                        );
                        if chosen {
                            kit::icon(
                                painter,
                                pos2(rect.right() - 18.0, rect.center().y),
                                icons::CHECK,
                                16.0,
                                l.accent,
                            );
                        }
                        kit::focus_ring(painter, rect, radius, &l, m.focus);
                        let r = kit::tip(
                            r.on_hover_cursor(egui::CursorIcon::PointingHand),
                            kit_style.about,
                        );
                        if r.clicked() {
                            s.style = kit_style.id.to_string();
                        }
                    }
                });
            false
        });
        self.style_open = open;
    }

    // ---------- the result of a long action ----------
    pub fn report_modal(&mut self, ctx: &egui::Context) {
        let Some((title, text, bad)) = self.report.clone() else {
            return;
        };
        let l = self.look.clone();
        let screen = ctx.content_rect();
        let w = 640.0f32.min(screen.width() - 60.0);
        let id = Id::NULL.with("report");
        // the card is painted by the style; its size is that of the previous frame
        let last: Option<Rect> = ctx.data(|d| d.get_temp(id.with("rect")));
        let fx = self.fx.clone();
        let r = egui::Modal::new(id)
            .backdrop_color(alpha(l.bg, 0.6))
            .frame(egui::Frame::NONE.inner_margin(22))
            .show(ctx, |ui| {
                if let Some(rect) = last {
                    kit::float_surface(ui.painter(), &fx, rect, l.r_card(), 1.0);
                }
                ui.set_width(w);
                let mut close = false;
                ui.horizontal(|ui| {
                    let (dot, _) = ui.allocate_exact_size(vec2(22.0, 26.0), Sense::hover());
                    let (glyph, tone) = if bad {
                        (icons::TRIANGLE_ALERT, l.bad)
                    } else {
                        (icons::CHECK, l.ok)
                    };
                    kit::icon(ui.painter(), dot.center(), glyph, 18.0, tone);
                    ui.label(
                        egui::RichText::new(&title)
                            .font(kit::medium(theme::T_TITLE))
                            .color(l.text),
                    );
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::icon_btn(icons::X, tr("Закрыть")).show(ui).clicked() {
                            close = true;
                        }
                    });
                });
                ui.add_space(S3);
                let h = (screen.height() * 0.5).min(420.0);
                egui::ScrollArea::vertical().max_height(h).show(ui, |ui| {
                    ui.add(
                        egui::Label::new(
                            egui::RichText::new(&text)
                                .font(kit::mono(12.5))
                                .color(l.text2),
                        )
                        .wrap()
                        .selectable(true),
                    );
                });
                ui.add_space(S4);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if kit::btn(tr("Готово")).solid().show(ui).clicked() {
                        close = true;
                    }
                    if kit::btn(tr("Копировать")).icon(icons::COPY).show(ui).clicked() {
                        ui.ctx().copy_text(text.clone());
                    }
                });
                close
            });
        if last != Some(r.response.rect) {
            ctx.data_mut(|d| d.insert_temp(id.with("rect"), r.response.rect));
            ctx.request_repaint();
        }
        if r.inner || r.should_close() {
            self.report = None;
        }
    }
}
