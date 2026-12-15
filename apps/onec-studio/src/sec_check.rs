//! «Kod tekshiruv»: the BSL check without Java (bsl-check, the rules of BSL Language Server) of a module, a folder,
//! an XML dump or an EDT project. A run is `1C_Studio check PATH --report FILE` in a child process; the report
//! becomes a list of findings (filter by level, rule, text); a click shows the module at that line.

use onec_reader_ui::i18n::{tr, trf};
use crate::app::Studio;
use crate::config::Config;
use crate::proc::{self, ChildJob};
use crate::report::{Filter, Report};
use crate::widgets::{self, Pick, id};
use eframe::egui::{self, Rect, Sense, pos2, vec2};
use onec_reader_ui::theme::{GAP, T_META, T_SMALL, TOP};
use onec_reader_ui::{icons, kit};
use std::path::PathBuf;

pub struct Check {
    pub path: String,
    pub job: Option<ChildJob>,
    report_file: PathBuf,
    pub report: Option<Report>,
    pub error: Option<String>,
    pub filter: Filter,
    pub selected: Option<usize>,
    /// The module of the selected finding: path and text.
    source: Option<(String, Result<String, String>)>,
    scroll_to: bool,
    runs: u32,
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
            selected: None,
            source: None,
            scroll_to: false,
            runs: 0,
        }
    }

    pub fn busy(&mut self) -> bool {
        self.job.as_mut().is_some_and(ChildJob::running)
    }

    /// Starts a check of `path` (a running one is stopped).
    pub fn start(&mut self, ctx: &egui::Context) {
        self.runs += 1;
        self.report_file = std::env::temp_dir().join(format!("1c-studio-check-{}-{}.json", std::process::id(), self.runs));
        let _ = std::fs::remove_file(&self.report_file);
        let args = vec![
            "check".to_string(),
            self.path.trim().to_string(),
            "--report".into(),
            self.report_file.display().to_string(),
            "--limit".into(),
            "0".into(),
        ];
        self.report = None;
        self.error = None;
        self.selected = None;
        self.source = None;
        self.job = Some(ChildJob::spawn(tr("проверка"), None, args, crate::task::repainter(ctx)));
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
                c.report = Some(r);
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
        let w = (rest.width() * 0.5).max(360.0);
        let list = Rect::from_min_size(rest.min, vec2(w, rest.height()));
        let code = Rect::from_min_max(pos2(list.right() + GAP, rest.top()), rest.max);

        let mut u = widgets::card(ui, &fx, top);
        widgets::path_field(&mut u, tr("Что проверить: модуль .bsl/.os, каталог, XML-выгрузка или проект EDT"), &mut self.check.path, Pick::Folder, tr("/путь/к/выгрузке"));
        if start {
            self.cfg.check_path = self.check.path.clone();
            self.check.start(&ctx);
        }

        let c = &mut self.check;
        let mut u = widgets::card(ui, &fx, list);
        if let Some(j) = c.job.as_mut() {
            if j.running() {
                let note = j.lines_from(j.line_count().saturating_sub(1)).pop().map(|l| l.text).unwrap_or_default();
                let title = trf("Проверка · {}", &[&proc::duration_text(j.elapsed())]);
                if widgets::progress_line(&mut u, id("check-p"), &title, &note, j.fraction()) {
                    j.cancel();
                }
                u.add_space(8.0);
            }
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
        u.horizontal(|ui| {
            kit::chip(ui, &trf("файлов {}", &[&rep.checked_files]), l.text2);
            kit::chip(ui, &trf("ошибок {}", &[&rep.errors]), if rep.errors > 0 { l.bad } else { l.ok });
            kit::chip(ui, &trf("предложений {}", &[&rep.warnings]), l.warn);
        });
        u.add_space(6.0);
        u.horizontal(|ui| {
            kit::search(ui, id("check-search"), &mut c.filter.text, tr("Файл, правило, текст"), 220.0);
            let rules = rep.by_rule();
            let label = if c.filter.rule.is_empty() { tr("Все правила").to_string() } else { c.filter.rule.clone() };
            egui::ComboBox::from_id_salt("check-rule").selected_text(label).width(180.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut c.filter.rule, String::new(), tr("Все правила"));
                for (r, n) in &rules {
                    ui.selectable_value(&mut c.filter.rule, r.clone(), format!("{r} · {n}"));
                }
            });
            kit::pill_toggle(ui, icons::CIRCLE_ALERT, tr("Только ошибки"), &mut c.filter.errors_only);
        });
        u.add_space(6.0);
        let visible = rep.visible(&c.filter);
        let input = rep.input.clone();
        let mut pick = None;
        let row_h = 44.0;
        egui::ScrollArea::vertical().id_salt("check-list").auto_shrink([false, false]).show_rows(&mut u, row_h, visible.len(), |ui, range| {
            for &i in &visible[range] {
                let f = &rep.findings[i];
                let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                let p = ui.painter();
                if c.selected == Some(i) {
                    p.rect_filled(rect, 8.0, l.selected());
                } else if r.hovered() {
                    p.rect_filled(rect, 8.0, onec_reader_ui::theme::alpha(l.text, 0.05));
                }
                let color = if f.is_error() { l.bad } else { l.warn };
                kit::icon(p, pos2(rect.left() + 14.0, rect.top() + 14.0), if f.is_error() { icons::CIRCLE_ALERT } else { icons::TRIANGLE_ALERT }, 14.0, color);
                let w = rect.width() - 40.0;
                kit::line(p, rect.left() + 30.0, rect.top() + 14.0, &f.issue.message, kit::sans(T_SMALL), l.text, w);
                let place = format!("{}:{} · {}", f.short_path(&input), f.issue.line, f.issue.rule);
                kit::line(p, rect.left() + 30.0, rect.top() + 32.0, &place, kit::sans(T_META), l.text3, w);
                if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    pick = Some(i);
                }
            }
        });
        if let Some(i) = pick {
            c.selected = Some(i);
            c.scroll_to = true;
            let path = rep.findings[i].path.clone();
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
        o.horizontal(|ui| {
            widgets::title(ui, &format!("{}:{}", f.short_path(&input), f.issue.line));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::EXTERNAL_LINK, tr("Открыть модуль в редакторе")).small().show(ui).clicked() {
                    widgets::open_path(std::path::Path::new(&f.path));
                }
            });
        });
        o.label(egui::RichText::new(format!("{} · {}", f.issue.rule, f.issue.message)).font(kit::sans(T_META)).color(if f.is_error() { l.bad } else { l.warn }));
        o.add_space(6.0);
        match c.source.as_ref().map(|(_, t)| t) {
            Some(Ok(text)) => {
                let scroll = std::mem::take(&mut c.scroll_to);
                egui::ScrollArea::both().id_salt(("check-src", &f.path)).auto_shrink([false, false]).show(&mut o, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, line) in text.lines().enumerate() {
                        let n = n as u32 + 1;
                        let hit = n == f.issue.line;
                        let r = ui.horizontal(|ui| {
                            ui.add_sized([44.0, 16.0], egui::Label::new(egui::RichText::new(n.to_string()).font(kit::mono(12.0)).color(l.text3)));
                            let t = egui::RichText::new(line.replace('\t', "    ")).font(kit::mono(12.0)).color(if hit { l.text } else { l.text2 });
                            ui.add(egui::Label::new(if hit { t.background_color(onec_reader_ui::theme::alpha(if f.is_error() { l.bad } else { l.warn }, 0.18)) } else { t }).extend());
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
