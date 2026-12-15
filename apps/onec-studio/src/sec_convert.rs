//! «Konvertatsiya» (1C_Converter): cf/cfe/epf/erf ↔ XML ↔ EDT project without the 1C platform, plus unpacking
//! and packing a container. A run is `1C_Studio convert <direction> SRC DST …` in a child process (as the Qt window
//! of 1C_Converter did): its lines come in as printed, the percent of its progress lines moves the bar,
//! «Остановить» kills it.

use onec_reader_ui::i18n::{tr, trf};
use crate::app::Studio;
use crate::config::Config;
use crate::proc::{self, ChildJob};
use crate::widgets::{self, Pick, id};
use eframe::egui::{self, Rect, pos2, vec2};
use onec_reader_ui::theme::{GAP, T_META, T_SMALL, TOP};
use onec_reader_ui::{icons, kit};
use serde::Deserialize;

/// One direction of the converter (from `onec_convert::api::conversions_json`), or unpack / pack.
#[derive(Clone, Debug, Deserialize, PartialEq)]
pub struct Conversion {
    pub name: String,
    pub about: String,
    pub ready: bool,
    pub from: String,
    pub to: String,
}

/// The directions of the converter, then unpack and pack.
pub fn conversions() -> Vec<Conversion> {
    let mut v: Vec<Conversion> = serde_json::from_str(&onec_convert::api::conversions_json()).unwrap_or_default();
    v.push(Conversion { name: "unpack".into(), about: tr("Распаковать контейнер cf/cfe/epf/erf в каталог").into(), ready: true, from: "bin".into(), to: "dir".into() });
    v.push(Conversion { name: "pack".into(), about: tr("Собрать распакованный каталог обратно в контейнер").into(), ready: true, from: "dir".into(), to: "bin".into() });
    v
}

/// The formats a conversion starts from, in the order of the picker.
pub const FORMATS: &[&str] = &["cf", "cfe", "epf", "erf", "xml", "edt", "bin", "dir"];

/// The big label of a format card: `CF`, `XML`, `EDT`…
pub fn format_tag(kind: &str) -> &'static str {
    match kind {
        "cf" => "CF",
        "cfe" => "CFE",
        "epf" => "EPF",
        "erf" => "ERF",
        "xml" => "XML",
        "edt" => "EDT",
        "bin" => "BIN",
        "dir" => "DIR",
        _ => "?",
    }
}

/// What a format is, in words of the window.
pub fn format_name(kind: &str) -> &'static str {
    match kind {
        "cf" => tr("Конфигурация"),
        "cfe" => tr("Расширение"),
        "epf" => tr("Обработка"),
        "erf" => tr("Отчёт"),
        "xml" => tr("Выгрузка XML"),
        "edt" => tr("Проект EDT"),
        "bin" => tr("Контейнер"),
        "dir" => tr("Распакованный"),
        _ => "",
    }
}

/// The formats there is a conversion from, in the order of [`FORMATS`].
pub fn sources(list: &[Conversion]) -> Vec<&'static str> {
    FORMATS.iter().copied().filter(|f| list.iter().any(|c| c.from == *f)).collect()
}

/// The conversions from a format: (index in the list, target format, ready), in the order of [`FORMATS`].
pub fn targets(list: &[Conversion], from: &str) -> Vec<(usize, &'static str, bool)> {
    FORMATS
        .iter()
        .filter_map(|f| list.iter().position(|c| c.from == from && c.to == *f).map(|i| (i, *f, list[i].ready)))
        .collect()
}

