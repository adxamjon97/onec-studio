//! The page of an infobase dump (.dt, ST-39b): what it holds, its tables with 1C names, rows of a table,
//! and its configuration saved as .cf or opened as sources. Read-only; all reading is in the background.
use crate::i18n::tr;
use crate::jobs::Job;
use crate::kit;
use crate::theme::{self, Look, S2, S3};
use eframe::egui::{self, vec2, Id, RichText};
use onec_1cd::dt::{self, Dump, Rows};
use onec_1cd::NameMap;
use std::path::PathBuf;
use std::sync::Arc;

const PAGE: usize = 500;

pub struct DtView {
    pub dump: Arc<Dump>,
    names: Option<Arc<NameMap>>,
    names_job: Option<Job<NameMap>>,
    /// records that references point to, read after opening (references are shown by name)
    refs: Option<Arc<dt::Refs>>,
    refs_job: Option<Job<dt::Refs>>,
    filter: String,
    all: bool,
    selected: Option<usize>,
    rows: Option<Rows>,
    rows_job: Option<Job<Rows>>,
    cf_job: Option<(bool, Job<PathBuf>)>,
    /// The configuration was saved to this .cf for opening: the window opens it as sources.
    pub open_cf: Option<PathBuf>,
    pub close: bool,
}

impl DtView {
    pub fn new(ctx: &egui::Context, dump: Dump) -> DtView {
        let path = dump.path.clone();
        let names_job = Some(Job::spawn(ctx, tr("имена 1С из выгрузки"), move |_| dt::names(&path)));
        let selected = dump.tables.iter().position(|t| t.rows > 0);
        let d2 = dump.clone();
        let refs_job = Some(Job::spawn(ctx, tr("ссылки выгрузки"), move |_| dt::refs(&d2)));
        let mut v = DtView {
            dump: Arc::new(dump),
            names: None,
            names_job,
            refs: None,
            refs_job,
            filter: String::new(),
            all: false,
            selected: None,
            rows: None,
            rows_job: None,
            cf_job: None,
            open_cf: None,
            close: false,
        };
        if let Some(i) = selected {
            v.select(ctx, i);
        }
        v
    }

    fn select(&mut self, ctx: &egui::Context, i: usize) {
        self.selected = Some(i);
        self.rows = None;
        let d = self.dump.clone();
        self.rows_job = Some(Job::spawn(ctx, tr("строки таблицы"), move |_| dt::rows(&d, i, 0, PAGE)));
    }

    fn raw_table(&self, i: usize) -> String {
        let t = &self.dump.tables[i];
        if t.parent.is_empty() {
            format!("_{}", t.name)
        } else {
            format!("_{}_{}", t.parent, t.name)
        }
    }

    fn title(&self, i: usize) -> String {
        let raw = self.raw_table(i);
        self.names.as_ref().and_then(|n| n.table_title(&raw)).unwrap_or_else(|| raw.trim_start_matches('_').to_string())
    }

    fn poll(&mut self, toasts: &mut kit::Toasts, ctx: &egui::Context) {
        if let Some(r) = self.names_job.as_mut().and_then(Job::poll) {
            self.names_job = None;
            // without DBNames the tables keep their storage names
            if let Ok(m) = r {
                self.names = Some(Arc::new(m));
            }
        }
        if let Some(r) = self.refs_job.as_mut().and_then(Job::poll) {
            self.refs_job = None;
            if let Ok(m) = r {
                self.refs = Some(Arc::new(m));
            }
        }
        if let Some(r) = self.rows_job.as_mut().and_then(Job::poll) {
            self.rows_job = None;
            match r {
                Ok(r) => self.rows = Some(r),
                Err(e) => toasts.push(ctx, kit::Tone::Bad, tr("Строки не прочитаны"), format!("{e:#}")),
            }
        }
        if let Some(r) = self.cf_job.as_mut().and_then(|(_, j)| j.poll()) {
            let (open, _) = self.cf_job.take().unwrap();
            match r {
                Ok(p) if open => self.open_cf = Some(p),
                Ok(p) => toasts.push(ctx, kit::Tone::Ok, tr("Конфигурация сохранена"), p.display().to_string()),
                Err(e) => toasts.push(ctx, kit::Tone::Bad, tr("Конфигурация не сохранена"), format!("{e:#}")),
            }
        }
    }

