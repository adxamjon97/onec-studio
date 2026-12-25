//! The window of 1C_Reader (browsing 1C file databases, .1CD, without 1C; read-only) as a library: in 1C_Studio
//! it is the section «Чтение базы» ([`App::show`] draws it into a rectangle), and its kit (look, buttons, icons,
//! toasts, GL glass, background jobs) draws the rest of the Studio window too.
//! Ported as is from projects/1C_Reader (apps/onec-reader, see docs/ORIGINS.md); changes are marked `studio:`.

mod code;
pub mod editor;
pub mod formview;
pub mod frame;
pub mod fx;
mod graph;
mod grid;
#[allow(dead_code)]
pub mod icons;
pub mod i18n;
pub mod jobs;
mod logview;
mod dtview;
mod mxlview;
#[allow(dead_code)]
pub mod kit;
mod objview;
mod pages;
pub mod settings;
mod side;
#[allow(dead_code)]
pub mod theme;

use crate::i18n::{tr, trf};
use eframe::egui::{self, pos2, vec2, Id, Rect, UiBuilder};
use fx::Fx;
use jobs::Job;
use kit::{Toasts, Tone};
use onec_1cd::refs::{self, Link, RefIndex, Usage};
use onec_1cd::{Db, NameMap, Table};
use settings::Settings;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use theme::{Look, GAP, TOP};
use ui_kit::Mode;

/// One opened table.
pub struct View {
    pub index: usize,
    pub table: Arc<Table>,
    pub live: Option<Arc<Vec<u64>>>,
    pub live_job: Option<Job<(Vec<u64>, u64)>>,
    pub unreadable: u64,
    /// Search result (slots), or None for all records.
    pub found: Option<Arc<Vec<u64>>>,
    pub search: String,
    pub search_texts: bool,
    pub search_job: Option<Job<Vec<u64>>>,
    /// Why the list of records could not be read.
    pub live_error: Option<String>,
    pub cache: HashMap<u64, Vec<String>>,
    pub selected: Option<u64>,
    /// The chosen record as the card shows it: slot, read error or (field, full text) pairs.
    pub record: Option<(u64, Result<Vec<RecordField>, String>)>,
    /// Where the chosen record is used: the search running for a slot, and what it found.
    pub used_job: Option<(u64, Job<UsedFound>)>,
    pub used: Option<Used>,
    /// A record to bring into view in the list (after a jump).
    pub scroll_to: Option<u64>,
    /// The diagram of the table's links, with the places the user dragged its blocks to.
    pub graph: Option<graph::Graph>,
    pub tab: Tab,
}

/// Places found by «where used», and whether more were left out.
pub type UsedFound = (Vec<Usage>, bool);

/// The records that refer to one record.
pub struct Used {
    pub slot: u64,
    pub rows: Vec<UsedRow>,
    /// More places than were kept.
    pub more: bool,
}

pub struct UsedRow {
    pub table: usize,
    pub slot: u64,
    pub table_title: String,
    pub field_title: String,
}

#[derive(PartialEq, Clone, Copy)]
pub enum Tab {
    Data,
    Structure,
    Links,
}

impl View {
    pub fn rows(&self) -> Option<&Arc<Vec<u64>>> {
        self.found.as_ref().or(self.live.as_ref())
    }
}

/// One field of the record card.
pub struct RecordField {
    pub text: String,
    /// Binary data saved to a file instead of shown: its blob index and length.
    pub blob: Option<(u32, u64)>,
    pub mono: bool,
    /// A reference: the table and record it points to, and that record for people.
    pub link: Option<(usize, u64, String)>,
    /// The record's own reference (`_IDRREF`).
    pub own: bool,
}

/// What a long action found: its report and whether it found problems.
pub struct Done {
    pub text: String,
    pub bad: bool,
}

impl Done {
    pub fn ok(text: String) -> anyhow::Result<Done> {
        Ok(Done { text, bad: false })
    }
}

pub type Work = Box<dyn FnOnce(&onec_1cd::AtomicProgress) -> anyhow::Result<Done> + Send>;

pub struct App {
    pub settings: Settings,
    /// What was read from the settings file, and the settings after the command line: an option given on the
    /// command line is kept for this run only, unless it is changed in the window.
    loaded: Settings,
    started: Settings,
    /// What was last written to the settings file.
    saved: Settings,
    pub fx: Fx,
    /// Clock of the background motion, advanced only while it moves.
    t: f32,
    pub look: Look,
    /// Style, mode and minimal pass the egui style was made for.
    styled: Option<(String, bool, bool)>,
    title: String,
    pub toasts: Toasts,

