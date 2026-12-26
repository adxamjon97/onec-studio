//! «Kod tekshiruv»: the BSL check without Java (bsl-check, the rules of BSL Language Server) of a module, a folder,
//! an XML dump or an EDT project. A run is `1studio check PATH --report FILE` in a child process. The report
//! (as the approved mockup `reports/1Studio/st21/mockup.html`): three counters that filter (errors, warnings,
//! style and hints), three tabs of one filter (by rule — opened first, by module, the findings grouped by module
//! in pages of 200), filter chips with «Сбросить все», and the module on the right at the line of the finding,
//! F8 / Shift+F8 to the next / previous one. The report is read and the filter is run on other threads: a large
//! configuration gives 300 000+ findings, and the window stays at its frame rate.

use crate::app::Studio;
use crate::config::Config;
use crate::proc::{self, ChildJob};
use crate::report::{Filter, Group, PAGE, PAGE_SIZES, Page, Report, View, module_title};
use crate::widgets::{self, Pick, id};
use eframe::egui::{self, Color32, Rect, Sense, Stroke, StrokeKind, pos2, vec2};
use onec_reader_ui::editor::{Palette, highlight_at};
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::theme::{self, GAP, Look, T_META, T_SMALL, TOP};
use onec_reader_ui::{icons, kit};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, OnceLock};

/// Reports with more findings than this are filtered on another thread (12–60 ms on 300 000).
const SYNC_LIMIT: usize = 20_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tab {
    Rules,
    Modules,
    Findings,
}

pub struct Check {
    pub path: String,
    pub job: Option<ChildJob>,
    report_file: PathBuf,
    /// The report being read (on another thread) after a check.
    loading: Option<Receiver<Result<Report, String>>>,
    pub report: Option<Arc<Report>>,
    pub error: Option<String>,
    pub filter: Filter,
    /// The rows of the filter `view_for`; the filter being run on another thread is in `calc`.
    pub view: View,
    view_for: Option<Filter>,
    calc: Option<(Filter, Receiver<View>)>,
    pub tab: Tab,
    /// The page shown, from 0, and its size.
    pub page: usize,
    pub page_size: usize,
    /// Index into `Report::findings`.
    pub selected: Option<usize>,
    /// The module of the selected finding: path and text.
    source: Option<(String, Result<String, String>)>,
    /// Scroll the code (and the list) to the selected finding on the next frame.
    scroll_to: bool,
    scroll_list: bool,
    /// The searches of the rule and module tables.
    pub rule_query: String,
    pub module_query: String,
    rule_menu: bool,
    sub_menu: bool,
    size_menu: bool,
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
            loading: None,
            report: None,
            error: None,
            filter: Filter::default(),
            view: View::default(),
            view_for: None,
            calc: None,
            tab: Tab::Rules,
            page: 0,
            page_size: PAGE,
            selected: None,
            source: None,
            scroll_to: false,
            scroll_list: false,
            rule_query: String::new(),
            module_query: String::new(),
            rule_menu: false,
            sub_menu: false,
            size_menu: false,
            runs: 0,
            took: String::new(),
        }
    }

    pub fn busy(&mut self) -> bool {
        self.loading.is_some() || self.job.as_mut().is_some_and(ChildJob::running)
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

    /// A new report (or none): the filter, the rows, the selection and the page start over; the rules first.
    pub fn set_report(&mut self, report: Option<Report>) {
        self.report = report.map(Arc::new);
        self.filter = Filter::default();
        self.view_for = None;
        self.calc = None;
        self.view = View::default();
        self.tab = Tab::Rules;
        self.page = 0;
        self.selected = None;
        self.source = None;
    }

    /// Takes a finished filter run, and starts one when the filter changed (every frame; cheap when nothing did).
    /// Small reports are filtered at once; large ones on another thread, the old rows shown meanwhile.
    pub fn refresh(&mut self, ctx: &egui::Context) {
        if let Some((f, rx)) = &self.calc
            && let Ok(v) = rx.try_recv()
        {
            let f = f.clone();
            self.calc = None;
            self.take_view(f, v);
        }
        let Some(rep) = self.report.clone() else { return };
        let wanted = &self.filter;
        if self.view_for.as_ref() == Some(wanted) || self.calc.as_ref().is_some_and(|(f, _)| f == wanted) {
            return;
        }
        let f = wanted.clone();
        if rep.findings.len() <= SYNC_LIMIT {
            let v = rep.view(&f);
            self.calc = None;
            self.take_view(f, v);
            return;
        }
        let (tx, rx) = channel();
        let ctx = ctx.clone();
        let g = f.clone();
        std::thread::spawn(move || {
            let _ = tx.send(rep.view(&g));
            ctx.request_repaint();
        });
        // a run of an older filter is dropped with its receiver
        self.calc = Some((f, rx));
    }

    fn take_view(&mut self, f: Filter, v: View) {
        self.view = v;
        self.view_for = Some(f);
        self.page = match self.selected.and_then(|s| self.view.position(s)) {
            Some(pos) => pos / self.page_size.max(1),
            None => 0,
        };
        self.scroll_list = true;
    }

    /// Whether a filter run is going on.
    pub fn calculating(&self) -> bool {
        self.calc.is_some()
    }

    /// The page of the rows now shown.
    pub fn current_page(&self) -> Page {
        Page::of(self.view.rows.len(), self.page, self.page_size)
    }

    /// Chooses a finding: its page, its module read, the list and the code scrolled to it.
    pub fn select(&mut self, i: usize) {
        let Some(rep) = self.report.clone() else { return };
        self.selected = Some(i);
        if let Some(pos) = self.view.position(i) {
            self.page = pos / self.page_size.max(1);
        }
        self.scroll_to = true;
        self.scroll_list = true;
        let path = rep.path(&rep.findings[i]).to_string();
        if self.source.as_ref().is_none_or(|(p, _)| *p != path) {
            // a module is small: read at once
            let text = std::fs::read(&path).map(|b| String::from_utf8_lossy(&b).trim_start_matches('\u{feff}').to_string()).map_err(|e| e.to_string());
            self.source = Some((path, text));
        }
    }

    /// F8 / Shift+F8.
    pub fn step(&mut self, back: bool) {
        if let Some(i) = self.view.step(self.selected, back) {
            self.tab = Tab::Findings;
            self.select(i);
        }
    }
}