    fn save_cf(&mut self, ctx: &egui::Context, out: PathBuf, open: bool) {
        let src = self.dump.path.clone();
        self.cf_job = Some((
            open,
            Job::spawn(ctx, tr("конфигурация из выгрузки"), move |_| {
                if let Some(d) = out.parent() {
                    std::fs::create_dir_all(d)?;
                }
                dt::save_cf(&src, false, &out)?;
                Ok(out)
            }),
        ));
    }

    pub fn show(&mut self, ui: &mut egui::Ui, l: &Look, toasts: &mut kit::Toasts) {
        let ctx = ui.ctx().clone();
        self.poll(toasts, &ctx);
        let d = self.dump.clone();
        let has_cf = d.folder("Config").is_some_and(|f| !f.files.is_empty());
        // title
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            let name = d.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            ui.label(RichText::new(name).font(kit::medium(theme::T_TITLE)).color(l.text));
            let mut facts = vec![trf_n(tr("таблиц"), d.tables.len() as u64), trf_n(tr("строк"), d.rows())];
            if let Some(c) = d.compatibility_text() {
                facts.insert(0, format!("{} {c}", tr("совместимость")));
            }
            ui.label(RichText::new(facts.join(" · ")).font(kit::sans(theme::T_SMALL)).color(l.text3));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::btn(tr("Закрыть")).show(ui).clicked() {
                    self.close = true;
                }
                let busy = self.cf_job.is_some();
                if kit::btn(tr("Сохранить .cf")).enabled(has_cf && !busy).show(ui).clicked() {
                    let stem = d.path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                    if let Some(out) = rfd::FileDialog::new().set_file_name(format!("{stem}.cf")).add_filter("cf", &["cf"]).save_file() {
                        self.save_cf(&ctx, out, false);
                    }
                }
                if kit::btn(tr("Открыть конфигурацию")).solid().enabled(has_cf && !busy).show(ui).clicked() {
                    let out = crate::unpack_dir(&d.path).with_extension("cf");
                    self.save_cf(&ctx, out, true);
                }
                if busy {
                    ui.spinner();
                }
            });
        });
        // what is inside: folders
        ui.horizontal_wrapped(|ui| {
            for f in d.folders.iter().filter(|f| !f.files.is_empty()) {
                let size: u64 = f.files.iter().map(|x| x.size).sum();
                kit::chip(ui, &format!("{} · {} · {}", f.name, f.files.len(), kit::bytes(size)), l.text3);
            }
            if d.users > 0 {
                kit::chip(ui, &format!("{} · {}", tr("пользователей"), d.users), l.text3);
            }
        });
        ui.add_space(S3);
        let avail = ui.available_rect_before_wrap();
        let side = egui::Rect::from_min_size(avail.min, vec2(300.0f32.min(avail.width() * 0.4), avail.height()));
        let main = egui::Rect::from_min_max(egui::pos2(side.right() + S3, avail.top()), avail.max);
        // tables
        let mut pick = None;
        {
            let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(side).layout(egui::Layout::top_down(egui::Align::Min)));
            kit::search(&mut ui, Id::NULL.with("dt-filter"), &mut self.filter, tr("таблица"), side.width());
            ui.add_space(S2);
            kit::toggle_row(&mut ui, tr("Пустые таблицы"), None, &mut self.all);
            ui.add_space(S2);
            let f = self.filter.to_lowercase();
            let list: Vec<(usize, String)> = (0..d.tables.len())
                .filter(|&i| self.all || d.tables[i].rows > 0)
                .map(|i| (i, self.title(i)))
                .filter(|(i, t)| f.is_empty() || t.to_lowercase().contains(&f) || d.tables[*i].name.to_lowercase().contains(&f))
                .collect();
            if list.is_empty() {
                ui.label(RichText::new(tr("Нет таблиц с данными")).color(l.text3));
            }
            egui::ScrollArea::vertical().id_salt("dt-tables").show(&mut ui, |ui| {
                for (i, t) in list {
                    let on = self.selected == Some(i);
                    let r = ui.horizontal(|ui| {
                        ui.set_width(side.width() - 12.0);
                        let r = ui.add(egui::Label::new(RichText::new(&t).font(kit::sans(theme::T_SMALL)).color(if on { l.accent } else { l.text })).truncate().sense(egui::Sense::click()));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(RichText::new(kit::num(d.tables[i].rows)).font(kit::sans(theme::T_META)).color(l.text3));
                        });
                        r
                    });
                    if r.inner.on_hover_text(&d.tables[i].name).clicked() {
                        pick = Some(i);
                    }
                }
            });
        }
        if let Some(i) = pick {
            self.select(&ctx, i);
        }
        // rows
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(main).layout(egui::Layout::top_down(egui::Align::Min)));
        let Some(i) = self.selected else {
            ui.label(RichText::new(tr("Выберите таблицу слева")).color(l.text3));
            return;
        };
        let t = &d.tables[i];
        ui.label(RichText::new(self.title(i)).font(kit::medium(theme::T_BODY)).color(l.text));
        ui.label(RichText::new(format!("{} · {} {}", t.name, kit::num(t.rows), tr("строк"))).font(kit::sans(theme::T_META)).color(l.text3));
        ui.add_space(S2);
        let Some(rows) = &self.rows else {
            ui.spinner();
            return;
        };
        if rows.rows.is_empty() {
            ui.label(RichText::new(tr("Таблица пуста")).color(l.text3));
            return;
        }
        let names = self.names.clone();
        // a reference by name: «Номенклатура: Товар 1» (the last part of the table's 1C name)
        let refs = self.refs.clone();
        let titles: Vec<String> = (0..d.tables.len()).map(|i| self.title(i)).collect();
        let shown = |c: usize, v: &str| -> String {
            match (rows.fields.get(c).map(|f| f.kind), &refs) {
                (Some('R'), Some(m)) => match m.get(v) {
                    Some((t, w)) => {
                        let tn = titles[*t].rsplit('.').next().unwrap_or("").to_string();
                        if w.is_empty() { tn } else { format!("{tn}: {w}") }
                    }
                    None if v.chars().all(|c| c == '0') => String::new(),
                    None => v.to_string(),
                },
                _ => v.to_string(),
            }
        };
        let heads: Vec<String> = rows
            .fields
            .iter()
            .map(|f| names.as_ref().and_then(|n| n.field_caption(&dt::raw_field(f))).unwrap_or_else(|| f.name.clone()))
            .collect();
        let n = heads.len().max(rows.rows.iter().map(Vec::len).max().unwrap_or(0));
        let mut tb = egui_extras::TableBuilder::new(&mut ui).striped(false).max_scroll_height(main.height() - 60.0);
        for _ in 0..n {
            tb = tb.column(egui_extras::Column::initial(140.0).resizable(true).clip(true));
        }
        tb.header(24.0, |mut h| {
            for c in 0..n {
                h.col(|ui| {
                    let t = heads.get(c).cloned().unwrap_or_default();
                    ui.label(RichText::new(t).font(kit::sans(theme::T_META)).color(l.text3));
                });
            }
        })
        .body(|body| {
            body.rows(22.0, rows.rows.len(), |mut row| {
                let r = &rows.rows[row.index()];
                for c in 0..n {
                    row.col(|ui| {
                        let v = shown(c, r.get(c).map(String::as_str).unwrap_or(""));
                        ui.add(egui::Label::new(RichText::new(v).font(kit::sans(theme::T_SMALL)).color(l.text2)).truncate());
                    });
                }
            });
        });
        if rows.odd > 0 || t.rows as usize > rows.rows.len() {
            let mut note = Vec::new();
            if t.rows as usize > rows.rows.len() {
                note.push(format!("{} {} {}", tr("показаны первые"), rows.rows.len(), tr("строк")));
            }
            if rows.odd > 0 {
                note.push(format!("{} {}", tr("строк не по описанию полей (показаны как есть):"), rows.odd));
            }
            ui.label(RichText::new(note.join(" · ")).font(kit::sans(theme::T_META)).color(l.text3));
        }
    }
}

fn trf_n(what: &str, n: u64) -> String {
    format!("{} {what}", kit::num(n))
}