    pub db: Option<Arc<Db>>,
    /// Record slots per table (from object headers, filled by a worker).
    pub counts: Arc<Mutex<Vec<Option<u64>>>>,
    pub counts_job: Option<Job<()>>,
    pub names: Option<Arc<NameMap>>,
    pub names_job: Option<Job<NameMap>>,
    pub names_error: Option<String>,
    /// studio: the tree of objects and subsystems of the configuration, read in the background.
    pub meta: Option<Arc<onec_1cd::sources::MetaTree>>,
    pub meta_job: Option<Job<onec_1cd::sources::MetaTree>>,
    /// studio: a .cf/.cfe/.epf/.erf being unpacked to XML before it opens.
    pub unpack_job: Option<(PathBuf, Job<PathBuf>)>,
    /// studio: the name shown for sources (the .cf, not the folder it was unpacked to).
    pub source_name: Option<String>,
    /// Every record with its own reference, to follow references (read in the background after opening).
    pub refs: Option<Arc<RefIndex>>,
    refs_job: Option<Job<RefIndex>>,
    /// Links between tables, from the first records of every table (after the references are read).
    pub links: Option<Arc<Vec<Link>>>,
    pub links_job: Option<Job<Vec<Link>>>,
    pub filter: String,
    pub view: Option<View>,
    /// The code of the configuration, shown instead of the overview when `code_open`.
    pub code: code::Code,
    pub code_open: bool,
    /// Long action (export, cf, check, salvage) and its result text.
    pub task: Option<Job<Done>>,
    /// Title, text, and whether problems were found.
    pub report: Option<(String, String, bool)>,
    /// Table (and record) to show once the file is open: from the command line; any choice of the user drops it.
    pub goto: Option<(usize, Option<u64>)>,
    /// Recent files that exist, checked once per change of the list.
    recent_seen: Option<(Vec<PathBuf>, Vec<PathBuf>)>,
    /// The table list, built once per change of the file, the names or the filters.
    pub side_list: Option<(side::SideKey, Arc<Vec<side::SideItem>>)>,
    /// Titles of all tables (1C names), built once when the names are read.
    pub table_titles: Option<(bool, Arc<Vec<String>>)>,

    pub style_open: bool,
    pub filter_open: bool,
    /// Whether the window has the frame of the system now (it follows `settings.system_frame`).
    pub frame_shown: bool,
    /// studio: drawn as a section of 1C_Studio: no own window frame, title or style button (the Studio has its own).
    pub embedded: bool,
    /// studio: the gear of the editor was pressed: 1C Studio opens its page of settings.
    pub want_settings: bool,
    /// studio: the .cf/.cfe/.epf/.erf the open sources were unpacked from.
    pub source_file: Option<PathBuf>,
    /// studio: «Создать проект» was pressed: 1C Studio unpacks this file into the workspace of «Редактор».
    pub want_project: Option<PathBuf>,
    /// The event log shown instead of a base (ST-39a), and the one being read.
    pub log: Option<logview::LogView>,
    pub log_job: Option<(PathBuf, Job<Vec<onec_1cd::eventlog::Event>>)>,
    /// An infobase dump (.dt) shown instead of a base (ST-39b), and the one being read.
    pub dt: Option<dtview::DtView>,
    pub dt_job: Option<(PathBuf, Job<onec_1cd::dt::Dump>)>,
    /// A spreadsheet document (.mxl, Template.xml) shown instead of a base (ST-39d), and the one being read.
    pub mxl: Option<mxlview::MxlView>,
    pub mxl_job: Option<(PathBuf, Job<onec_convert::sheet::Sheet>)>,
}

impl App {
    /// studio: the Reader as a section: settings from the file (see [`settings::set_dir`]), the look from the host.
    pub fn embedded() -> App {
        let loaded = Settings::load();
        let mut app = App::new(loaded.clone(), loaded);
        app.embedded = true;
        app
    }

    pub fn new(settings: Settings, loaded: Settings) -> App {
        let look = Look::new(&ui_kit::styles::liquid_glass(), Mode::Dark, true, 0.0);
        let frame_shown = settings.system_frame;
        App {
            saved: loaded.clone(),
            started: settings.clone(),
            loaded,
            settings,
            fx: Fx::new(),
            t: 0.0,
            look,
            styled: None,
            title: String::new(),
            toasts: Toasts::default(),
            db: None,
            counts: Arc::default(),
            counts_job: None,
            names: None,
            names_job: None,
            names_error: None,
            meta: None,
            meta_job: None,
            unpack_job: None,
            source_name: None,
            refs: None,
            refs_job: None,
            links: None,
            links_job: None,
            filter: String::new(),
            view: None,
            code: code::Code::default(),
            code_open: false,
            task: None,
            report: None,
            goto: None,
            recent_seen: None,
            side_list: None,
            table_titles: None,
            style_open: false,
            filter_open: false,
            frame_shown,
            embedded: false,
            want_settings: false,
            source_file: None,
            want_project: None,
            log: None,
            log_job: None,
            dt: None,
            dt_job: None,
            mxl: None,
            mxl_job: None,
        }
    }