/// Rule names (Russian, of BSL Language Server) by key, once.
pub fn rule_names() -> &'static HashMap<String, String> {
    static NAMES: OnceLock<HashMap<String, String>> = OnceLock::new();
    NAMES.get_or_init(|| {
        let all: Vec<serde_json::Value> = serde_json::from_str(&onec_convert::api::rules_json("")).unwrap_or_default();
        all.into_iter()
            .filter_map(|r| Some((r["key"].as_str()?.to_string(), r["name"].as_str().unwrap_or_default().to_string())))
            .collect()
    })
}

/// The counter's name («Ошибки») and a row's («Ошибка»).
fn group_name(g: Group) -> &'static str {
    match g {
        Group::Error => tr("Ошибки"),
        Group::Warning => tr("Предупреждения"),
        Group::Style => tr("Стиль и подсказки"),
    }
}

fn group_one(g: Group) -> &'static str {
    match g {
        Group::Error => tr("Ошибка"),
        Group::Warning => tr("Предупреждение"),
        Group::Style => tr("Стиль"),
    }
}

/// Red, amber, blue: the colour is never alone, an icon and a word go with it.
fn group_color(l: &Look, g: Group) -> Color32 {
    match g {
        Group::Error => l.bad,
        Group::Warning => l.warn,
        Group::Style => {
            if l.mode == ui_kit::Mode::Light {
                Color32::from_rgb(0x1D, 0x63, 0xB8)
            } else {
                Color32::from_rgb(0x6C, 0xB6, 0xFF)
            }
        }
    }
}

fn group_icon(g: Group) -> char {
    match g {
        Group::Error => icons::CIRCLE_ALERT,
        Group::Warning => icons::TRIANGLE_ALERT,
        Group::Style => icons::INFO,
    }
}

/// The group's icon on a tinted circle.
fn group_badge(p: &egui::Painter, l: &Look, center: egui::Pos2, g: Group) {
    let c = group_color(l, g);
    p.circle_filled(center, 9.0, theme::alpha(c, 0.16));
    kit::icon(p, center, group_icon(g), 11.0, c);
}

/// A counter: badge, name, number; on (accent frame) when it filters. Returns true when clicked.
fn counter(ui: &mut egui::Ui, l: &Look, g: Group, n: usize, on: bool) -> bool {
    let name = ui.painter().layout_no_wrap(group_name(g).to_string(), kit::sans(T_SMALL), l.text);
    let num = ui.painter().layout_no_wrap(kit::num(n as u64), kit::medium(T_SMALL), l.text);
    let w = 12.0 + 18.0 + 8.0 + name.size().x + 8.0 + num.size().x + 12.0;
    let (rect, r) = ui.allocate_exact_size(vec2(w, 32.0), Sense::click());
    let m = kit::motion(ui, &r);
    let p = ui.painter();
    let radius = l.r_ctrl(32.0).min(10.0);
    if on {
        p.rect_filled(rect, radius, theme::alpha(l.accent, 0.16));
        p.rect_stroke(rect, radius, Stroke::new(1.0, l.accent), StrokeKind::Inside);
    } else {
        p.rect_filled(rect, radius, theme::alpha(l.text, 0.03 + 0.04 * m.hover));
        p.rect_stroke(rect, radius, Stroke::new(1.0, l.hair), StrokeKind::Inside);
    }
    group_badge(p, l, pos2(rect.left() + 12.0 + 9.0, rect.center().y), g);
    let x = rect.left() + 12.0 + 18.0 + 8.0;
    let y = (rect.center().y - name.size().y / 2.0).round();
    let nw = name.size().x;
    p.galley(pos2(x, y), name, l.text);
    p.galley(pos2(x + nw + 8.0, y), num, l.text);
    kit::focus_ring(p, rect, radius, l, m.focus);
    let tip = if on { tr("Щелчок — показать все") } else { tr("Щелчок — только эти") };
    r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked()
}

/// A tab: the name and a count; the chosen one is underlined in the accent.
fn tab(ui: &mut egui::Ui, l: &Look, name: &str, n: usize, on: bool) -> bool {
    let g = ui.painter().layout_no_wrap(name.to_string(), if on { kit::medium(T_SMALL) } else { kit::sans(T_SMALL) }, l.text);
    let c = ui.painter().layout_no_wrap(kit::num(n as u64), kit::sans(T_SMALL), l.text3);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 6.0 + c.size().x + 24.0, 36.0), Sense::click());
    let m = kit::motion(ui, &r);
    let p = ui.painter();
    let y = (rect.center().y - g.size().y / 2.0).round();
    let gw = g.size().x;
    p.galley(pos2(rect.left() + 12.0, y), g, if on { l.text } else { theme::mix(l.text2, l.text, m.hover) });
    p.galley(pos2(rect.left() + 12.0 + gw + 6.0, y), c, l.text3);
    if on {
        p.rect_filled(Rect::from_min_max(pos2(rect.left() + 4.0, rect.bottom() - 2.0), pos2(rect.right() - 4.0, rect.bottom())), 1.0, l.accent);
    }
    kit::focus_ring(p, rect, 6.0, l, m.focus);
    r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked()
}

