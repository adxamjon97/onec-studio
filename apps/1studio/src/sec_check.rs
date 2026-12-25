//! «Kod tekshiruv»: the BSL check without Java (bsl-check, the rules of BSL Language Server) of a module, a folder,
//! an XML dump or an EDT project. A run is `1studio check PATH --report FILE` in a child process; the report
//! becomes a table of findings: buttons by severity with counts (blockers and critical on by default), a search
//! by rule, module and text, pages of 200 rows; a click shows the module at that line. The filter and the pages
//! are made once per change (`report::View`), so a report of 300 000+ findings costs a frame nothing.

use onec_reader_ui::i18n::{tr, trf};
use crate::app::Studio;
use crate::config::Config;
use crate::proc::{self, ChildJob};
use crate::report::{Filter, PAGE, Page, Report, Severity, View};
use crate::widgets::{self, Pick, id};
use eframe::egui::{self, Color32, Rect, Sense, pos2, vec2};
use onec_reader_ui::theme::{self, GAP, Look, T_META, T_SMALL, TOP};
use onec_reader_ui::{icons, kit};
use std::path::PathBuf;

pub struct Check {
    pub path: String,
    pub job: Option<ChildJob>,
    report_file: PathBuf,
    pub report: Option<Report>,
    pub error: Option<String>,
    pub filter: Filter,
    /// The rows of the filter, made once per change of the filter or the report (`view_for` is the filter it
    /// was made for).
    pub view: View,
    view_for: Option<Filter>,
    /// The page shown, from 0.
    pub page: usize,
    /// Index into `Report::findings`.
    pub selected: Option<usize>,
    /// The module of the selected finding: path and text.
    source: Option<(String, Result<String, String>)>,
    scroll_to: bool,
    runs: u32,
    /// How long the last check took, for the summary.
    took: String,
}

impl Check {
    pub fn new(cfg: &Config) -> Check {
        Check {
            path: cfg.check_path.clone(),
            job: None,
            report_file: PathBuf::new(),
            report: None,
            error: None,
            filter: Filter::default(),
            view: View::default(),
            view_for: None,
            page: 0,
            selected: None,
            source: None,
            scroll_to: false,
            runs: 0,
            took: String::new(),
        }
    }

    pub fn busy(&mut self) -> bool {
        self.job.as_mut().is_some_and(ChildJob::running)
    }

    /// Starts a check of `path` (a running one is stopped).
    pub fn start(&mut self, ctx: &egui::Context) {
        self.runs += 1;
        self.report_file = std::env::temp_dir().join(format!("1studio-check-{}-{}.json", std::process::id(), self.runs));
        let _ = std::fs::remove_file(&self.report_file);
        let args = vec![
            "check".to_string(),
            self.path.trim().to_string(),
            "--report".into(),
            self.report_file.display().to_string(),
            "--limit".into(),
            "0".into(),
        ];
        self.set_report(None);
        self.error = None;
        self.job = Some(ChildJob::spawn(tr("проверка"), None, args, crate::task::repainter(ctx)));
    }

    /// A new report (or none): the rows are made again, the selection and the page start over.
    pub fn set_report(&mut self, report: Option<Report>) {
        self.report = report;
        self.view_for = None;
        self.view = View::default();
        self.page = 0;
        self.selected = None;
        self.source = None;
    }

    /// Makes the rows again when the filter changed since they were made; nothing otherwise (every frame).
    pub fn refresh(&mut self) {
        let Some(rep) = self.report.as_ref() else { return };
        if self.view_for.as_ref() != Some(&self.filter) {
            self.view = rep.view(&self.filter);
            self.view_for = Some(self.filter.clone());
            self.page = 0;
        }
    }

    /// The page of the rows now shown.
    pub fn current_page(&self) -> Page {
        Page::of(self.view.rows.len(), self.page, PAGE)
    }
}

/// The names of a severity: the row («Блокирующая») and the filter button («Блокирующие»).
fn sev_name(s: Severity) -> &'static str {
    match s {
        Severity::Blocker => tr("Блокирующая"),
        Severity::Critical => tr("Критичная"),
        Severity::Major => tr("Важная"),
        Severity::Minor => tr("Мелкая"),
        Severity::Info => tr("Инфо"),
    }
}