    /// studio: opens a .1CD, a folder of sources (XML dump or EDT project), or a .cf/.cfe/.epf/.erf (unpacked
    /// to XML in the cache first, by onec-convert).
    pub fn open(&mut self, ctx: &egui::Context, path: PathBuf) {
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        let is_template = ext == "xml" && path.file_name().is_some_and(|n| n.eq_ignore_ascii_case("Template.xml"));
        if ext == "mxl" || is_template {
            let p = path.clone();
            self.mxl_job = Some((path, Job::spawn(ctx, tr("чтение табличного документа"), move |_| onec_convert::sheet::from_file(&p))));
            return;
        }
        if ext == "dt" {
            let p = path.clone();
            self.dt_job = Some((path, Job::spawn(ctx, tr("чтение выгрузки .dt"), move |_| onec_1cd::dt::open(&p))));
            return;
        }
        // the event log: its file, its folder, or the folder of a base that has only it
        if matches!(ext.as_str(), "lgf" | "lgp" | "lgd") || path.is_dir() && !onec_1cd::sources::is_sources(&path) && onec_1cd::eventlog::locate(&path).is_some() {
            let p = path.clone();
            self.log_job = Some((path, Job::spawn(ctx, tr("чтение журнала регистрации"), move |_| onec_1cd::eventlog::read(&p))));
            return;
        }
        if path.is_dir() {
            self.open_sources(ctx, path.clone(), &path);
            return;
        }
        let ext = path.extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default();
        if matches!(ext.as_str(), "cf" | "cfe" | "epf" | "erf") {
            let dir = unpack_dir(&path);
            let (src, out) = (path.clone(), dir.clone());
            let name = format!("{ext}2xml");
            self.unpack_job = Some((
                path,
                Job::spawn(ctx, tr("распаковка в XML"), move |_| {
                    if !out.join(".done").is_file() {
                        let _ = std::fs::remove_dir_all(&out);
                        std::fs::create_dir_all(&out)?;
                        onec_convert::api::convert(&name, &src, &out)?;
                        std::fs::write(out.join(".done"), b"")?;
                    }
                    Ok(out)
                }),
            ));
            return;
        }
        self.open_1cd(ctx, path);
    }

    /// studio: sources in `dir`; `shown` is what the list of recent files keeps (the .cf for an unpacked one).
    pub fn open_sources(&mut self, ctx: &egui::Context, dir: PathBuf, shown: &std::path::Path) {
        if !onec_1cd::sources::is_sources(&dir) {
            self.toasts.push(
                ctx,
                Tone::Bad,
                tr("Это не исходники 1С"),
                trf("{}: нужна выгрузка XML (Configuration.xml) или проект 1C:EDT", &[&dir.display()]),
            );
            return;
        }
        self.counts = Arc::new(Mutex::new(Vec::new()));
        self.counts_job = None;
        self.names = Some(Arc::new(NameMap::default()));
        self.names_job = None;
        self.names_error = None;
        self.table_titles = None;
        self.side_list = None;
        self.goto = None;
        self.refs = None;
        self.refs_job = None;
        self.links = None;
        self.links_job = None;
        self.db = Some(Arc::new(Db::sources(&dir)));
        self.view = None;
        self.code = code::Code::default();
        self.code_open = true;
        self.task = None;
        self.report = None;
        self.filter.clear();
        self.meta = None;
        self.meta_job = None;
        self.settings.opened(shown);
        self.source_name = shown.file_name().map(|n| n.to_string_lossy().into_owned());
        self.source_file = shown.is_file().then(|| shown.to_path_buf());
    }

    fn open_1cd(&mut self, ctx: &egui::Context, path: PathBuf) {
        self.source_file = None;
        self.meta = None;
        self.meta_job = None;
        match Db::open(&path) {
            Ok(db) => {
                let db = Arc::new(db);
                let n = db.tables.len();
                self.counts = Arc::new(Mutex::new(vec![None; n]));
                let (d, c) = (db.clone(), self.counts.clone());
                self.counts_job =
                    Some(Job::spawn(ctx, tr("подсчёт записей"), move |p| {
                        for i in 0..n {
                            let t = &d.tables[i];
                            let slots = if t.files[0] == 0 {
                                0
                            } else {
                                d.object_len(t.files[0])
                                    .map(|l| (l / t.record_len as u64).saturating_sub(1))
                                    .unwrap_or(0)
                            };
                            c.lock().unwrap()[i] = Some(slots);
                            if i % 256 == 0 && !onec_1cd::Progress::step(p, i as u64, n as u64) {
                                break;
                            }
                        }
                        Ok(())
                    }));
                let d = db.clone();
                self.names = None;
                self.names_error = None;
                self.table_titles = None;
                self.side_list = None;
                self.goto = None;
                self.names_job = Some(Job::spawn(
                    ctx,
                    tr("имена 1С из конфигурации"),
                    move |p| NameMap::build(&d, p),
                ));
                let d = db.clone();
                self.refs = None;
                self.links = None;
                self.links_job = None;
                self.refs_job = Some(Job::spawn(
                    ctx,
                    tr("ссылки между записями"),
                    move |p| RefIndex::build(&d, p),
                ));
                self.db = Some(db);
                self.view = None;
                self.code = code::Code::default();
                self.code_open = false;
                self.task = None;
                self.report = None;
                self.filter.clear();
                self.settings.opened(&path);
            }
            Err(e) => self.toasts.push(
                ctx,
                Tone::Bad,
                tr("Файл не открылся"),
                format!("{}\n{e:#}", path.display()),
            ),
        }
    }

    pub fn pick_file(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new()
            .add_filter(tr("База или исходники 1С"), &["1CD", "1cd", "cf", "cfe", "epf", "erf"])
            .add_filter(tr("База 1С"), &["1CD", "1cd"])
            .add_filter(tr("Конфигурация, расширение, обработка, отчёт"), &["cf", "cfe", "epf", "erf"])
            .pick_file()
        {
            self.open(ctx, p);
        }
    }

    /// studio: a folder of sources (XML dump or 1C:EDT project).
    pub fn pick_folder(&mut self, ctx: &egui::Context) {
        if let Some(p) = rfd::FileDialog::new().pick_folder() {
            self.open(ctx, p);
        }
    }