/// A filter chip: text and «×»; returns true when «×» (or the chip) was clicked.
fn filter_chip(ui: &mut egui::Ui, l: &Look, text: &str) -> bool {
    let g = ui.painter().layout_no_wrap(text.to_string(), kit::sans(T_SMALL), l.text);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 12.0 + 6.0 + 20.0 + 4.0, 28.0), Sense::click());
    let m = kit::motion(ui, &r);
    let p = ui.painter();
    p.rect_filled(rect, 14.0, theme::alpha(l.accent, 0.16 + 0.06 * m.hover));
    p.galley(pos2(rect.left() + 12.0, (rect.center().y - g.size().y / 2.0).round()), g, l.text);
    kit::icon(p, pos2(rect.right() - 14.0, rect.center().y), icons::X, 12.0, l.text2);
    kit::focus_ring(p, rect, 14.0, l, m.focus);
    r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tr("Убрать этот фильтр")).clicked()
}

/// An underlined link-like button in the accent.
fn link(ui: &mut egui::Ui, l: &Look, text: &str) -> egui::Response {
    let r = ui.add(egui::Label::new(egui::RichText::new(text).font(kit::sans(T_SMALL)).color(l.accent).underline()).sense(Sense::click()));
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// A select-like button: «Правило: все ▾».
fn select_btn(ui: &mut egui::Ui, l: &Look, text: &str, max_w: f32) -> egui::Response {
    let g = kit::elided(ui.painter(), text, kit::sans(T_SMALL), l.text, max_w - 40.0);
    let (rect, r) = ui.allocate_exact_size(vec2(g.size().x + 40.0, 32.0), Sense::click());
    let m = kit::motion(ui, &r);
    let p = ui.painter();
    let radius = l.r_ctrl(32.0).min(10.0);
    p.rect_filled(rect, radius, theme::alpha(l.text, 0.03 + 0.04 * m.hover));
    p.rect_stroke(rect, radius, Stroke::new(1.0, l.hair), StrokeKind::Inside);
    p.galley(pos2(rect.left() + 12.0, (rect.center().y - g.size().y / 2.0).round()), g, l.text);
    kit::icon(p, pos2(rect.right() - 16.0, rect.center().y), icons::CHEVRON_DOWN, 13.0, l.text2);
    kit::focus_ring(p, rect, radius, l, m.focus);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// One line of a list: an item of the findings tab.
enum Item {
    Module(u32),
    Finding(usize),
}

impl Studio {
    pub fn poll_check(&mut self, ctx: &egui::Context) {
        let c = &mut self.check;
        if let Some(rx) = &c.loading {
            match rx.try_recv() {
                Ok(Ok(r)) => {
                    c.loading = None;
                    let t = r.totals();
                    let text = trf("файлов {} · ошибок {} · предупреждений {} · стиль {} · {}", &[&r.checked_files, &kit::num(t[0] as u64), &kit::num(t[1] as u64), &kit::num(t[2] as u64), &c.took]);
                    c.set_report(Some(r));
                    self.toast_ok(ctx, tr("Проверка закончена"), text);
                }
                Ok(Err(e)) => {
                    c.loading = None;
                    c.error = Some(e.clone());
                    self.toast_bad(ctx, tr("Проверка не удалась"), e);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => c.loading = None,
            }
            return;
        }
        let Some(j) = c.job.as_mut() else { return };
        let Some(code) = j.end_once() else { return };
        c.took = proc::duration_text(j.elapsed());
        let last = j.lines_from(0).into_iter().rev().find(|l| !l.text.trim().is_empty()).map(|l| l.text).unwrap_or_default();
        // the report (165 MB on a large configuration) is read on another thread
        let (tx, rx) = channel();
        let file = c.report_file.clone();
        let ctx2 = ctx.clone();
        std::thread::spawn(move || {
            let r = std::fs::read_to_string(&file).map_err(|e| e.to_string()).and_then(|t| Report::parse(&t));
            let r = match r {
                Ok(r) => {
                    let _ = std::fs::remove_file(&file);
                    Ok(r)
                }
                Err(e) if code == 0 => Err(e),
                Err(_) => Err(trf("код {}: {}", &[&code, &last])),
            };
            let _ = tx.send(r);
            ctx2.request_repaint();
        });
        c.loading = Some(rx);
    }

    pub fn show_check(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let palette = Palette::of(&self.reader.settings, &l);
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
        let code_w = (rest.width() * 0.34).clamp(340.0, 560.0);
        let list = Rect::from_min_max(rest.min, pos2(rest.right() - code_w - GAP, rest.bottom()));
        let code = Rect::from_min_max(pos2(list.right() + GAP, rest.top()), rest.max);

        let mut u = widgets::card(ui, &fx, top);
        widgets::path_field(&mut u, tr("Что проверить: модуль .bsl/.os, каталог, XML-выгрузка или проект EDT"), &mut self.check.path, Pick::Folder, tr("/путь/к/выгрузке"));
        if start {
            self.cfg.check_path = self.check.path.clone();
            self.check.start(&ctx);
        }

        // F8 / Shift+F8: the next / previous finding, wherever the focus is
        if self.check.report.is_some() {
            let (next, prev) = ctx.input_mut(|i| (i.consume_key(egui::Modifiers::NONE, egui::Key::F8), i.consume_key(egui::Modifiers::SHIFT, egui::Key::F8)));
            if next || prev {
                self.check.step(prev);
            }
        }
        self.check.refresh(&ctx);
        let mut export = false;
        let c = &mut self.check;
        let mut u = widgets::card(ui, &fx, list);
        if let Some(j) = c.job.as_mut()
            && j.running()
        {
            let note = j.lines_from(j.line_count().saturating_sub(1)).pop().map(|l| l.text).unwrap_or_default();
            let title = trf("Проверка · {}", &[&proc::duration_text(j.elapsed())]);
            if widgets::progress_line(&mut u, id("check-p"), &title, &note, j.fraction()) {
                j.cancel();
            }
            u.add_space(8.0);
        }
        if c.loading.is_some() {
            widgets::progress_line(&mut u, id("check-load"), tr("Читаю отчёт…"), "", None);
            u.add_space(8.0);
        }
        if let Some(e) = &c.error {
            u.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
        }
        let Some(rep) = c.report.clone() else {
            if c.job.is_none() && c.loading.is_none() {
                widgets::empty(&mut u, list, icons::SHIELD_CHECK, tr("Выберите, что проверить"), tr("Замечания появятся здесь; щелчок — строка модуля"));
            }
            let mut o = widgets::card(ui, &fx, code);
            widgets::empty(&mut o, code, icons::FILE_TEXT, tr("Текст модуля"), "");
            return;
        };

        // the counters: each filters; under them, on the right, the total
        u.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(8.0, 8.0);
            for g in Group::ALL {
                if counter(ui, &l, g, c.view.counts[g as usize], c.filter.on(g)) {
                    c.filter.toggle(g);
                }
            }
        });
        u.add_space(4.0);
        u.horizontal(|ui| ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let mut t = trf("всего замечаний: {}", &[&kit::num(rep.findings.len() as u64)]);
            if !c.took.is_empty() {
                t = format!("{t} · {}", trf("проверено за {}", &[&c.took]));
            }
            ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.text2));
            if c.calculating() {
                ui.add(egui::Spinner::new().size(12.0).color(l.text3));
            }
        }));
        u.add_space(4.0);

        // the tabs
        let tabs_top = u.cursor().top();
        u.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (t, name, n) in [
                (Tab::Rules, tr("По правилам"), c.view.by_rule.len()),
                (Tab::Modules, tr("По модулям"), c.view.by_module.len()),
                (Tab::Findings, tr("Замечания"), c.view.rows.len()),
            ] {
                if tab(ui, &l, name, n, c.tab == t) {
                    c.tab = t;
                }
            }
        });
        let _ = tabs_top;
        kit::hairline(u.painter(), u.max_rect().x_range(), u.cursor().top(), &l);
        u.add_space(8.0);

        match c.tab {
            Tab::Rules => export = rules_tab(&mut u, &l, c, &rep),
            Tab::Modules => modules_tab(&mut u, &l, c, &rep),
            Tab::Findings => findings_tab(&mut u, &l, &fx, c, &rep),
        }

        if export {
            self.export_rules(&ctx);
        }

        // the module at the line of the finding
        let c = &mut self.check;
        let mut o = widgets::card(ui, &fx, code);
        let Some(i) = c.selected else {
            widgets::empty(&mut o, code, icons::FILE_TEXT, tr("Выберите замечание"), tr("Здесь откроется модуль на строке замечания; F8 — следующее"));
            return;
        };
        let f = rep.findings[i].clone();
        let short = rep.short_path(&f).to_string();
        let full = rep.path(&f).to_string();
        let color = group_color(&l, f.group);
        o.add(egui::Label::new(egui::RichText::new(module_title(&short)).font(kit::medium(T_SMALL)).color(l.text)).truncate());
        o.add(egui::Label::new(egui::RichText::new(format!("{short} · {}", trf("строка {}", &[&f.issue.line]))).font(kit::sans(T_META)).color(l.text3)).wrap());
        o.add_space(8.0);
        // the finding: a tinted box with its rule, message and the two actions
        let mut open = false;
        let mut next = false;
        let box_w = o.available_width() - 24.0;
        egui::Frame::NONE.fill(theme::alpha(color, 0.12)).corner_radius(10.0).inner_margin(12.0).show(&mut o, |ui| {
            ui.set_width(box_w);
            ui.set_max_width(box_w);
            ui.horizontal_top(|ui| {
                let (r, _) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::hover());
                group_badge(ui.painter(), &l, r.center(), f.group);
                ui.vertical(|ui| {
                    let mut job = egui::text::LayoutJob::default();
                    job.append(rep.rule(&f), 0.0, egui::TextFormat { font_id: kit::medium(T_SMALL), color: l.text, ..Default::default() });
                    job.append(&format!(" — {}", f.issue.message), 0.0, egui::TextFormat { font_id: kit::sans(T_SMALL), color: l.text, ..Default::default() });
                    ui.add(egui::Label::new(job).wrap());
                    ui.add_space(4.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        open = link(ui, &l, &format!("{} ↗", tr("Открыть в редакторе"))).on_hover_text(tr("Открыть модуль в редакторе системы")).clicked();
                        ui.label(egui::RichText::new("·").font(kit::sans(T_META)).color(l.text3));
                        next = link(ui, &l, tr("Следующее замечание")).on_hover_text(tr("F8; предыдущее — Shift+F8")).clicked();
                        kit::keycap(ui, "F8");
                    });
                });
            });
        });
        if open {
            widgets::open_path(std::path::Path::new(&full));
        }
        if next {
            c.step(false);
        }
        o.add_space(8.0);
        match c.source.as_ref().map(|(_, t)| t) {
            Some(Ok(text)) => {
                let font = kit::mono(12.0);
                let row_h = 17.0;
                let lines: Vec<&str> = text.lines().collect();
                let mut area = egui::ScrollArea::both().id_salt(("check-src", &full)).auto_shrink([false, false]);
                if std::mem::take(&mut c.scroll_to) {
                    let h = o.available_height();
                    area = area.vertical_scroll_offset(((f.issue.line as f32 - 1.0) * row_h - h / 2.0).max(0.0));
                }
                o.spacing_mut().item_spacing.y = 0.0;
                area.show_rows(&mut o, row_h, lines.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for n in range {
                        let hit = n as u32 + 1 == f.issue.line;
                        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(600.0), row_h), Sense::hover());
                        let p = ui.painter();
                        if hit {
                            p.rect_filled(r, 0.0, theme::alpha(color, 0.18));
                        }
                        kit::line_right(p, r.left() + 36.0, r.center().y, &(n + 1).to_string(), font.clone(), if hit { l.text } else { l.text3 });
                        let job = highlight_at(&lines[n].replace('\t', "    "), &palette, &font, 0);
                        let g = ui.fonts_mut(|fo| fo.layout_job(job));
                        ui.painter().galley(pos2(r.left() + 48.0, r.top() + 1.0), g, l.text);
                    }
                });
            }
            Some(Err(e)) => widgets::note(&mut o, e),
            None => {}
        }
    }

    /// «Выгрузить в JSON»: the rule table of the current filter into a file the user picks.
    fn export_rules(&mut self, ctx: &egui::Context) {
        let Some(rep) = self.check.report.clone() else { return };
        let Some(file) = rfd::FileDialog::new().add_filter("JSON", &["json"]).set_file_name("check-rules.json").save_file() else { return };
        match std::fs::write(&file, rep.rules_json(&self.check.view, rule_names())) {
            Ok(()) => self.toast_ok(ctx, tr("Таблица правил сохранена"), file.display().to_string()),
            Err(e) => self.toast_bad(ctx, tr("Не удалось сохранить"), e.to_string()),
        }
    }
}