/// A format card of the picker: the tag big, the name under it; a «скоро» mark when not ready yet.
fn format_card(ui: &mut egui::Ui, kind: &str, selected: bool, ready: bool, w: f32) -> egui::Response {
    let l = kit::look(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(vec2(w, 62.0), if ready { egui::Sense::click() } else { egui::Sense::hover() });
    let hover = onec_reader_ui::theme::tween_bool(ui.ctx(), id(("fmt-card", kind, rect.min.x as i32, rect.min.y as i32)), r.hovered() && ready, 0.12);
    let p = ui.painter();
    let radius = l.r_ctrl(62.0).min(12.0);
    if selected {
        p.add(egui::Shape::Vec(l.kit.accent_fill(ui.ctx(), rect, radius, l.mode, 0.0, l.t)));
    } else {
        p.rect_filled(rect, radius, onec_reader_ui::theme::alpha(l.text, 0.05 + 0.05 * hover));
        p.rect_stroke(rect, radius, egui::Stroke::new(1.0, onec_reader_ui::theme::alpha(l.text, 0.10 + 0.15 * hover)), egui::StrokeKind::Inside);
    }
    let (fg, sub) = if selected { (l.on_accent, l.on_accent) } else if ready { (l.text, l.text3) } else { (l.text3, l.text3) };
    kit::line(p, rect.left() + 12.0, rect.top() + 21.0, format_tag(kind), kit::medium(16.0), fg, w - 20.0);
    kit::line(p, rect.left() + 12.0, rect.top() + 43.0, format_name(kind), kit::sans(T_META), sub, w - 20.0);
    if !ready {
        kit::line_right(p, rect.right() - 8.0, rect.top() + 14.0, tr("скоро"), kit::sans(10.5), l.warn);
    }
    let r = r.on_hover_cursor(if ready { egui::CursorIcon::PointingHand } else { egui::CursorIcon::NotAllowed });
    if ready { r } else { kit::tip(r, tr("Это направление конвертера ещё в разработке")) }
}

/// What `kind` (cf, epf, xml, edt, bin, dir) is picked with: a folder, or a file of these extensions.
pub fn pick_for(kind: &str, save: bool) -> Pick {
    const CF: &[&str] = &["cf"];
    const CFE: &[&str] = &["cfe"];
    const EPF: &[&str] = &["epf"];
    const ERF: &[&str] = &["erf"];
    const BIN: &[&str] = &["cf", "cfe", "epf", "erf"];
    let ext = match kind {
        "cf" => CF,
        "cfe" => CFE,
        "epf" => EPF,
        "erf" => ERF,
        "bin" => BIN,
        _ => return Pick::Folder,
    };
    if save { Pick::Save(ext) } else { Pick::File(ext) }
}

/// A result path next to the source: `x.epf` → `x` (a folder), `dir` → `dir.epf`. Empty when nothing to suggest.
pub fn suggest_dst(src: &str, to: &str) -> String {
    let src = src.trim().trim_end_matches(['/', '\\']);
    if src.is_empty() {
        return String::new();
    }
    let p = std::path::Path::new(src);
    let stem = p.with_extension("");
    match to {
        "cf" | "cfe" | "epf" | "erf" => stem.with_extension(to).display().to_string(),
        "edt" => format!("{}_edt", stem.display()),
        "xml" => format!("{}_xml", stem.display()),
        "dir" => format!("{}_unpacked", stem.display()),
        _ => String::new(),
    }
}

/// The arguments of the child process.
pub fn args(c: &Conversion, src: &str, dst: &str, format: &str, base: &str) -> Vec<String> {
    let mut a = vec!["convert".to_string(), c.name.clone(), src.trim().into(), dst.trim().into()];
    if !format.trim().is_empty() && c.name != "unpack" {
        a.extend(["--format".into(), format.trim().into()]);
    }
    if !base.trim().is_empty() && c.to == "edt" {
        a.extend(["--base-project".into(), base.trim().into()]);
    }
    a
}

pub struct Convert {
    pub list: Vec<Conversion>,
    pub chosen: usize,
    pub src: String,
    pub dst: String,
    pub format: String,
    pub base: String,
    pub job: Option<ChildJob>,
    shown: usize,
    log: Vec<proc::Line>,
    /// The estimate of the time: for which (direction, source), and the answer (counted in the background:
    /// a big dump takes a moment to walk).
    est: Option<((String, String), Option<Estimate>)>,
    est_task: Option<crate::task::Task<Estimate>>,
    /// The estimate the running job started with.
    run_est: Option<Estimate>,
}

/// How long a conversion should take (`onec_convert::api::estimate_json`).
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct Estimate {
    #[serde(default)]
    pub ok: bool,
    #[serde(default)]
    pub ms: f64,
    #[serde(default)]
    pub files: u64,
    #[serde(default)]
    pub bytes: u64,
    #[serde(default, rename = "learnedRuns")]
    pub learned_runs: u64,
}

impl Estimate {
    pub fn of(op: &str, src: &str) -> Estimate {
        serde_json::from_str(&onec_convert::api::estimate_json(op, src)).unwrap_or_default()
    }
}

/// A time in the window's language: «до 1 с», «≈ 20 с», «≈ 1 мин 20 с».
pub fn human(ms: f64) -> String {
    let s = (ms / 1000.0).max(0.0);
    if s < 1.0 {
        return tr("до 1 с").to_string();
    }
    if s < 60.0 {
        return trf("≈ {} с", &[&(s.round() as u64)]);
    }
    let m = (s / 60.0).floor() as u64;
    let r = (s - m as f64 * 60.0).round() as u64;
    if r == 0 { trf("≈ {} мин", &[&m]) } else { trf("≈ {} мин {} с", &[&m, &r]) }
}

/// How far off: ±40 % before any run on this computer, ±25 % after; nothing for a few seconds.
pub fn range(e: &Estimate) -> String {
    let k = if e.learned_runs > 0 { 0.25 } else { 0.4 };
    if e.ms < 3000.0 {
        return String::new();
    }
    let a = human(e.ms * (1.0 - k));
    let b = human(e.ms * (1.0 + k));
    format!("{} … {}", a.trim_start_matches("≈ "), b.trim_start_matches("≈ "))
}

/// «прошло 1 мин 10 с · осталось ≈ 50 с» while a job runs (past the estimate: «дольше оценки»).
pub fn time_left(elapsed_ms: f64, est: Option<&Estimate>) -> String {
    let gone = proc::duration_text(std::time::Duration::from_millis(elapsed_ms as u64));
    match est.filter(|e| e.ok && e.ms > 0.0) {
        Some(e) if elapsed_ms < e.ms => {
            let left = human(e.ms - elapsed_ms);
            trf("прошло {} · осталось {}", &[&gone, &left])
        }
        Some(_) => trf("прошло {} · дольше оценки", &[&gone]),
        None => gone,
    }
}

impl Convert {
    pub fn new(cfg: &Config) -> Convert {
        let list = conversions();
        let chosen = list.iter().position(|c| c.name == "epf2edt").unwrap_or(0);
        Convert {
            list,
            chosen,
            src: cfg.convert_src.clone(),
            dst: cfg.convert_dst.clone(),
            format: String::new(),
            base: String::new(),
            job: None,
            shown: 0,
            log: vec![],
            est: None,
            est_task: None,
            run_est: None,
        }
    }

    pub fn busy(&mut self) -> bool {
        self.job.as_mut().is_some_and(ChildJob::running)
    }
}

impl Studio {
    pub fn poll_convert(&mut self, ctx: &egui::Context) {
        let c = &mut self.convert;
        let Some(j) = c.job.as_mut() else { return };
        let n = j.line_count();
        if n > c.shown {
            c.log.extend(j.lines_from(c.shown));
            c.shown = n;
        }
        {
            if let Some(code) = j.end_once() {
                let took = proc::duration_text(j.elapsed());
                let dst = c.dst.clone();
                if let Some(e) = j.error() {
                    self.toast_bad(ctx, tr("Конвертация не запустилась"), e);
                } else if code == 0 {
                    self.toast_ok(ctx, tr("Конвертация готова"), format!("{dst} · {took}"));
                } else {
                    self.toast_bad(ctx, tr("Конвертация не удалась"), trf("код {} · {}: см. вывод", &[&code, &took]));
                }
            }
        }
    }

    pub fn show_convert(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        let _right = widgets::header(ui, head, crate::config::Section::Convert.label(), tr("cf/cfe/epf/erf ↔ XML-выгрузка ↔ проект EDT, без платформы 1С и EDT"), &l);
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        let w = (body.width() * 0.42).clamp(360.0, 520.0);
        let form = Rect::from_min_size(body.min, vec2(w, body.height()));
        let out = Rect::from_min_max(pos2(form.right() + GAP, body.top()), body.max);

        let running = self.convert.busy();
        let c = &mut self.convert;
        let mut u = widgets::card(ui, &fx, form);
        // studio: the direction is picked visually: the source card, an arrow, the target card
        let cur = c.list[c.chosen].clone();
        let mut start = false;
        egui::ScrollArea::vertical().id_salt("conv-form").auto_shrink([false, false]).show(&mut u, |u| {
        let w = u.available_width();
        // the chosen direction in big: [EPF] ──→ [EDT]
        let (bar, _) = u.allocate_exact_size(vec2(w, 54.0), egui::Sense::hover());
        {
            let p = u.painter();
            let badge = |x: f32, kind: &str| {
                let r = Rect::from_min_size(pos2(x, bar.top() + 4.0), vec2(86.0, 46.0));
                p.rect_filled(r, l.r_ctrl(46.0).min(12.0), onec_reader_ui::theme::alpha(l.accent, 0.16));
                p.rect_stroke(r, l.r_ctrl(46.0).min(12.0), egui::Stroke::new(1.0, onec_reader_ui::theme::alpha(l.accent, 0.5)), egui::StrokeKind::Inside);
                kit::line(p, r.left() + 12.0, r.center().y, format_tag(kind), kit::medium(18.0), l.text, 70.0);
                r
            };
            let a = badge(bar.left(), &cur.from);
            let b = badge(bar.left() + 200.0, &cur.to);
            let y = a.center().y;
            p.line_segment([pos2(a.right() + 10.0, y), pos2(b.left() - 12.0, y)], egui::Stroke::new(2.0, l.accent));
            p.add(egui::Shape::convex_polygon(
                vec![pos2(b.left() - 6.0, y), pos2(b.left() - 16.0, y - 6.0), pos2(b.left() - 16.0, y + 6.0)],
                l.accent,
                egui::Stroke::NONE,
            ));
            kit::line(p, a.right() + 18.0, y - 12.0, &cur.name, kit::mono(11.0), l.text3, 100.0);
            kit::line(p, b.right() + 14.0, y, &format!("{} → {}", format_name(&cur.from), format_name(&cur.to)), kit::sans(T_SMALL), l.text2, w - b.right() + bar.left() - 14.0);
        }
        u.add_space(10.0);
        let cols = ((w + 8.0) / 118.0).floor().max(2.0) as usize;
        let cw = (w - 8.0 * (cols as f32 - 1.0)) / cols as f32;
        u.label(egui::RichText::new(tr("Из чего")).font(kit::sans(T_META)).color(l.text3));
        u.add_space(2.0);
        let froms = sources(&c.list);
        for row in froms.chunks(cols) {
            u.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for f in row {
                    if format_card(ui, f, cur.from == *f, true, cw).clicked() && cur.from != *f {
                        // keep the target if there is the same one from here, else the first ready one
                        let t = targets(&c.list, f);
                        let pick = t.iter().find(|x| x.1 == cur.to && x.2).or_else(|| t.iter().find(|x| x.2));
                        if let Some(x) = pick {
                            c.chosen = x.0;
                        }
                    }
                }
            });
            u.add_space(8.0);
        }
        // the arrow down to the targets
        let (ar, _) = u.allocate_exact_size(vec2(w, 22.0), egui::Sense::hover());
        kit::icon(u.painter(), ar.center(), icons::ARROW_DOWN, 18.0, l.accent);
        u.label(egui::RichText::new(tr("Во что")).font(kit::sans(T_META)).color(l.text3));
        u.add_space(2.0);
        let tos = targets(&c.list, &cur.from);
        for row in tos.chunks(cols) {
            u.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 8.0;
                for (i, f, ready) in row {
                    if format_card(ui, f, c.chosen == *i, *ready, cw).clicked() {
                        c.chosen = *i;
                    }
                }
            });
            u.add_space(8.0);
        }
        u.add_space(10.0);
        let cur = c.list[c.chosen].clone();
        let src_changed = widgets::path_field(u, tr("Источник"), &mut c.src, pick_for(&cur.from, false), tr("файл или каталог"));
        if src_changed && c.dst.trim().is_empty() {
            c.dst = suggest_dst(&c.src, &cur.to);
        }
        widgets::path_field(u, tr("Результат"), &mut c.dst, pick_for(&cur.to, true), tr("файл или каталог"));
        if kit::btn(tr("Подставить рядом с источником")).small().ghost().enabled(!c.src.trim().is_empty()).show(u).clicked() {
            c.dst = suggest_dst(&c.src, &cur.to);
        }
        u.add_space(8.0);
        u.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(tr("Формат контейнера")).font(kit::sans(T_META)).color(l.text3));
                egui::ComboBox::from_id_salt("conv-format")
                    .selected_text(if c.format.is_empty() { tr("как у источника") } else { &c.format })
                    .show_ui(ui, |ui| {
                        for (v, t) in [("", tr("как у источника")), ("83", "83"), ("85", "85"), ("854", "854")] {
                            ui.selectable_value(&mut c.format, v.to_string(), t);
                        }
                    });
            });
            if cur.to == "edt" {
                ui.add_space(16.0);
                ui.vertical(|ui| {
                    ui.label(egui::RichText::new(tr("Основной проект (для расширения)")).font(kit::sans(T_META)).color(l.text3));
                    ui.add(egui::TextEdit::singleline(&mut c.base).desired_width(200.0));
                });
            }
        });
        u.add_space(14.0);
        let ready = !c.src.trim().is_empty() && !c.dst.trim().is_empty();
        u.horizontal(|ui| {
            if kit::btn(tr("Конвертировать")).icon(icons::REFRESH_CW).solid().enabled(ready && !running).show(ui).clicked() {
                start = true;
            }
            if kit::icon_btn(icons::FOLDER_OPEN, tr("Открыть результат")).enabled(std::path::Path::new(c.dst.trim()).exists()).show(ui).clicked() {
                let p = std::path::PathBuf::from(c.dst.trim());
                widgets::open_path(if p.is_dir() { &p } else { p.parent().unwrap_or(&p) });
            }
        });
        // the estimate of the time, counted again when the direction or the source changes
        let key = (cur.name.clone(), c.src.trim().to_string());
        if !key.1.is_empty() && c.est.as_ref().is_none_or(|(k, _)| *k != key) && c.est_task.is_none() {
            let (op, src) = key.clone();
            c.est = Some((key.clone(), None));
            c.est_task = Some(crate::task::Task::spawn("estimate", crate::task::repainter(&ctx), move |_| Ok(Estimate::of(&op, &src))));
        }
        if let Some(t) = c.est_task.as_mut() {
            if let Some(r) = t.poll() {
                c.est_task = None;
                if let (Some((_, v)), Ok(e)) = (c.est.as_mut(), r) {
                    *v = Some(e);
                }
            }
        }
        if let Some((k, Some(e))) = &c.est {
            if *k == key && e.ok {
                u.add_space(6.0);
                let r = range(e);
                let range = if r.is_empty() { String::new() } else { format!(" ({r})") };
                let how = if e.learned_runs > 0 { tr("по прошлым запускам") } else { tr("по замерам") };
                u.label(egui::RichText::new(trf("Примерное время: {}{} · {}", &[&human(e.ms), &range, &how])).font(kit::sans(T_SMALL)).color(l.text2));
            }
        }
        u.add_space(8.0);
        widgets::note(u, tr("Исходные файлы только читаются. Тот же конвертер без окна: 1C_Studio convert <направление> ИСТОЧНИК РЕЗУЛЬТАТ (= edtconv)."));
        });
        if start {
            let a = args(&cur, &c.src, &c.dst, &c.format, &c.base);
            c.log.clear();
            c.shown = 0;
            c.run_est = c.est.as_ref().filter(|(k, _)| k.0 == cur.name).and_then(|(_, e)| e.clone());
            c.job = Some(ChildJob::spawn(&cur.name, None, a, crate::task::repainter(&ctx)));
            self.cfg.convert_src = c.src.clone();
            self.cfg.convert_dst = c.dst.clone();
        }

        // the output
        let c = &mut self.convert;
        let mut o = widgets::card(ui, &fx, out);
        match c.job.as_mut() {
            None => widgets::empty(&mut o, out, icons::REFRESH_CW, tr("Здесь будет ход конвертации"), tr("Выберите направление, источник и результат")),
            Some(j) => {
                let running = j.running();
                let title = if running {
                    format!("{} · {}", j.title, time_left(j.elapsed().as_secs_f64() * 1000.0, c.run_est.as_ref()))
                } else {
                    format!("{} · {}", j.title, proc::duration_text(j.elapsed()))
                };
                if running {
                    if widgets::progress_line(&mut o, id("conv-p"), &title, "", j.fraction()) {
                        j.cancel();
                    }
                } else {
                    let code = j.code().unwrap_or(-1);
                    let (t, color) = if code == 0 { (tr("Готово"), l.ok) } else { (tr("Ошибка"), l.bad) };
                    o.horizontal(|ui| {
                        kit::chip(ui, t, color);
                        ui.label(egui::RichText::new(trf("{} · код {}", &[&title, &code])).font(kit::sans(T_SMALL)).color(l.text2));
                    });
                }
                o.add_space(8.0);
                egui::ScrollArea::vertical().id_salt("conv-log").stick_to_bottom(true).auto_shrink([false, false]).show(&mut o, |ui| {
                    for line in &c.log {
                        let color = if line.err { l.text2 } else { l.text };
                        ui.add(egui::Label::new(egui::RichText::new(&line.text).font(kit::mono(12.0)).color(color)).wrap());
                    }
                    if let Some(e) = j.error() {
                        ui.label(egui::RichText::new(e).color(l.bad));
                    }
                });
            }
        }
    }
}