    pub fn select_table(&mut self, ctx: &egui::Context, index: usize) {
        let Some(db) = self.db.clone() else { return };
        if self.view.as_ref().is_some_and(|v| v.index == index) {
            return;
        }
        self.code_open = false;
        let table = Arc::new(Table::open(&db, index));
        let t = table.clone();
        let live_job = Some(Job::spawn(
            ctx,
            tr("чтение списка записей"),
            move |p| t.live_slots(&db, p),
        ));
        self.view = Some(View {
            index,
            table,
            live: None,
            live_job,
            unreadable: 0,
            found: None,
            search: String::new(),
            search_texts: false,
            search_job: None,
            live_error: None,
            cache: HashMap::new(),
            selected: None,
            record: None,
            used_job: None,
            used: None,
            scroll_to: None,
            graph: None,
            tab: Tab::Data,
        });
    }

    pub fn table_title(&self, raw: &str) -> Option<String> {
        if !self.settings.names {
            return None;
        }
        self.names.as_ref()?.table_title(raw)
    }

    pub fn field_title(&self, raw: &str) -> String {
        if self.settings.names {
            if let Some(n) = self.names.as_ref().and_then(|m| m.field_caption(raw)) {
                return n;
            }
        }
        raw.to_string()
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.dt_job.as_mut().and_then(|(_, j)| j.poll()) {
            let (src, _) = self.dt_job.take().unwrap();
            match r {
                Ok(d) => {
                    self.log = None;
                    self.mxl = None;
                    self.dt = Some(dtview::DtView::new(ctx, d));
                }
                Err(e) => self.toasts.push(ctx, Tone::Bad, tr("Выгрузка .dt не прочитана"), format!("{}\n{e:#}", src.display())),
            }
        }
        if let Some(r) = self.mxl_job.as_mut().and_then(|(_, j)| j.poll()) {
            let (src, _) = self.mxl_job.take().unwrap();
            match r {
                Ok(s) => {
                    self.dt = None;
                    self.log = None;
                    self.mxl = Some(mxlview::MxlView::new(src, s));
                }
                Err(e) => self.toasts.push(ctx, Tone::Bad, tr("Табличный документ не прочитан"), format!("{}\n{e:#}", src.display())),
            }
        }
        if let Some(cf) = self.dt.as_mut().and_then(|d| d.open_cf.take()) {
            self.dt = None;
            self.open(ctx, cf);
        }
        if let Some(r) = self.log_job.as_mut().and_then(|(_, j)| j.poll()) {
            let (src, _) = self.log_job.take().unwrap();
            match r {
                Ok(ev) => {
                    self.dt = None;
                    self.mxl = None;
                    self.log = Some(logview::LogView::new(src, ev));
                }
                Err(e) => self.toasts.push(ctx, Tone::Bad, tr("Журнал не прочитан"), format!("{}\n{e:#}", src.display())),
            }
        }
        if let Some(r) = self.unpack_job.as_mut().and_then(|(_, j)| j.poll()) {
            let (src, _) = self.unpack_job.take().unwrap();
            match r {
                Ok(dir) => self.open_sources(ctx, dir, &src),
                Err(e) => self.toasts.push(ctx, Tone::Bad, tr("Файл не распаковался"), format!("{}\n{e:#}", src.display())),
            }
        }
        if let Some(r) = self.names_job.as_mut().and_then(Job::poll) {
            self.names_job = None;
            match r {
                Ok(m) => {
                    self.names = Some(Arc::new(m));
                    self.table_titles = None;
                    self.side_list = None;
                }
                Err(e) => self.names_error = Some(format!("{e:#}")),
            }
        }
        if let Some(r) = self.refs_job.as_mut().and_then(Job::poll) {
            self.refs_job = None;
            match r {
                Ok(ix) => {
                    let ix = Arc::new(ix);
                    if let Some(d) = self.db.clone() {
                        let i = ix.clone();
                        self.links_job =
                            Some(Job::spawn(ctx, tr("связи таблиц"), move |p| {
                                refs::links(&d, &i, 200, p)
                            }));
                    }
                    self.refs = Some(ix);
                    // the card is read again, now with the records its references point to
                    if let Some(v) = &mut self.view {
                        v.record = None;
                        v.cache.clear();
                    }
                }
                Err(e) if jobs::cancelled(&e) => {}
                Err(e) => {
                    self.toasts
                        .push(ctx, Tone::Bad, tr("Ссылки не прочитались"), format!("{e:#}"))
                }
            }
        }
        self.poll_used(ctx);
        if let Some(r) = self.links_job.as_mut().and_then(Job::poll) {
            self.links_job = None;
            match r {
                Ok(l) => {
                    self.links = Some(Arc::new(l));
                    if let Some(v) = &mut self.view {
                        v.graph = None;
                    }
                }
                Err(e) if jobs::cancelled(&e) => {}
                Err(e) => self.toasts.push(
                    ctx,
                    Tone::Bad,
                    tr("Связи таблиц не прочитались"),
                    format!("{e:#}"),
                ),
            }
        }
        if self.counts_job.as_mut().and_then(Job::poll).is_some() {
            self.counts_job = None;
            self.side_list = None;
        }
        if let Some(r) = self.task.as_mut().and_then(Job::poll) {
            let title = self
                .task
                .take()
                .map(|j| j.title.clone())
                .unwrap_or_default();
            match r {
                Ok(done) => {
                    let (tone, end) = if done.bad {
                        (Tone::Bad, tr("найдены ошибки"))
                    } else {
                        (Tone::Ok, tr("готово"))
                    };
                    self.toasts.push(ctx, tone, format!("{title}: {end}"), "");
                    self.report = Some((title, done.text, done.bad));
                }
                Err(e) if jobs::cancelled(&e) => {
                    self.toasts
                        .push(ctx, Tone::Info, trf("{}: остановлено", &[&title]), "")
                }
                Err(e) => self.toasts.push(ctx, Tone::Bad, title, format!("{e:#}")),
            }
        }
        let mut error = None;
        if let Some(v) = &mut self.view {
            if let Some(r) = v.live_job.as_mut().and_then(Job::poll) {
                v.live_job = None;
                match r {
                    Ok((s, bad)) => {
                        // the list shows places for records until now; the live count is now known
                        if let Some(c) = self.counts.lock().unwrap().get_mut(v.index) {
                            *c = Some(s.len() as u64);
                        }
                        self.side_list = None;
                        v.live = Some(Arc::new(s));
                        v.unreadable = bad;
                    }
                    Err(e) => {
                        v.live_error = Some(format!("{e:#}"));
                        if !jobs::cancelled(&e) {
                            error = Some((tr("Записи не прочитались"), format!("{e:#}")));
                        }
                    }
                }
            }
            if let Some(r) = v.search_job.as_mut().and_then(Job::poll) {
                v.search_job = None;
                match r {
                    Ok(s) => v.found = Some(Arc::new(s)),
                    Err(e) if jobs::cancelled(&e) => {}
                    Err(e) => error = Some((tr("Поиск не удался"), format!("{e:#}"))),
                }
            }
        }
        if let Some((title, text)) = error {
            self.toasts.push(ctx, Tone::Bad, title, text);
        }
        // the table and record asked for on the command line, once the file is open
        if let Some((index, record)) = self.goto {
            match &mut self.view {
                None => self.select_table(ctx, index),
                Some(v) if v.index != index || v.live_error.is_some() => self.goto = None,
                Some(v) => {
                    if let Some(live) = &v.live {
                        v.selected = record.filter(|r| live.contains(r));
                        v.scroll_to = v.selected;
                        self.goto = None;
                    }
                }
            }
        }
    }