fn sev_button(s: Severity) -> &'static str {
    match s {
        Severity::Blocker => tr("Блокирующие"),
        Severity::Critical => tr("Критичные"),
        Severity::Major => tr("Важные"),
        Severity::Minor => tr("Мелкие"),
        Severity::Info => tr("Инфо"),
    }
}

/// The colour of a severity's dot: red, orange, amber, grey, the accent.
fn sev_color(l: &Look, s: Severity) -> Color32 {
    match s {
        Severity::Blocker => l.bad,
        Severity::Critical => l.warn,
        Severity::Major => Color32::from_rgb(0xE3, 0xB3, 0x41),
        Severity::Minor => l.text3,
        Severity::Info => l.accent,
    }
}

impl Studio {
    pub fn poll_check(&mut self, ctx: &egui::Context) {
        let c = &mut self.check;
        let Some(j) = c.job.as_mut() else { return };
        let Some(code) = j.end_once() else { return };
        let took = proc::duration_text(j.elapsed());
        match std::fs::read_to_string(&c.report_file).map_err(|e| e.to_string()).and_then(|t| Report::parse(&t)) {
            Ok(r) => {
                let _ = std::fs::remove_file(&c.report_file);
                let text = trf("файлов {} · ошибок {} · предложений {} · {}", &[&r.checked_files, &r.errors, &r.warnings, &took]);
                c.took = took;
                c.set_report(Some(r));
                self.toast_ok(ctx, tr("Проверка закончена"), text);
            }
            Err(e) => {
                let last = j.lines_from(0).into_iter().rev().find(|l| !l.text.trim().is_empty()).map(|l| l.text).unwrap_or_default();
                let msg = if code == 0 { e } else { trf("код {}: {}", &[&code, &last]) };
                c.error = Some(msg.clone());
                self.toast_bad(ctx, tr("Проверка не удалась"), msg);
            }
        }
    }