/// «По правилам»: rule, group, findings, share, modules; a click shows the rule's findings. Returns true for
/// «Выгрузить в JSON».
fn rules_tab(u: &mut egui::Ui, l: &Look, c: &mut Check, rep: &Report) -> bool {
    let names = rule_names();
    u.horizontal(|ui| {
        kit::search(ui, id("check-rule-q"), &mut c.rule_query, tr("Правило или описание"), 240.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(tr("Щелчок по правилу — его замечания")).font(kit::sans(T_META)).color(l.text3));
        });
    });
    u.add_space(8.0);
    let q = c.rule_query.to_lowercase();
    let rows: Vec<&crate::report::RuleRow> = c
        .view
        .by_rule
        .iter()
        .filter(|r| {
            let key = &rep.rules[r.rule as usize];
            q.is_empty() || key.to_lowercase().contains(&q) || names.get(key).is_some_and(|n| n.to_lowercase().contains(&q))
        })
        .collect();
    let total = c.view.by_rule.iter().map(|r| r.findings).sum::<usize>().max(1);
    let w = u.available_width();
    let (c_sev, c_n, c_bar, c_mod) = (150.0, 96.0, 150.0, 80.0);
    let c_rule = (w - c_sev - c_n - c_bar - c_mod - 24.0).max(120.0);
    let x_sev = c_rule;
    let x_n = x_sev + c_sev + c_n;
    let x_bar = x_n + 16.0;
    let head = u.allocate_exact_size(vec2(w, 28.0), Sense::hover()).0;
    {
        let p = u.painter();
        let (x, y, f) = (head.left(), head.center().y, kit::medium(T_META));
        kit::line(p, x, y, tr("Правило"), f.clone(), l.text2, c_rule);
        kit::line(p, x + x_sev, y, tr("Важность"), f.clone(), l.text2, c_sev);
        kit::line_right(p, x + x_n, y, tr("Замечаний"), f.clone(), l.text2);
        kit::line(p, x + x_bar, y, tr("Доля"), f.clone(), l.text2, c_bar);
        kit::line_right(p, head.right() - 16.0, y, tr("Модулей"), f, l.text2);
        kit::hairline(p, head.x_range(), head.bottom() - 0.5, l);
    }
    let row_h = 36.0;
    let mut pick = None;
    let list_h = (u.available_height() - 48.0).max(60.0);
    egui::ScrollArea::vertical().id_salt("check-rules").max_height(list_h).auto_shrink([false, false]).show_rows(u, row_h, rows.len(), |ui, range| {
        for r in &rows[range] {
            let key = &rep.rules[r.rule as usize];
            let g = rep.rule_group[r.rule as usize];
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            let p = ui.painter();
            if c.filter.rule == Some(r.rule) {
                p.rect_filled(rect, 8.0, l.selected());
            } else if resp.hovered() {
                p.rect_filled(rect, 8.0, theme::alpha(l.text, 0.05));
            }
            let (x, y) = (rect.left(), rect.center().y);
            kit::line(p, x + 4.0, y, key, kit::medium(T_SMALL), l.text, c_rule - 12.0);
            group_badge(p, l, pos2(x + x_sev + 9.0, rect.center().y), g);
            kit::line(p, x + x_sev + 24.0, y, group_one(g), kit::sans(T_SMALL), l.text2, c_sev - 24.0);
            kit::line_right(p, x + x_n, y, &kit::num(r.findings as u64), kit::mono(T_SMALL), l.text);
            let share = r.findings as f32 / total as f32;
            let bar = Rect::from_min_size(pos2(x + x_bar, rect.center().y - 3.0), vec2(80.0, 6.0));
            p.rect_filled(bar, 3.0, theme::alpha(l.text, 0.08));
            p.rect_filled(Rect::from_min_size(bar.min, vec2((80.0 * share).max(2.0), 6.0)), 3.0, l.accent);
            kit::line(p, bar.right() + 8.0, y, &format!("{:.1} %", share * 100.0).replace('.', ","), kit::sans(T_META), l.text3, 60.0);
            kit::line_right(p, rect.right() - 16.0, y, &kit::num(r.modules as u64), kit::mono(T_SMALL), l.text);
            kit::hairline(p, rect.x_range(), rect.bottom() - 0.5, l);
            let tip = names.get(key).filter(|n| !n.is_empty()).cloned().unwrap_or_else(|| key.clone());
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                pick = Some(r.rule);
            }
        }
    });
    if let Some(r) = pick {
        c.filter.rule = Some(r);
        c.tab = Tab::Findings;
    }
    u.add_space(8.0);
    let mut export = false;
    u.horizontal(|ui| {
        let t = trf("правил: {} · по числу замечаний", &[&kit::num(rows.len() as u64)]);
        ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.text2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            export = kit::btn(tr("Выгрузить в JSON")).icon(icons::DOWNLOAD).small().show(ui).clicked();
        });
    });
    export
}