    fn poll_used(&mut self, ctx: &egui::Context) {
        let Some(db) = self.db.clone() else { return };
        let Some((slot, r)) = self.view.as_mut().and_then(|v| {
            let r = v.used_job.as_mut()?.1.poll()?;
            let slot = v.used_job.take()?.0;
            Some((slot, r))
        }) else {
            return;
        };
        match r {
            Ok((found, more)) => {
                let rows = found
                    .iter()
                    .map(|u| {
                        let t = &db.tables[u.table];
                        UsedRow {
                            table: u.table,
                            slot: u.slot,
                            table_title: self
                                .table_title(&t.name)
                                .unwrap_or_else(|| t.name.clone()),
                            field_title: self.field_title(&t.fields[u.field].name),
                        }
                    })
                    .collect();
                if let Some(v) = &mut self.view {
                    v.used = Some(Used { slot, rows, more });
                }
            }
            Err(e) if jobs::cancelled(&e) => {}
            Err(e) => self
                .toasts
                .push(ctx, Tone::Bad, tr("Поиск ссылок не удался"), format!("{e:#}")),
        }
    }

    /// Looks for every record of the base that refers to the chosen record.
    pub fn find_usage(&mut self, ctx: &egui::Context) {
        let Some(db) = self.db.clone() else { return };
        let Some(v) = &mut self.view else { return };
        let Some(slot) = v.selected else { return };
        let t = v.table.clone();
        let Some(k) = t
            .desc
            .fields
            .iter()
            .position(|f| refs::is_own_id(f) && refs::is_ref_field(f))
        else {
            return;
        };
        let mut buf = Vec::new();
        if t.read_slot(&db, slot, &mut buf).is_err() {
            return;
        }
        let Some(id) = refs::ref_value(&t.desc.fields[k], &buf) else {
            return;
        };
        v.used = None;
        let job = Job::spawn(ctx, tr("где используется"), move |p| {
            refs::where_used(&db, &id, 500, p)
        });
        v.used_job = Some((slot, job));
    }

    /// Shows a record of any table: the table is opened (if it is not the one shown) and the record chosen.
    pub fn jump(&mut self, index: usize, slot: u64) {
        match &mut self.view {
            Some(v) if v.index == index => {
                if v.found.as_ref().is_some_and(|f| !f.contains(&slot)) {
                    v.found = None;
                    v.search.clear();
                }
                v.tab = Tab::Data;
                v.selected = Some(slot);
                v.scroll_to = Some(slot);
            }
            _ => {
                self.view = None;
                self.goto = Some((index, Some(slot)));
            }
        }
    }

    pub fn start_task(&mut self, ctx: &egui::Context, title: &str, f: Work) {
        if self.task.is_some() {
            return;
        }
        self.task = Some(Job::spawn(ctx, title, f));
    }