    pub fn show_check(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        let mut right = widgets::header(ui, head, crate::config::Section::Check.label(), tr("Проверка BSL без Java: правила BSL Language Server на tree-sitter-bsl"), &l);
        let running = self.check.busy();
        let mut start = false;
        if kit::btn(tr("Проверить")).icon(icons::SHIELD_CHECK).solid().enabled(!self.check.path.trim().is_empty() && !running).show(&mut right).clicked() {
            start = true;
        }
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        let top = Rect::from_min_size(body.min, vec2(body.width(), 104.0));
        let rest = Rect::from_min_max(pos2(body.left(), top.bottom() + GAP), body.max);
        let w = (rest.width() * 0.58).max(420.0);
        let list = Rect::from_min_size(rest.min, vec2(w, rest.height()));
        let code = Rect::from_min_max(pos2(list.right() + GAP, rest.top()), rest.max);

        let mut u = widgets::card(ui, &fx, top);
        widgets::path_field(&mut u, tr("Что проверить: модуль .bsl/.os, каталог, XML-выгрузка или проект EDT"), &mut self.check.path, Pick::Folder, tr("/путь/к/выгрузке"));
        if start {
            self.cfg.check_path = self.check.path.clone();
            self.check.start(&ctx);
        }

        self.check.refresh();
        let c = &mut self.check;
        let mut u = widgets::card(ui, &fx, list);
        if let Some(j) = c.job.as_mut()
            && j.running() {
                let note = j.lines_from(j.line_count().saturating_sub(1)).pop().map(|l| l.text).unwrap_or_default();
                let title = trf("Проверка · {}", &[&proc::duration_text(j.elapsed())]);
                if widgets::progress_line(&mut u, id("check-p"), &title, &note, j.fraction()) {
                    j.cancel();
                }
                u.add_space(8.0);
            }
        if let Some(e) = &c.error {
            u.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
        }
        let Some(rep) = c.report.as_ref() else {
            if c.job.is_none() {
                widgets::empty(&mut u, list, icons::SHIELD_CHECK, tr("Выберите, что проверить"), tr("Замечания появятся здесь; щелчок — строка модуля"));
            }
            let mut o = widgets::card(ui, &fx, code);
            widgets::empty(&mut o, code, icons::FILE_TEXT, tr("Текст модуля"), "");
            return;
        };

        // the summary: files, findings, time
        u.horizontal(|ui| {
            kit::chip(ui, &trf("файлов {}", &[&kit::num(rep.checked_files as u64)]), l.text2);
            kit::chip(ui, &trf("замечаний {}", &[&kit::num(rep.findings.len() as u64)]), if rep.errors > 0 { l.bad } else { l.ok });
            if !c.took.is_empty() {
                ui.label(egui::RichText::new(trf("проверено за {}", &[&c.took])).font(kit::sans(T_META)).color(l.text3));
            }
        });
        u.add_space(8.0);

        // the filter: severity buttons with counts, then the search and «shown N–M of K»
        u.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            for s in Severity::ALL {
                let mut on = c.filter.on(s);
                let text = format!("{} {}", sev_button(s), kit::num(c.view.counts[s as usize] as u64));
                if kit::dot_toggle(ui, sev_color(&l, s), &text, &mut on) {
                    c.filter.set(s, on);
                }
            }
        });
        u.add_space(8.0);
        let page = c.current_page();
        let (from, to) = page.shown();
        u.horizontal(|ui| {
            let shown = if to == 0 {
                tr("Нет замечаний по фильтру").to_string()
            } else {
                trf("Показано {}–{} из {}", &[&kit::num(from as u64), &kit::num(to as u64), &kit::num(c.view.rows.len() as u64)])
            };
            let sw = ui.painter().layout_no_wrap(shown.clone(), kit::sans(T_META), l.text2).size().x;
            let field_w = (ui.available_width() - sw - 16.0).clamp(160.0, 420.0);
            kit::search(ui, id("check-search"), &mut c.filter.text, tr("Поиск: правило, модуль, текст"), field_w);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(egui::RichText::new(shown).font(kit::sans(T_META)).color(l.text2));
            });
        });
        u.add_space(8.0);

        // the table: severity, rule, module, line; the rows of the page only
        let row_h = 34.0;
        let col_sev = 112.0;
        let col_line = 52.0;
        let head_rect = u.allocate_exact_size(vec2(u.available_width(), 24.0), Sense::hover()).0;
        let x0 = head_rect.left() + 10.0;
        let text_w = head_rect.width() - 10.0 - col_sev - col_line - 16.0;
        let col_rule = (text_w * 0.4).max(90.0);
        let col_mod = text_w - col_rule;
        {
            let p = u.painter();
            let y = head_rect.center().y - 7.0;
            let f = kit::medium(T_META);
            kit::line(p, x0, y, tr("Важность"), f.clone(), l.text3, col_sev);
            kit::line(p, x0 + col_sev, y, tr("Правило"), f.clone(), l.text3, col_rule);
            kit::line(p, x0 + col_sev + col_rule + 8.0, y, tr("Модуль"), f.clone(), l.text3, col_mod);
            kit::line_right(p, head_rect.right() - 6.0, y, tr("Строка"), f, l.text3);
            kit::hairline(p, head_rect.x_range(), head_rect.bottom() - 0.5, &l);
        }
        let rows = &c.view.rows[page.from..page.to];
        let mut pick = None;
        let list_h = (u.available_height() - 44.0).max(60.0);
        egui::ScrollArea::vertical().id_salt(("check-list", page.number)).max_height(list_h).auto_shrink([false, false]).show_rows(&mut u, row_h, rows.len(), |ui, range| {
            for &i in &rows[range] {
                let i = i as usize;
                let f = &rep.findings[i];
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                let p = ui.painter();
                if c.selected == Some(i) {
                    p.rect_filled(rect, 8.0, l.selected());
                } else if r.hovered() {
                    p.rect_filled(rect, 8.0, theme::alpha(l.text, 0.05));
                }
                let x = rect.left() + 10.0;
                let y = rect.center().y - 8.0;
                let color = sev_color(&l, f.severity);
                p.circle_filled(pos2(x + 4.0, rect.center().y), 4.0, color);
                kit::line(p, x + 16.0, y, sev_name(f.severity), kit::sans(T_SMALL), l.text, col_sev - 16.0);
                kit::line(p, x + col_sev, y, &f.issue.rule, kit::sans(T_SMALL), l.text, col_rule - 8.0);
                kit::line(p, x + col_sev + col_rule + 8.0, y, rep.short_path(f), kit::sans(T_SMALL), l.text2, col_mod);
                kit::line_right(p, rect.right() - 6.0, y, &f.issue.line.to_string(), kit::mono(T_SMALL), l.text2);
                kit::hairline(p, rect.x_range(), rect.bottom() - 0.5, &l);
                let r = r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(format!("{}\n{}:{}", f.issue.message, rep.short_path(f), f.issue.line));
                if r.clicked() {
                    pick = Some(i);
                }
            }
        });

        // the pages: first, back, «1 / 13», forward, last
        u.add_space(6.0);
        u.horizontal(|ui| {
            let total_w = 4.0 * 92.0 + 72.0;
            let pad = ((ui.available_width() - total_w) / 2.0).max(0.0);
            ui.add_space(pad);
            ui.spacing_mut().item_spacing.x = 8.0;
            let has_prev = page.number > 0;
            let has_next = page.number + 1 < page.count;
            if kit::btn(&format!("« {}", tr("Первая"))).small().enabled(has_prev).show(ui).clicked() {
                c.page = 0;
            }
            if kit::btn(&format!("‹ {}", tr("Назад"))).small().enabled(has_prev).show(ui).clicked() {
                c.page = page.prev();
            }
            let n = format!("{} / {}", page.number + 1, page.count);
            ui.add_sized([72.0, 28.0], egui::Label::new(egui::RichText::new(n).font(kit::medium(T_SMALL)).color(l.text)));
            if kit::btn(&format!("{} ›", tr("Вперёд"))).small().enabled(has_next).show(ui).clicked() {
                c.page = page.next();
            }
            if kit::btn(&format!("{} »", tr("Последняя"))).small().enabled(has_next).show(ui).clicked() {
                c.page = page.last();
            }
        });

        if let Some(i) = pick {
            c.selected = Some(i);
            c.scroll_to = true;
            let path = rep.path(&rep.findings[i]).to_string();
            if c.source.as_ref().is_none_or(|(p, _)| *p != path) {
                // a module is small: read at once
                let text = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()).map_err(|e| e.to_string());
                c.source = Some((path, text));
            }
        }

        // the module at the line of the finding
        let mut o = widgets::card(ui, &fx, code);
        let Some(i) = c.selected else {
            widgets::empty(&mut o, code, icons::FILE_TEXT, tr("Выберите замечание"), tr("Здесь откроется модуль на строке замечания"));
            return;
        };
        let f = rep.findings[i].clone();
        let (short, full) = (rep.short_path(&f).to_string(), rep.path(&f).to_string());
        let color = sev_color(&l, f.severity);
        o.horizontal(|ui| {
            widgets::title(ui, &format!("{short}:{}", f.issue.line));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::EXTERNAL_LINK, tr("Открыть модуль в редакторе")).small().show(ui).clicked() {
                    widgets::open_path(std::path::Path::new(&full));
                }
            });
        });
        o.label(egui::RichText::new(format!("{} · {} · {}", sev_name(f.severity), f.issue.rule, f.issue.message)).font(kit::sans(T_META)).color(color));
        o.add_space(6.0);
        match c.source.as_ref().map(|(_, t)| t) {
            Some(Ok(text)) => {
                let scroll = std::mem::take(&mut c.scroll_to);
                egui::ScrollArea::both().id_salt(("check-src", &full)).auto_shrink([false, false]).show(&mut o, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, line) in text.lines().enumerate() {
                        let n = n as u32 + 1;
                        let hit = n == f.issue.line;
                        let r = ui.horizontal(|ui| {
                            ui.add_sized([44.0, 16.0], egui::Label::new(egui::RichText::new(n.to_string()).font(kit::mono(12.0)).color(l.text3)));
                            let t = egui::RichText::new(line.replace('\t', "    ")).font(kit::mono(12.0)).color(if hit { l.text } else { l.text2 });
                            ui.add(egui::Label::new(if hit { t.background_color(theme::alpha(color, 0.18)) } else { t }).extend());
                        });
                        if hit && scroll {
                            r.response.scroll_to_me(Some(egui::Align::Center));
                        }
                    }
                });
            }
            Some(Err(e)) => widgets::note(&mut o, e),
            None => {}
        }
    }
}