/// «По модулям»: module, errors, warnings, style, all; a click shows the module's findings.
fn modules_tab(u: &mut egui::Ui, l: &Look, c: &mut Check, rep: &Report) {
    u.horizontal(|ui| {
        kit::search(ui, id("check-mod-q"), &mut c.module_query, tr("Модуль"), 240.0);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(tr("Щелчок по модулю — его замечания")).font(kit::sans(T_META)).color(l.text3));
        });
    });
    u.add_space(8.0);
    let q = c.module_query.to_lowercase();
    let rows: Vec<&crate::report::ModuleRow> = c
        .view
        .by_module
        .iter()
        .filter(|m| q.is_empty() || rep.short(m.file).to_lowercase().contains(&q) || module_title(rep.short(m.file)).to_lowercase().contains(&q))
        .collect();
    let w = u.available_width();
    let col = 124.0;
    let c_mod = (w - col * 3.0 - 80.0).max(160.0);
    let head = u.allocate_exact_size(vec2(w, 28.0), Sense::hover()).0;
    {
        let p = u.painter();
        let (x, y, f) = (head.left(), head.center().y, kit::medium(T_META));
        kit::line(p, x, y, tr("Модуль"), f.clone(), l.text2, c_mod);
        for k in 0..3 {
            kit::line_right(p, x + c_mod + col * (k as f32 + 1.0), y, [tr("Ошибки"), tr("Предупреждения"), tr("Стиль")][k], f.clone(), l.text2);
        }
        kit::line_right(p, head.right() - 16.0, y, tr("Всего"), f, l.text2);
        kit::hairline(p, head.x_range(), head.bottom() - 0.5, l);
    }
    let row_h = 44.0;
    let mut pick = None;
    let list_h = (u.available_height() - 40.0).max(60.0);
    egui::ScrollArea::vertical().id_salt("check-mods").max_height(list_h).auto_shrink([false, false]).show_rows(u, row_h, rows.len(), |ui, range| {
        for m in &rows[range] {
            let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
            let p = ui.painter();
            if c.filter.module == Some(m.file) {
                p.rect_filled(rect, 8.0, l.selected());
            } else if resp.hovered() {
                p.rect_filled(rect, 8.0, theme::alpha(l.text, 0.05));
            }
            let x = rect.left();
            let short = rep.short(m.file);
            kit::line(p, x + 4.0, rect.top() + 15.0, &module_title(short), kit::medium(T_SMALL), l.text, c_mod - 16.0);
            kit::line(p, x + 4.0, rect.top() + 31.0, short, kit::sans(T_META), l.text3, c_mod - 16.0);
            let y = rect.center().y;
            for (k, g) in Group::ALL.iter().enumerate() {
                let n = m.by_group[*g as usize];
                let color = if n > 0 { group_color(l, *g) } else { l.text3 };
                kit::line_right(p, x + c_mod + col * (k as f32 + 1.0), y, &kit::num(n as u64), kit::mono(T_SMALL), color);
            }
            kit::line_right(p, rect.right() - 16.0, y, &kit::num(m.total() as u64), kit::mono(T_SMALL), l.text);
            kit::hairline(p, rect.x_range(), rect.bottom() - 0.5, l);
            if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                pick = Some(m.file);
            }
        }
    });
    if let Some(f) = pick {
        c.filter.module = Some(f);
        c.tab = Tab::Findings;
    }
    u.add_space(8.0);
    u.label(egui::RichText::new(trf("модулей: {} · по числу замечаний", &[&kit::num(rows.len() as u64)])).font(kit::sans(T_META)).color(l.text2));
}