    /// The look of this frame: the style from the settings, the motion clock, egui's style when they changed.
    pub fn update_look(&mut self, ctx: &egui::Context) {
        let s = &self.settings;
        let kit = ui_kit::styles::by_id(&s.style).unwrap_or_else(ui_kit::styles::liquid_glass);
        let mode = if s.light { Mode::Light } else { Mode::Dark };
        let key = (kit.id.to_string(), s.light, s.minimal);
        let mut look = Look::new(&kit, mode, s.minimal, self.t);
        // the background drifts slowly, about 15 frames a second, and only while the window is in front
        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if s.motion && look.moving() && focused {
            self.t += ctx.input(|i| i.stable_dt).min(0.1);
            look.t = self.t;
            ctx.request_repaint_after_secs(1.0 / 15.0);
        }
        if self.styled.as_ref() != Some(&key) {
            kit::apply_style(ctx, &look);
            self.styled = Some(key);
        }
        kit::set_look(ctx, look.clone());
        self.look = look;
    }

    fn window_title(&mut self, ctx: &egui::Context) {
        let title = match &self.db {
            Some(db) => trf("{} — 1С Читатель", &[&db.path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()]),
            None => tr("1С Читатель").to_string(),
        };
        if title != self.title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.title = title;
        }
    }

    /// The settings to write: what the command line set for this run goes back to the saved value, unless it was
    /// changed in the window since.
    fn to_keep(&self) -> Settings {
        let (s, start, old) = (&self.settings, &self.started, &self.loaded);
        let mut k = s.clone();
        if s.style == start.style {
            k.style = old.style.clone();
        }
        if s.light == start.light {
            k.light = old.light;
        }
        if s.minimal == start.minimal {
            k.minimal = old.minimal;
        }
        if s.motion == start.motion {
            k.motion = old.motion;
        }
        if s.system_frame == start.system_frame {
            k.system_frame = old.system_frame;
        }
        k
    }

    /// Recent files that exist; the disk is asked once per change of the list.
    pub fn recent(&mut self) -> Vec<PathBuf> {
        if self
            .recent_seen
            .as_ref()
            .is_none_or(|(list, _)| *list != self.settings.recent)
        {
            let ok = self
                .settings
                .recent
                .iter()
                .filter(|p| p.exists())
                .cloned()
                .collect();
            self.recent_seen = Some((self.settings.recent.clone(), ok));
        }
        self.recent_seen
            .as_ref()
            .map(|(_, ok)| ok.clone())
            .unwrap_or_default()
    }

    /// Settings are written when they changed and nothing has changed for a second.
    pub fn save_settings(&mut self, ctx: &egui::Context) {
        let id = Id::NULL.with("settings-changed");
        let keep = self.to_keep();
        if keep == self.saved {
            return;
        }
        let now = ctx.input(|i| i.time);
        let since: f64 = ctx.data_mut(|d| *d.get_temp_mut_or(id, now));
        if now - since > 1.0 {
            keep.save();
            self.saved = keep;
            ctx.data_mut(|d| d.remove::<f64>(id));
        } else {
            ctx.request_repaint_after_secs(1.05);
        }
    }

    fn keys(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let o = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        let f = KeyboardShortcut::new(Modifiers::COMMAND, Key::F);
        let k = KeyboardShortcut::new(Modifiers::COMMAND, Key::K);
        if ctx.input_mut(|i| i.consume_shortcut(&o)) {
            self.pick_file(ctx);
        }
        if ctx.input_mut(|i| i.consume_shortcut(&k)) {
            ctx.memory_mut(|m| m.request_focus(side::search_id()));
        }
        if ctx.input_mut(|i| i.consume_shortcut(&f)) {
            let id = if self.view.as_ref().is_some_and(|v| v.tab == Tab::Data) {
                pages::search_id()
            } else {
                side::search_id()
            };
            ctx.memory_mut(|m| m.request_focus(id));
        }
        let free = !self.style_open && !self.filter_open && self.report.is_none();
        if free && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            if let Some(v) = &mut self.view {
                v.selected = None;
            }
        }
    }

    /// The top strip: what is open, the long task, tools, and the window buttons of our own frame.
    fn top_bar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        let own_frame = !self.settings.system_frame && !self.embedded;
        if own_frame {
            frame::drag_area(ui, rect, Id::NULL.with("drag"));
        }
        let inner = rect.shrink2(vec2(GAP + 4.0, 0.0));
        let mut ui = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        // the mark and the name of the file
        let (mark, _) = ui.allocate_exact_size(vec2(28.0, 28.0), egui::Sense::hover());
        ui.painter().add(egui::Shape::Vec(l.kit.accent_fill(
            &ctx,
            mark,
            l.r_ctrl(28.0).min(9.0),
            l.mode,
            0.0,
            l.t,
        )));
        kit::icon(
            ui.painter(),
            mark.center(),
            icons::DATABASE,
            16.0,
            l.on_accent,
        );
        let p = ui.painter().clone();
        let y = rect.center().y;
        let mut x = mark.right() + 12.0;
        x += kit::line(
            &p,
            x,
            y,
            tr("1С Читатель"),
            kit::medium(theme::T_BODY),
            l.text,
            200.0,
        );
        if let Some(db) = &self.db {
            let name = self.source_name.clone().filter(|_| db.is_sources()).unwrap_or_else(|| {
                db.path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            kit::icon(&p, pos2(x + 14.0, y), icons::CHEVRON_RIGHT, 14.0, l.text3);
            x += 28.0;
            x += kit::line(
                &p,
                x,
                y,
                &name,
                kit::sans(theme::T_SMALL),
                l.text2,
                (inner.width() * 0.3).max(120.0),
            );
            x += 10.0 + kit::chip_at(&p, pos2(x + 10.0, y), tr("только чтение"), l.text3);
        }
        // what is painted on the left takes its place, so the right side gets only the room that is left
        let taken = (x + 16.0 - ui.cursor().left()).max(0.0);
        ui.allocate_exact_size(vec2(taken, 1.0), egui::Sense::hover());
        // the pages of the file: its overview and the code of the configuration
        if self.db.as_ref().is_some_and(|d| !d.is_sources()) {
            let overview = self.view.is_none() && !self.code_open;
            if kit::btn(tr("Обзор файла"))
                .icon(icons::GAUGE)
                .ghost()
                .on(overview)
                .tip(tr("Сводка о файле: размер, таблицы, проверка, сохранение .cf"))
                .show(&mut ui)
                .clicked()
            {
                self.view = None;
                self.code_open = false;
                self.goto = None;
            }
            let code = self.view.is_none() && self.code_open;
            if kit::btn(tr("Код конфигурации"))
                .icon(icons::BRACES)
                .ghost()
                .on(code)
                .tip(tr("Модули конфигурации: просмотр и выгрузка в .bsl"))
                .show(&mut ui)
                .clicked()
            {
                self.view = None;
                self.code_open = true;
                self.goto = None;
            }
        }
        // the right side, from the edge inwards
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if own_frame {
                frame::buttons(ui);
                ui.add_space(6.0);
                let (sep, _) = ui.allocate_exact_size(vec2(1.0, 20.0), egui::Sense::hover());
                ui.painter().vline(
                    sep.center().x,
                    sep.y_range(),
                    egui::Stroke::new(1.0, l.hair),
                );
                ui.add_space(6.0);
            }
            // studio: the look is chosen with the Studio's «Mavzu»; the Reader keeps its code editor settings
            if !self.embedded {
                let style_btn = kit::icon_btn(icons::PALETTE, tr("Оформление"))
                    .on(self.style_open)
                    .show(ui);
                if style_btn.clicked() {
                    self.style_open = !self.style_open;
                }
                ui.data_mut(|d| d.insert_temp(Id::NULL.with("style-anchor"), style_btn.rect));
            }
            if self.embedded && self.source_file.is_some() {
                if kit::btn(tr("Создать проект"))
                    .icon(icons::FILE_DOWN)
                    .ghost()
                    .tip(tr("Распаковать файл в рабочую область «Редактора» и править его там"))
                    .show(ui)
                    .clicked()
                {
                    self.want_project = self.source_file.clone();
                }
            }
            if kit::btn(tr("Открыть"))
                .icon(icons::FOLDER_OPEN)
                .ghost()
                .tip(tr("Открыть файл .1CD (Ctrl+O)"))
                .show(ui)
                .clicked()
            {
                self.pick_file(&ctx);
            }
            if let Some(j) = &self.task {
                ui.add_space(8.0);
                if kit::icon_btn(icons::X, tr("Остановить"))
                    .small()
                    .show(ui)
                    .clicked()
                {
                    j.cancel();
                }
                let (bar, _) = ui.allocate_exact_size(vec2(140.0, 4.0), egui::Sense::hover());
                kit::progress(
                    ui,
                    Id::NULL.with("task-progress"),
                    bar,
                    j.progress.fraction(),
                );
                let text = format!("{} · {:.0}%", j.title, j.progress.fraction() * 100.0);
                ui.add(
                    egui::Label::new(
                        egui::RichText::new(text)
                            .font(kit::sans(theme::T_META))
                            .color(l.text2),
                    )
                    .truncate(),
                );
            }
        });
    }

    /// Files dragged over the window.
    fn drop_overlay(&self, ctx: &egui::Context) {
        let hovering = ctx.input(|i| !i.raw.hovered_files.is_empty());
        let a = theme::tween_bool(ctx, Id::NULL.with("drop"), hovering, theme::MENU);
        if a <= 0.001 {
            return;
        }
        let l = &self.look;
        let screen = ctx.content_rect();
        let mut p = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Tooltip,
            Id::NULL.with("drop-layer"),
        ));
        p.rect_filled(screen, 0.0, theme::alpha(l.bg, 0.72 * a));
        let card = Rect::from_center_size(screen.center(), vec2(360.0, 180.0) * (0.96 + 0.04 * a));
        p.set_opacity(a);
        kit::float_surface(&p, &self.fx, card, l.r_panel(), 1.0);
        let stroke = egui::Stroke::new(1.5, theme::alpha(l.accent, 0.7));
        p.rect_stroke(
            card.shrink(10.0),
            (l.r_panel() - 10.0).max(4.0),
            stroke,
            egui::StrokeKind::Inside,
        );
        kit::icon(
            &p,
            card.center() - vec2(0.0, 24.0),
            icons::DOWNLOAD,
            32.0,
            l.accent,
        );
        let text = tr("Отпустите, чтобы открыть");
        p.text(
            card.center() + vec2(0.0, 26.0),
            egui::Align2::CENTER_CENTER,
            text,
            kit::medium(theme::T_BODY),
            l.text,
        );
    }
}

impl App {
    /// studio: the Reader drawn into `full` (the section of the Studio window); the host has drawn the background
    /// and called [`App::update_look`] this frame.
    pub fn show(&mut self, ui: &mut egui::Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        self.poll(&ctx);
        self.body(ui, full);
        self.report_modal(&ctx);
        self.editor_settings(&ctx);
        self.drop_overlay(&ctx);
        self.save_settings(&ctx);
    }

    /// Work in the background goes on while another section is shown: its results are taken here.
    pub fn poll_background(&mut self, ctx: &egui::Context) {
        self.poll(ctx);
    }

    /// Opens `path` (a .1CD file); `table` and `record`: then that table and record (for scripted screenshots).
    pub fn open_at(&mut self, ctx: &egui::Context, path: PathBuf, table: Option<String>, record: Option<u64>) {
        self.open(ctx, path);
        let db = self.db.clone();
        self.goto = table.zip(db).and_then(|(name, db)| {
            let i = db.tables.iter().position(|t| t.name.eq_ignore_ascii_case(&name))?;
            Some((i, record))
        });
    }

    /// The top strip and the body (the welcome page, or the tables and a table) in `full`.
    fn body(&mut self, ui: &mut egui::Ui, full: Rect) {
        let ctx = ui.ctx().clone();
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        if let Some(p) = dropped.into_iter().next() {
            self.open(&ctx, p);
        }
        self.keys(&ctx);
        let l = self.look.clone();
        let top = Rect::from_min_size(full.min, vec2(full.width(), TOP));
        let body = Rect::from_min_max(
            pos2(full.left() + GAP, top.bottom()),
            full.max - vec2(GAP, GAP),
        );
        self.top_bar(ui, top);

        if let Some(m) = self.mxl.as_mut() {
            kit::panel(ui.painter(), &self.fx, body);
            let mut child = ui.new_child(UiBuilder::new().max_rect(body.shrink(theme::S4)).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(body);
            m.show(&mut child, &l);
            if m.close {
                self.mxl = None;
            }
        } else if let Some(dt) = self.dt.as_mut() {
            kit::panel(ui.painter(), &self.fx, body);
            let mut child = ui.new_child(UiBuilder::new().max_rect(body.shrink(theme::S4)).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(body);
            dt.show(&mut child, &l, &mut self.toasts);
            if dt.close {
                self.dt = None;
            }
        } else if let Some(log) = self.log.as_mut() {
            kit::panel(ui.painter(), &self.fx, body);
            let mut child = ui.new_child(UiBuilder::new().max_rect(body.shrink(theme::S4)).layout(egui::Layout::top_down(egui::Align::Min)));
            child.set_clip_rect(body);
            log.show(&mut child, &l, &mut self.toasts);
            if log.close {
                self.log = None;
            }
        } else if self.db.is_none() {
            let mut child = ui.new_child(UiBuilder::new().max_rect(body));
            self.welcome(&mut child, body);
        } else {
            let max = (body.width() * 0.45).max(240.0);
            // the code of the configuration is a section of its own: its tree takes the place of the tables
            let code = self.view.is_none() && self.code_open;
            let width = if code {
                if self.code.side_w < 1.0 {
                    self.code.side_w = 360.0;
                }
                &mut self.code.side_w
            } else {
                &mut self.settings.sidebar
            };
            let w = width.clamp(220.0, max);
            let side = Rect::from_min_size(body.min, vec2(w, body.height()));
            let content = Rect::from_min_max(pos2(side.right() + GAP, body.top()), body.max);
            if code {
                self.code_side(ui, side);
                side::splitter(ui, &mut self.code.side_w, side, max, &l);
            } else {
                self.sidebar(ui, side);
                side::splitter(ui, &mut self.settings.sidebar, side, max, &l);
            }
            self.content(ui, content);
        }
    }

    /// studio: what `on_exit` does, for the host window.
    pub fn exit(&mut self, gl: Option<&eframe::glow::Context>) {
        let keep = self.to_keep();
        if keep != self.saved {
            keep.save();
        }
        if let Some(gl) = gl {
            self.fx.destroy(gl);
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.update_look(&ctx);
        self.poll(&ctx);
        self.window_title(&ctx);
        let full = ctx.content_rect();
        let l = self.look.clone();
        // the background of the style
        let bg = ctx.layer_painter(egui::LayerId::background());
        bg.add(egui::Shape::Vec(l.kit.backdrop(&ctx, full, l.mode, l.t)));
        self.body(ui, full);

        // things that float over the window
        self.style_popover(&ctx);
        self.report_modal(&ctx);
        self.editor_settings(&ctx);
        self.toasts.show(&ctx, &self.fx);
        self.drop_overlay(&ctx);
        if !self.settings.system_frame {
            frame::resize_edges(ui, full);
            frame::round_corners(&ctx, &l);
        }
        // the frame of the system is switched in place, without a restart
        if self.settings.system_frame != self.frame_shown {
            self.frame_shown = self.settings.system_frame;
            ctx.send_viewport_cmd(egui::ViewportCommand::Decorations(self.frame_shown));
        }
        self.save_settings(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        egui::Rgba::from(self.look.bg).to_array()
    }

    fn on_exit(&mut self, gl: Option<&eframe::glow::Context>) {
        self.exit(gl);
    }
}

/// studio: where a .cf/.cfe/.epf/.erf is unpacked to XML: the cache of the user, by the file's path, size and
/// time (a changed file is unpacked again).
pub fn unpack_dir(path: &std::path::Path) -> PathBuf {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut h);
    if let Ok(m) = std::fs::metadata(path) {
        m.len().hash(&mut h);
        m.modified().ok().hash(&mut h);
    }
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    dirs::cache_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join("1C_Studio")
        .join("sources")
        .join(format!("{stem}-{:016x}", h.finish()))
}