/// «Замечания»: the search, the rule select, the filter chips, the findings of the page grouped by module, and
/// the pages.
fn findings_tab(u: &mut egui::Ui, l: &Look, fx: &onec_reader_ui::fx::Fx, c: &mut Check, rep: &Report) {
    let ctx = u.ctx().clone();
    let mut rule_anchor = Rect::NOTHING;
    let mut sub_anchor = Rect::NOTHING;
    u.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        kit::search(ui, id("check-search"), &mut c.filter.text, tr("Файл, правило, текст"), 240.0);
        ui.add_space(8.0);
        let rule = c.filter.rule.map(|r| rep.rules[r as usize].as_str()).unwrap_or(tr("все"));
        let r = select_btn(ui, l, &format!("{}: {rule}", tr("Правило")), 320.0);
        rule_anchor = r.rect;
        if r.clicked() {
            c.rule_menu = !c.rule_menu;
        }
        // the subsystems of the configuration (a report of a module or a plain folder has none)
        if !rep.subsystems.is_empty() {
            let sub = c.filter.subsystem.map(|s| rep.subsystem_name(s).0).unwrap_or(tr("все"));
            let r = select_btn(ui, l, &format!("{}: {sub}", tr("Подсистема")), 280.0);
            sub_anchor = r.rect;
            if r.clicked() {
                c.sub_menu = !c.sub_menu;
            }
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let t = trf("замечаний: {} · модулей: {}", &[&kit::num(c.view.rows.len() as u64), &kit::num(c.view.modules as u64)]);
            ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.text2));
        });
    });
    // the rule menu: «all» and the rules of the current filter, most findings first
    let mut chosen: Option<Option<u32>> = None;
    let by_rule = c.view.by_rule.clone();
    kit::popover(&ctx, fx, id("check-rule-menu"), &mut c.rule_menu, rule_anchor, false, 360.0, |ui| {
        let mut done = false;
        if kit::menu_item(ui, None, tr("Все правила"), Some(c.filter.rule.is_none())).clicked() {
            chosen = Some(None);
            done = true;
        }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for r in &by_rule {
                let text = format!("{}  ·  {}", rep.rules[r.rule as usize], kit::num(r.findings as u64));
                if kit::menu_item(ui, None, &text, Some(c.filter.rule == Some(r.rule))).clicked() {
                    chosen = Some(Some(r.rule));
                    done = true;
                }
            }
        });
        done
    });
    if let Some(r) = chosen {
        c.filter.rule = r;
    }
    // the subsystem menu: «all» and the tree of subsystems; one takes the subsystems under it too
    let mut chosen: Option<Option<u32>> = None;
    kit::popover(&ctx, fx, id("check-sub-menu"), &mut c.sub_menu, sub_anchor, false, 320.0, |ui| {
        let mut done = false;
        if kit::menu_item(ui, None, tr("Все подсистемы"), Some(c.filter.subsystem.is_none())).clicked() {
            chosen = Some(None);
            done = true;
        }
        egui::ScrollArea::vertical().max_height(360.0).show(ui, |ui| {
            for s in 0..rep.subsystems.len() as u32 {
                let (name, depth) = rep.subsystem_name(s);
                let text = format!("{}{name}", "    ".repeat(depth));
                if kit::menu_item(ui, None, &text, Some(c.filter.subsystem == Some(s))).clicked() {
                    chosen = Some(Some(s));
                    done = true;
                }
            }
        });
        done
    });
    if let Some(s) = chosen {
        c.filter.subsystem = s;
    }
    u.add_space(8.0);

    // the chips of the filter
    if c.filter.is_set() {
        u.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(egui::RichText::new(tr("Фильтры:")).font(kit::sans(T_META)).color(l.text3));
            for g in Group::ALL {
                if c.filter.on(g) && filter_chip(ui, l, group_name(g)) {
                    c.filter.toggle(g);
                }
            }
            if let Some(r) = c.filter.rule
                && filter_chip(ui, l, &rep.rules[r as usize])
            {
                c.filter.rule = None;
            }
            if let Some(m) = c.filter.module
                && filter_chip(ui, l, &module_title(rep.short(m)))
            {
                c.filter.module = None;
            }
            if let Some(s) = c.filter.subsystem
                && filter_chip(ui, l, &format!("{}: {}", tr("Подсистема"), rep.subsystems.get(s as usize).map_or("", String::as_str)))
            {
                c.filter.subsystem = None;
            }
            if !c.filter.text.trim().is_empty() && filter_chip(ui, l, &format!("«{}»", c.filter.text.trim())) {
                c.filter.text.clear();
            }
            if link(ui, l, tr("Сбросить все")).clicked() {
                c.filter = Filter::default();
            }
        });
        u.add_space(8.0);
    }

    // the page: a module line before its first finding (and at the top of the page)
    let page = c.current_page();
    let mut items = Vec::with_capacity(page.to - page.from + 64);
    let mut last = u32::MAX;
    for &i in &c.view.rows[page.from..page.to] {
        let f = &rep.findings[i as usize];
        if f.file != last {
            items.push(Item::Module(f.file));
            last = f.file;
        }
        items.push(Item::Finding(i as usize));
    }
    if items.is_empty() {
        let r = Rect::from_min_size(u.cursor().min, vec2(u.available_width(), (u.available_height() - 48.0).max(80.0)));
        widgets::empty(u, r, icons::FILTER, tr("Нет замечаний по фильтру"), tr("Измените поиск или сбросьте фильтры"));
        u.allocate_exact_size(r.size(), Sense::hover());
    }
    let mut pick = None;
    let list_h = (u.available_height() - 48.0).max(60.0);
    let scroll_list = std::mem::take(&mut c.scroll_list);
    if !items.is_empty() {
        egui::ScrollArea::vertical().id_salt(("check-list", page.number, c.page_size)).max_height(list_h).auto_shrink([false, false]).show(u, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for it in &items {
                match *it {
                    Item::Module(file) => {
                        let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), Sense::hover());
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let p = ui.painter();
                        p.rect_filled(rect, 0.0, theme::alpha(l.text, 0.035));
                        kit::icon(p, pos2(rect.left() + 12.0, rect.center().y), icons::CHEVRON_DOWN, 12.0, l.text2);
                        let n = trf("замечаний: {}", &[&kit::num(c.view.per_file[file as usize] as u64)]);
                        let nw = kit::line_right(p, rect.right() - 12.0, rect.center().y, &n, kit::sans(T_META), l.text3);
                        kit::line(p, rect.left() + 24.0, rect.center().y, &module_title(rep.short(file)), kit::medium(T_SMALL), l.text, rect.width() - 48.0 - nw);
                    }
                    Item::Finding(i) => {
                        let f = &rep.findings[i];
                        let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 44.0), Sense::click());
                        let sel = c.selected == Some(i);
                        if sel && scroll_list {
                            ui.scroll_to_rect(rect, Some(egui::Align::Center));
                        }
                        if !ui.is_rect_visible(rect) {
                            continue;
                        }
                        let p = ui.painter();
                        if sel {
                            p.rect_filled(rect, 0.0, l.selected());
                            p.rect_filled(Rect::from_min_size(rect.min, vec2(3.0, rect.height())), 0.0, l.accent);
                        } else if resp.hovered() {
                            p.rect_filled(rect, 0.0, theme::alpha(l.text, 0.05));
                        }
                        group_badge(p, l, pos2(rect.left() + 34.0, rect.center().y), f.group);
                        let ln = trf("строка {}", &[&f.issue.line]);
                        let lw = kit::line_right(p, rect.right() - 12.0, rect.center().y, &ln, kit::sans(T_META), l.text3);
                        let tw = rect.width() - 56.0 - lw - 24.0;
                        kit::line(p, rect.left() + 52.0, rect.top() + 15.0, &f.issue.message, kit::sans(T_SMALL), l.text, tw);
                        kit::line(p, rect.left() + 52.0, rect.top() + 31.0, rep.rule(f), kit::sans(T_META), l.text3, tw);
                        kit::hairline(p, rect.x_range(), rect.bottom() - 0.5, l);
                        let tip = format!("{} · {}\n{}", group_one(f.group), rep.rule(f), f.issue.message);
                        if resp.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(tip).clicked() {
                            pick = Some(i);
                        }
                    }
                }
            }
        });
    }
    if let Some(i) = pick {
        c.select(i);
        c.scroll_list = false;
    }

    // the pages: «Показаны N–M из K», ‹ 1 2 [3] 4 … 63 ›, the page size
    u.add_space(8.0);
    let (from, to) = page.shown();
    let mut size_anchor = Rect::NOTHING;
    u.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let shown = if to == 0 {
            tr("Нет замечаний").to_string()
        } else {
            trf("Показаны {}–{} из {}", &[&kit::num(from as u64), &kit::num(to as u64), &kit::num(c.view.rows.len() as u64)])
        };
        ui.label(egui::RichText::new(shown).font(kit::sans(T_META)).color(l.text2));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let r = select_btn(ui, l, &trf("на странице: {}", &[&c.page_size]), 180.0);
            size_anchor = r.rect;
            if r.clicked() {
                c.size_menu = !c.size_menu;
            }
            ui.add_space(8.0);
            // right to left: forward first
            if kit::icon_btn(icons::CHEVRON_RIGHT, tr("Следующая страница")).small().enabled(page.number + 1 < page.count).show(ui).clicked() {
                c.page = page.next();
            }
            for b in page.buttons().into_iter().rev() {
                match b {
                    Some(n) => {
                        if kit::btn(&(n + 1).to_string()).small().on(n == page.number).show(ui).clicked() {
                            c.page = n;
                        }
                    }
                    None => {
                        ui.label(egui::RichText::new("…").font(kit::sans(T_SMALL)).color(l.text3));
                    }
                }
            }
            if kit::icon_btn(icons::CHEVRON_LEFT, tr("Предыдущая страница")).small().enabled(page.number > 0).show(ui).clicked() {
                c.page = page.prev();
            }
        });
    });
    let mut size = None;
    kit::popover(&ctx, fx, id("check-size-menu"), &mut c.size_menu, size_anchor, true, 180.0, |ui| {
        for n in PAGE_SIZES {
            if kit::menu_item(ui, None, &trf("на странице: {}", &[&n]), Some(c.page_size == n)).clicked() {
                size = Some(n);
                return true;
            }
        }
        false
    });
    if let Some(n) = size {
        // keep the first row of the page in sight
        c.page = page.from / n;
        c.page_size = n;
    }
}
