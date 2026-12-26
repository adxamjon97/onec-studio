//! «Редактор»: a workspace as in 1C:EDT. On the left the projects of the workspace folder (configurations,
//! extensions, external processors and reports; XML dumps and EDT projects) with their modules; in the
//! middle the open modules as tabs (colours, find and replace, undo with Ctrl+Z / Ctrl+Shift+Z); under
//! them the remarks of the check as you type (bsl-check); on the right the project, its build and the
//! procedures of the module. «Собрать проект» (Ctrl+B) makes the .cf/.cfe/.epf/.erf with our converter in a
//! child process (`1studio convert …`), no 1C, no Java. The logic is in [`crate::workspace`].

use crate::app::Studio;
use crate::config::Section;
use crate::proc::{self, ChildJob};
use crate::task::Task;
use crate::widgets::{self, Row, id};
use crate::complete::{self, Cand, CandKind, ProjectIndex, Sig, Target};
use crate::formedit;
use crate::formxml;
use crate::querybuild::{self as qb, Agg, JoinKind, Query};
use crate::git;
use crate::synhelp::{self, Help, Page};
use crate::workspace::{self, Kind, Module, Project, Tabs, Text, ViewEdit};
use eframe::egui::{self, Key, Modifiers, Rect, Sense, Stroke, TextFormat, UiBuilder, pos2, vec2};
use eframe::egui::text::{CCursor, CCursorRange, LayoutJob};
use onec_convert::api::Finding;
use onec_reader_ui::editor::{self, Palette};
use onec_reader_ui::formview;
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::theme::{GAP, T_META, T_SMALL, TOP, alpha};
use onec_reader_ui::{icons, kit};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::Arc;
use std::path::{Path, PathBuf};

/// The pause after the last key before the module is checked again.
const CHECK_PAUSE: f64 = 0.35;

/// An open module.
pub struct Doc {
    pub path: PathBuf,
    /// The project it belongs to (its root).
    pub project: PathBuf,
    pub title: String,
    pub text: String,
    /// The text as it is in the file (BOM, line ends).
    file: Text,
    saved: String,
    pub findings: Vec<Finding>,
    /// Edits so far and the edit the findings belong to.
    edits: u64,
    checked: u64,
    edited_at: f64,
    check: Option<(u64, Task<Vec<Finding>>)>,
    /// Go to this line (from 1) on the next frame.
    goto: Option<usize>,
    /// Show this match of the search on the next frame (the cursor goes there; the focus stays in the search).
    select: Option<std::ops::Range<usize>>,
    /// The match of the search shown now.
    current: Option<std::ops::Range<usize>>,
    /// Folded blocks: their first lines (from 0).
    pub folds: BTreeSet<usize>,
    /// The blocks that can fold (first line → last), for the edit they were found on.
    blocks: Option<(u64, Arc<HashMap<usize, usize>>)>,
    /// The folds changed: the undo of the text starts anew (it keeps texts of the old view).
    refold: bool,
    /// The cursor in the whole text (a byte), as last seen; the query builder asked at it.
    cursor: Option<usize>,
    want_query: bool,
    /// «Расставить УНИЧТОЖИТЬ» in the query at the cursor.
    want_destroys: bool,
    /// The form of a form module (its Form.xml), and whether the form is shown instead of the module.
    pub form: Option<FormDoc>,
    pub show_form: bool,
    /// The text in colours, kept while it is the same.
    colored: editor::ColoredCache,
    /// «Magic» at work: the edit it started from and the aligned text.
    magic: Option<(u64, Task<String>)>,
    /// Completion: open (typing goes on narrowing it), its list, the chosen row, a row clicked with the mouse.
    auto: bool,
    forced: bool,
    pop: Vec<Cand>,
    pop_sel: usize,
    pop_click: Option<usize>,
    pop_key: Option<(u64, usize)>,
    /// The hint of the call the cursor is in, for the edit and place it was found on.
    hint: Option<(Sig, usize)>,
    hint_key: Option<(u64, usize)>,
}

/// The form of an open form module: `Forms/<Имя>/Ext/Form.xml` next to `Ext/Form/Module.bsl`, or in an EDT
/// project `Forms/<Имя>/Form.form` next to `Module.bsl` (edited as the text of its Form.xml, written back).
pub struct FormDoc {
    pub path: PathBuf,
    file: Text,
    /// An EDT form: the project's `src` and the form's path under it.
    edt: Option<(PathBuf, String)>,
    pub text: String,
    saved: String,
    pub form: formxml::Form,
    /// The element chosen in the tree (its name).
    pub selected: Option<String>,
    /// The title being typed for the chosen element.
    title: String,
    pages: formview::Pages,
    undo: Vec<String>,
    redo: Vec<String>,
    /// The attributes of the object the form edits (from the object's XML), as `Объект.<Имя>`.
    obj_attrs: Vec<formedit::Attr>,
    /// The tab of the properties: 0 properties, 1 events, 2 commands of the form.
    tab: u8,
    /// The name of a new command being typed.
    new_cmd: String,
}

impl FormDoc {
    pub fn open(module: &Path) -> Option<FormDoc> {
        let form_dir = module.parent()?;
        if module.file_name()? != "Module.bsl" {
            return None;
        }
        if form_dir.join("Form.form").is_file() {
            return Self::open_edt(&form_dir.join("Form.form")).ok();
        }
        if form_dir.file_name()? != "Form" {
            return None;
        }
        let path = form_dir.parent()?.join("Form.xml");
        let file = Text::read(&path).ok()?;
        let form = formxml::parse(&file.text);
        // Catalogs/X/Forms/F/Ext/Form.xml → Catalogs/X.xml (an EDT project: Catalogs/X/X.mdo is not read)
        let obj_dir = form_dir.parent()?.parent()?.parent()?.parent()?;
        let obj_xml = obj_dir.parent().map(|p| p.join(format!("{}.xml", obj_dir.file_name().unwrap_or_default().to_string_lossy())));
        let obj_attrs = obj_xml.and_then(|x| std::fs::read_to_string(x).ok()).map(|x| formedit::object_attributes(x.trim_start_matches('\u{feff}'))).unwrap_or_default();
        Some(FormDoc { path, text: file.text.clone(), saved: file.text.clone(), file, edt: None, form, selected: None, title: String::new(), pages: Default::default(), undo: vec![], redo: vec![], obj_attrs, tab: 0, new_cmd: String::new() })
    }

    /// A form of an EDT project: `src/Catalogs/X/Forms/F/Form.form`; the object's attributes from `Catalogs/X/X.mdo`.
    pub fn open_edt(path: &Path) -> Result<FormDoc, String> {
        let src = path.ancestors().find(|a| a.file_name().is_some_and(|n| n == "src")).ok_or_else(|| tr("форма не в папке src проекта EDT").to_string())?;
        let rel = path.strip_prefix(src).map_err(|e| e.to_string())?.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        let xml = onec_convert::api::edt_form_xml(src, &rel).map_err(|e| e.to_string())?;
        let file = Text::parse(xml.as_bytes());
        let form = formxml::parse(&file.text);
        // Forms/F/Form.form → the object's folder → <Имя>.mdo
        let obj_dir = path.parent().and_then(Path::parent).and_then(Path::parent);
        let mdo = obj_dir.and_then(|d| Some(d.join(format!("{}.mdo", d.file_name()?.to_string_lossy()))));
        let obj_attrs = mdo.and_then(|m| std::fs::read_to_string(m).ok()).map(|t| formedit::mdo_attributes(&crate::typing::mdo_meta(&t))).unwrap_or_default();
        Ok(FormDoc { path: path.to_path_buf(), text: file.text.clone(), saved: file.text.clone(), file, edt: Some((src.to_path_buf(), rel)), form, selected: None, title: String::new(), pages: Default::default(), undo: vec![], redo: vec![], obj_attrs, tab: 0, new_cmd: String::new() })
    }

    /// The form is of an EDT project (Form.form).
    pub fn is_edt(&self) -> bool {
        self.edt.is_some()
    }

    pub fn dirty(&self) -> bool {
        self.text != self.saved
    }

    /// A new text of the form, the old one kept for «Отменить».
    pub fn set(&mut self, text: String) {
        self.undo.push(std::mem::replace(&mut self.text, text));
        self.redo.clear();
        self.form = formxml::parse(&self.text);
    }

    pub fn undo(&mut self) -> bool {
        let Some(t) = self.undo.pop() else { return false };
        self.redo.push(std::mem::replace(&mut self.text, t));
        self.form = formxml::parse(&self.text);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(t) = self.redo.pop() else { return false };
        self.undo.push(std::mem::replace(&mut self.text, t));
        self.form = formxml::parse(&self.text);
        true
    }

    fn save(&mut self) -> Result<(), String> {
        match &self.edt {
            Some((src, rel)) => {
                let bytes = onec_convert::api::edt_form_from_xml(src, rel, &self.text).map_err(|e| format!("{}: {e}", self.path.display()))?;
                // a new file beside, then one rename: the form is never half written
                let tmp = self.path.with_extension("form.new");
                std::fs::write(&tmp, &bytes).and_then(|_| std::fs::rename(&tmp, &self.path)).map_err(|e| format!("{}: {e}", self.path.display()))?;
            }
            None => self.file.write(&self.path, &self.text).map_err(|e| format!("{}: {e}", self.path.display()))?,
        }
        self.saved = self.text.clone();
        Ok(())
    }
}

impl Doc {
    pub fn open(path: &Path, project: &Path, title: String) -> Result<Doc, String> {
        let file = Text::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
        Ok(Doc {
            path: path.to_path_buf(),
            project: project.to_path_buf(),
            title,
            text: file.text.clone(),
            saved: file.text.clone(),
            file,
            findings: vec![],
            edits: 1,
            checked: 0,
            edited_at: 0.0,
            check: None,
            goto: None,
            select: None,
            current: None,
            folds: BTreeSet::new(),
            blocks: None,
            refold: false,
            cursor: None,
            want_query: false,
            want_destroys: false,
            form: FormDoc::open(path),
            show_form: false,
            colored: Default::default(),
            magic: None,
            auto: false,
            forced: false,
            pop: vec![],
            pop_sel: 0,
            pop_click: None,
            pop_key: None,
            hint: None,
            hint_key: None,
        })
    }

    pub fn dirty(&self) -> bool {
        self.text != self.saved || self.form.as_ref().is_some_and(FormDoc::dirty)
    }

    /// Writes the module and its form, whichever changed.
    pub fn save(&mut self) -> Result<(), String> {
        if self.text != self.saved {
            self.file.write(&self.path, &self.text).map_err(|e| format!("{}: {e}", self.path.display()))?;
            self.saved = self.text.clone();
        }
        if let Some(f) = self.form.as_mut().filter(|f| f.dirty()) {
            f.save()?;
        }
        Ok(())
    }

    fn edit_id(&self) -> egui::Id {
        egui::Id::unique(("editor-text", &self.path))
    }

    /// Starts the check when the text has rested for a moment; takes its result.
    fn poll_check(&mut self, ctx: &egui::Context) {
        if let Some((n, t)) = self.check.as_mut()
            && let Some(r) = t.poll() {
                if let Ok(mut f) = r {
                    // errors first, then by place
                    f.sort_by_key(|x| (!x.error, x.line, x.col));
                    self.findings = f;
                }
                self.checked = *n;
                self.check = None;
            }
        if self.check.is_none() && self.edits != self.checked {
            let now = ctx.input(|i| i.time);
            if now - self.edited_at >= CHECK_PAUSE {
                let (path, text) = (self.path.display().to_string(), self.text.clone());
                let n = self.edits;
                self.check = Some((n, Task::spawn("check", crate::task::repainter(ctx), move |_| {
                    let t = std::time::Instant::now();
                    let found = onec_convert::api::check_module(&path, &text);
                    // STUDIO_FRAMES=1: how long the check of the module took (it runs beside the frames)
                    if std::env::var_os("STUDIO_FRAMES").is_some() {
                        eprintln!("module check: {:.1} ms, {} lines, {} findings", t.elapsed().as_secs_f64() * 1000.0, text.lines().count(), found.len());
                    }
                    Ok(found)
                })));
            } else {
                ctx.request_repaint_after_secs((CHECK_PAUSE - (now - self.edited_at)) as f32 + 0.01);
            }
        }
    }
}

#[derive(Default)]
pub struct FindBar {
    pub open: bool,
    pub text: String,
    pub with: String,
    pub case: bool,
    /// The match shown (index into the matches of the text).
    pub at: usize,
    focus: bool,
}

pub struct Build {
    pub project: PathBuf,
    pub name: String,
    pub out: PathBuf,
    pub job: ChildJob,
}

pub struct Editor {
    pub ws: String,
    pub projects: Vec<Project>,
    /// The modules of each project (read when its tree is first opened).
    mods: Vec<Option<Vec<Module>>>,
    scanned: Option<PathBuf>,
    /// Open nodes of the tree: `<project root>`, `<root>|<class>`, `<root>|<class>|<object>`.
    open: HashSet<String>,
    pub selected: Option<usize>,
    pub tabs: Tabs<Doc>,
    pub filter: String,
    pub find: FindBar,
    pub build: Option<Build>,
    /// The last build: project root, result text, ok.
    pub last_build: Option<(PathBuf, String, bool)>,
    pub import: Option<(PathBuf, ChildJob)>,
    /// A tab asked to close with unsaved changes.
    confirm_close: Option<usize>,
    /// The syntax helper of the installed platform: completion, hints of parameters, F1.
    pub help: HelpState,
    /// What each project offers to completion (common modules, metadata), by its root; read in the background.
    index: HashMap<PathBuf, Arc<ProjectIndex>>,
    index_job: Option<(PathBuf, Task<ProjectIndex>)>,
    /// The page of the help F1 opened.
    pub f1: Option<Page>,
    /// The query builder, open over the module.
    pub query: Option<QueryDlg>,
    /// The panel «Изменения»: git of the current project.
    pub git: git::View,
    /// «Загрузить в базу»: the confirmation and the work (ED-7).
    pub load: Option<crate::sec_load::LoadDlg>,
    /// «Новый объект» / «Заимствовать из конфигурации» (ED-6).
    pub objects: Option<crate::sec_objects::ObjDlg>,
}

pub enum HelpState {
    Idle,
    Loading(Task<Arc<Help>>),
    Ready(Arc<Help>),
    Missing,
}

/// The workspace folder: the setting, else `~/1c-workspace`.
pub fn workspace_dir(setting: &str) -> PathBuf {
    if !setting.trim().is_empty() {
        return PathBuf::from(setting.trim());
    }
    dirs::home_dir().unwrap_or_else(std::env::temp_dir).join("1c-workspace")
}

impl Editor {
    pub fn new(ws: &str) -> Editor {
        Editor {
            ws: workspace_dir(ws).display().to_string(),
            projects: vec![],
            mods: vec![],
            scanned: None,
            open: HashSet::new(),
            selected: None,
            tabs: Tabs::default(),
            filter: String::new(),
            find: FindBar::default(),
            build: None,
            last_build: None,
            import: None,
            confirm_close: None,
            help: HelpState::Idle,
            index: HashMap::new(),
            index_job: None,
            f1: None,
            query: None,
            git: git::View::default(),
            load: None,
            objects: None,
        }
    }

    pub fn busy(&mut self) -> bool {
        self.build.as_mut().is_some_and(|b| b.job.running()) || self.import.as_mut().is_some_and(|(_, j)| j.running())
    }

    fn root(&self) -> PathBuf {
        PathBuf::from(self.ws.trim())
    }

    /// Reads the projects of the workspace again (the open tree nodes stay).
    pub fn rescan(&mut self) {
        let root = self.root();
        self.projects = workspace::scan(&root);
        self.mods = vec![None; self.projects.len()];
        self.scanned = Some(root);
        if self.selected.is_some_and(|i| i >= self.projects.len()) {
            self.selected = None;
        }
        if self.projects.len() == 1 {
            self.open.insert(key(&self.projects[0].root, &[]));
        }
    }

    fn modules(&mut self, i: usize) -> &[Module] {
        if self.mods.len() != self.projects.len() {
            self.mods = vec![None; self.projects.len()];
        }
        if self.mods[i].is_none() {
            self.mods[i] = Some(self.projects[i].modules());
        }
        self.mods[i].as_deref().unwrap_or(&[])
    }

    /// Opens the tree down to an object: the project, its class folder, the object.
    pub fn open_branch(&mut self, project: usize, folder: &str, object: &str) {
        let root = self.projects[project].root.clone();
        self.open.insert(key(&root, &[]));
        self.open.insert(key(&root, &[folder]));
        self.open.insert(key(&root, &[folder, object]));
    }

    /// The project of the open tab, else the one chosen in the tree.
    pub fn current_project(&self) -> Option<usize> {
        if let Some(d) = self.tabs.get()
            && let Some(i) = self.projects.iter().position(|p| p.root == d.project) {
                return Some(i);
            }
        self.selected
    }

    /// Opens a module file as a tab (`--open`, for scripted checks): its project is the project of the workspace
    /// it lies in, else its own folder.
    pub fn open_file(&mut self, path: &Path) -> Result<(), String> {
        if self.tabs.items.iter().any(|d| d.path == path) {
            self.tabs.open_existing(|d| d.path == path);
            return Ok(());
        }
        let project = self.projects.iter().map(|p| p.root.clone()).find(|r| path.starts_with(r));
        let project = project.or_else(|| path.parent().map(Path::to_path_buf)).unwrap_or_default();
        let title = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let d = Doc::open(path, &project, title)?;
        self.tabs.open(d, |d| d.path == path);
        Ok(())
    }

    /// Opens a module as a tab (or shows its tab).
    pub fn open_module(&mut self, project: usize, m: &Module) -> Result<(), String> {
        let p = &self.projects[project];
        let title = module_title(m);
        if self.tabs.items.iter().any(|d| d.path == m.path) {
            self.tabs.open_existing(|d| d.path == m.path);
            return Ok(());
        }
        let d = Doc::open(&m.path, &p.root, title)?;
        self.tabs.open(d, |d| d.path == m.path);
        self.selected = Some(project);
        Ok(())
    }

    pub fn help(&self) -> Option<Arc<Help>> {
        match &self.help {
            HelpState::Ready(h) => Some(h.clone()),
            _ => None,
        }
    }

    /// Saves every changed module of a project; how many were saved.
    pub fn save_project(&mut self, root: &Path) -> Result<usize, String> {
        self.index.remove(root);
        let mut n = 0;
        for d in self.tabs.items.iter_mut().filter(|d| d.project == root && d.dirty()) {
            d.save()?;
            n += 1;
        }
        Ok(n)
    }

    /// Starts the build of project `i` (its changed modules are saved first).
    pub fn start_build(&mut self, ctx: &egui::Context, i: usize) -> Result<usize, String> {
        let p = self.projects[i].clone();
        let saved = self.save_project(&p.root)?;
        let ws = self.root();
        let out = p.output(&ws);
        std::fs::create_dir_all(out.parent().unwrap_or(&ws)).map_err(|e| e.to_string())?;
        let job = ChildJob::spawn(&p.conversion(), None, p.build_args(&ws), crate::task::repainter(ctx));
        self.build = Some(Build { project: p.root.clone(), name: p.name.clone(), out, job });
        Ok(saved)
    }

    /// «Создать проект из файла»: unpacks a .cf/.cfe/.epf/.erf into the workspace.
    pub fn start_import(&mut self, ctx: &egui::Context, file: &Path) -> Result<PathBuf, String> {
        let ws = self.root();
        std::fs::create_dir_all(&ws).map_err(|e| format!("{}: {e}", ws.display()))?;
        let (dir, dst) = workspace::import_plan(file, &ws).ok_or_else(|| tr("Нужен файл .cf, .cfe, .epf или .erf").to_string())?;
        let args = vec!["convert".to_string(), dir.clone(), file.display().to_string(), dst.display().to_string()];
        self.import = Some((dst.clone(), ChildJob::spawn(&dir, None, args, crate::task::repainter(ctx))));
        Ok(dst)
    }
}

impl<T> Tabs<T> {
    fn open_existing(&mut self, same: impl Fn(&T) -> bool) {
        if let Some(i) = self.items.iter().position(same) {
            self.active = i;
        }
    }
}

fn key(root: &Path, rest: &[&str]) -> String {
    let mut k = root.display().to_string();
    for r in rest {
        k.push('|');
        k.push_str(r);
    }
    k
}

/// The name of a folder of classes in the tree.
pub fn class_title(class: &str) -> String {
    let t = match class {
        "Configuration" => tr("Конфигурация"),
        "CommonModules" => tr("Общие модули"),
        "Catalogs" => tr("Справочники"),
        "Documents" => tr("Документы"),
        "DataProcessors" | "ExternalDataProcessors" => tr("Обработки"),
        "Reports" | "ExternalReports" => tr("Отчёты"),
        "InformationRegisters" => tr("Регистры сведений"),
        "AccumulationRegisters" => tr("Регистры накопления"),
        "AccountingRegisters" => tr("Регистры бухгалтерии"),
        "CalculationRegisters" => tr("Регистры расчёта"),
        "Enums" => tr("Перечисления"),
        "CommonForms" => tr("Общие формы"),
        "CommonCommands" => tr("Общие команды"),
        "ExchangePlans" => tr("Планы обмена"),
        "ChartsOfCharacteristicTypes" => tr("Планы видов характеристик"),
        "ChartsOfAccounts" => tr("Планы счетов"),
        "ChartsOfCalculationTypes" => tr("Планы видов расчёта"),
        "BusinessProcesses" => tr("Бизнес-процессы"),
        "Tasks" => tr("Задачи"),
        "Constants" => tr("Константы"),
        "DocumentJournals" => tr("Журналы документов"),
        "HTTPServices" => tr("HTTP-сервисы"),
        "WebServices" => tr("Веб-сервисы"),
        "SettingsStorages" => tr("Хранилища настроек"),
        "FilterCriteria" => tr("Критерии отбора"),
        other => return other.to_string(),
    };
    t.to_string()
}

/// The name of a module in the tree and on its tab.
pub fn part_title(m: &Module) -> String {
    if let Some((k, name)) = m.part_name() {
        return match k {
            "Form" => trf("Форма {}", &[&name]),
            _ => trf("Команда {}", &[&name]),
        };
    }
    let t = match m.part.as_str() {
        "ObjectModule" => tr("Модуль объекта"),
        "ManagerModule" => tr("Модуль менеджера"),
        "RecordSetModule" => tr("Модуль набора записей"),
        "ValueManagerModule" => tr("Модуль менеджера значения"),
        "Module" => tr("Модуль"),
        "CommandModule" => tr("Модуль команды"),
        "ManagedApplicationModule" => tr("Модуль управляемого приложения"),
        "OrdinaryApplicationModule" => tr("Модуль обычного приложения"),
        "SessionModule" => tr("Модуль сеанса"),
        "ExternalConnectionModule" => tr("Модуль внешнего соединения"),
        other => return other.to_string(),
    };
    t.to_string()
}

fn module_title(m: &Module) -> String {
    if m.object.is_empty() { part_title(m) } else { format!("{} · {}", m.object, part_title(m)) }
}

pub fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Configuration => tr("конфигурация"),
        Kind::Extension => tr("расширение"),
        Kind::Processor => tr("обработка"),
        Kind::Report => tr("отчёт"),
    }
}

fn kind_glyph(k: Kind) -> char {
    match k {
        Kind::Configuration => icons::DATABASE,
        Kind::Extension => icons::LAYERS,
        Kind::Processor => icons::FILE_TEXT,
        Kind::Report => icons::FILE_SPREADSHEET,
    }
}

fn char_index(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

impl Studio {
    pub fn poll_editor(&mut self, ctx: &egui::Context) {
        let e = &mut self.editor;
        // the syntax helper and what the project offers, read in the background once a module is open
        if !e.tabs.items.is_empty() {
            match &mut e.help {
                HelpState::Idle => {
                    e.help = match synhelp::find_hbk() {
                        Some(f) => HelpState::Loading(Task::spawn("help", crate::task::repainter(ctx), move |_| Help::load(&f).map(Arc::new).map_err(|e| e.to_string()))),
                        None => HelpState::Missing,
                    }
                }
                HelpState::Loading(t) => {
                    if let Some(r) = t.poll() {
                        e.help = match r {
                            Ok(h) => HelpState::Ready(h),
                            Err(_) => HelpState::Missing,
                        };
                    }
                }
                _ => {}
            }
        }
        if let Some((root, t)) = e.index_job.as_mut()
            && let Some(r) = t.poll() {
                e.index.insert(root.clone(), Arc::new(r.unwrap_or_default()));
                e.index_job = None;
            }
        if e.index_job.is_none() {
            let want = e.tabs.get().map(|d| d.project.clone()).filter(|r| !e.index.contains_key(r));
            if let Some(p) = want.and_then(|r| e.projects.iter().find(|p| p.root == r).cloned()) {
                let root = p.root.clone();
                e.index_job = Some((root, Task::spawn("index", crate::task::repainter(ctx), move |_| Ok(ProjectIndex::scan(&p, &p.modules())))));
            }
        }
        for d in e.tabs.items.iter_mut() {
            d.poll_check(ctx);
        }
        if let Some(b) = e.build.as_mut()
            && let Some(code) = b.job.end_once() {
                let took = proc::duration_text(b.job.elapsed());
                let ok = code == 0 && b.out.is_file();
                let text = if ok {
                    let size = std::fs::metadata(&b.out).map(|m| m.len()).unwrap_or(0);
                    trf("{} · {} КБ · {}", &[&b.out.display(), &(size / 1024).max(1), &took])
                } else {
                    let last = b.job.lines_from(0).into_iter().rev().find(|l| !l.text.trim().is_empty()).map(|l| l.text).unwrap_or_default();
                    trf("код {}: {}", &[&code, &last])
                };
                let (root, name) = (b.project.clone(), b.name.clone());
                e.last_build = Some((root, text.clone(), ok));
                if ok {
                    self.toast_ok(ctx, &trf("Проект «{}» собран", &[&name]), text);
                } else {
                    self.toast_bad(ctx, &trf("Проект «{}» не собрался", &[&name]), text);
                }
            }
        let e = &mut self.editor;
        if let Some((dst, j)) = e.import.as_mut()
            && let Some(code) = j.end_once() {
                let dst = dst.clone();
                if code == 0 {
                    e.import = None;
                    e.rescan();
                    if let Some(i) = e.projects.iter().position(|p| p.root == dst) {
                        e.selected = Some(i);
                        e.open.insert(key(&dst, &[]));
                    }
                    self.toast_ok(ctx, tr("Проект создан"), dst.display().to_string());
                } else {
                    let last = j.lines_from(0).into_iter().rev().find(|l| !l.text.trim().is_empty()).map(|l| l.text).unwrap_or_default();
                    e.import = None;
                    self.toast_bad(ctx, tr("Проект не создан"), trf("код {}: {}", &[&code, &last]));
                }
            }
    }

    /// «Создать проект из файла» from elsewhere (the Reader): unpack and show the section.
    pub fn import_project(&mut self, ctx: &egui::Context, file: PathBuf) {
        match self.editor.start_import(ctx, &file) {
            Ok(dst) => {
                self.cfg.section = Section::Editor;
                self.toast_info(ctx, tr("Создаю проект"), trf("{} → {}", &[&file.display(), &dst.display()]));
            }
            Err(e) => self.toast_bad(ctx, tr("Проект не создан"), e),
        }
    }

    fn editor_keys(&mut self, ctx: &egui::Context) {
        let cmd = Modifiers::COMMAND;
        let (save, build, find, close, filter) = ctx.input_mut(|i| {
            (
                i.consume_key(cmd, Key::S),
                i.consume_key(cmd, Key::B),
                i.consume_key(cmd, Key::F),
                i.consume_key(cmd, Key::W),
                i.consume_key(cmd, Key::P),
            )
        });
        if save {
            self.editor_save(ctx);
        }
        if build {
            self.editor_build(ctx);
        }
        if find {
            self.editor.find.open = true;
            self.editor.find.focus = true;
        }
        if close {
            let i = self.editor.tabs.active;
            self.editor_close(i);
        }
        if filter {
            ctx.memory_mut(|m| m.request_focus(id("editor-filter").with("field")));
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && self.editor.find.open {
            self.editor.find.open = false;
        }
    }

    fn editor_save(&mut self, ctx: &egui::Context) {
        if let Some(root) = self.editor.tabs.get().map(|d| d.project.clone()) {
            self.editor.index.remove(&root);
        }
        let Some(d) = self.editor.tabs.get_mut() else { return };
        match d.save() {
            Ok(()) => {
                let t = d.title.clone();
                self.toast_ok(ctx, tr("Сохранено"), t);
            }
            Err(e) => self.toast_bad(ctx, tr("Не сохранилось"), e),
        }
        if let Some(p) = self.editor.git.project.clone() {
            self.editor.git.load(&p);
        }
    }

    /// «Изменения»: the changed files of the project, the difference of one, the commit of the checked ones, the last commits.
    fn editor_git(&mut self, ui: &mut egui::Ui, fx: &onec_reader_ui::fx::Fx, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let mut u = widgets::card(ui, fx, rect);
        let g = &mut self.editor.git;
        let list_w = (rect.width() * 0.4).clamp(300.0, 420.0);
        let inner = u.available_rect_before_wrap();
        let left = Rect::from_min_size(inner.min, vec2(list_w, inner.height()));
        let right = Rect::from_min_max(pos2(left.right() + GAP, inner.top()), inner.max);
        let mut act: Option<GitAct> = None;
        // the changes, the message, the commits
        let mut lu = u.new_child(UiBuilder::new().max_rect(left));
        lu.horizontal(|ui| {
            widgets::title(ui, tr("Изменения"));
            kit::chip(ui, &format!("⎇ {}", g.branch), l.accent);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::REFRESH_CW, tr("Прочитать заново")).small().show(ui).clicked() {
                    act = Some(GitAct::Reload);
                }
                ui.label(egui::RichText::new(trf("файлов {}", &[&g.changes.len()])).font(kit::sans(T_META)).color(l.text3));
            });
        });
        lu.add_space(4.0);
        if let Some(e) = &g.error {
            lu.add(egui::Label::new(egui::RichText::new(e).font(kit::sans(T_META)).color(l.bad)).wrap());
        }
        let list_h = (left.height() * 0.42).max(120.0);
        egui::ScrollArea::vertical().id_salt("git-changes").max_height(list_h).auto_shrink([false, true]).show(&mut lu, |ui| {
            if g.changes.is_empty() {
                widgets::note(ui, tr("Изменений нет: проект как в последней фиксации"));
            }
            for c in g.changes.clone() {
                let on = g.selected.as_deref() == Some(c.path.as_str());
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
                let p = ui.painter();
                if on {
                    p.rect_filled(r, 6.0, alpha(l.accent, 0.16));
                } else if resp.hovered() {
                    p.rect_filled(r, 6.0, alpha(l.text, 0.05));
                }
                // the check box: is the file in the commit
                let bx = Rect::from_center_size(pos2(r.left() + 14.0, r.center().y), vec2(14.0, 14.0));
                let checked = g.checked.contains(&c.path);
                if checked {
                    p.rect_filled(bx, 3.0, l.accent);
                    kit::icon(p, bx.center(), icons::CHECK, 11.0, l.bg);
                } else {
                    p.rect_stroke(bx, 3.0, Stroke::new(1.0, l.text3), egui::StrokeKind::Inside);
                }
                let (letter, color) = match c.kind {
                    git::ChangeKind::Modified => ("M", l.warn),
                    git::ChangeKind::Added | git::ChangeKind::New => ("A", l.ok),
                    git::ChangeKind::Deleted => ("D", l.bad),
                    git::ChangeKind::Renamed => ("R", l.accent),
                };
                let lr = Rect::from_center_size(pos2(r.left() + 38.0, r.center().y), vec2(18.0, 18.0));
                p.rect_filled(lr, 4.0, alpha(color, 0.18));
                p.text(lr.center(), egui::Align2::CENTER_CENTER, letter, kit::mono(11.0), color);
                let (dir, file) = c.path.rsplit_once('/').unwrap_or(("", c.path.as_str()));
                let w = kit::line(p, r.left() + 54.0, r.center().y, file, kit::sans(T_SMALL), l.text, r.width() - 64.0);
                kit::line(p, r.left() + 62.0 + w, r.center().y, dir, kit::sans(T_META), l.text3, (r.width() - 72.0 - w).max(0.0));
                if resp.clicked() {
                    let at = ui.input(|i| i.pointer.interact_pos()).unwrap_or_default();
                    if at.x < r.left() + 26.0 {
                        if !g.checked.remove(&c.path) {
                            g.checked.insert(c.path.clone());
                        }
                    } else {
                        act = Some(GitAct::Select(c.path.clone()));
                    }
                }
                resp.on_hover_text(&c.path);
            }
        });
        lu.add_space(6.0);
        let w = lu.available_width();
        lu.add(egui::TextEdit::multiline(&mut g.message).desired_rows(3).desired_width(w).hint_text(tr("Описание изменений (обязательно)")));
        lu.add_space(6.0);
        let n = g.checked.len();
        lu.horizontal(|ui| {
            let can = n > 0 && !g.message.trim().is_empty();
            let tip = if n == 0 { tr("Отметьте файлы флажками") } else if g.message.trim().is_empty() { tr("Напишите, что изменено") } else { tr("git add и git commit отмеченных файлов; отправку (push) программа не делает") };
            if kit::btn(&trf("Зафиксировать ({})", &[&n])).icon(icons::CHECK).solid().small().enabled(can).tip(tip).show(ui).clicked() {
                act = Some(GitAct::Commit);
            }
            let sel = g.selected.clone().and_then(|s| g.changes.iter().find(|c| c.path == s).cloned());
            if kit::btn(tr("Вернуть файл")).icon(icons::UNDO_2).small().enabled(sel.is_some()).tip(tr("Файл станет как в последней фиксации (с подтверждением)")).show(ui).clicked() {
                g.confirm_revert = sel;
            }
        });
        lu.add_space(10.0);
        lu.label(egui::RichText::new(tr("ПОСЛЕДНИЕ ФИКСАЦИИ")).font(kit::sans(T_META)).color(l.text3));
        egui::ScrollArea::vertical().id_salt("git-log").auto_shrink([false, false]).show(&mut lu, |ui| {
            if g.log.is_empty() {
                widgets::note(ui, tr("Фиксаций пока нет"));
            }
            for c in &g.log {
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(&c.hash).font(kit::mono(11.0)).color(l.accent));
                    ui.label(egui::RichText::new(&c.subject).font(kit::sans(T_SMALL)).color(l.text));
                });
                ui.label(egui::RichText::new(format!("{} · {}", c.author, c.when)).font(kit::sans(T_META)).color(l.text3));
                ui.add_space(4.0);
            }
        });
        // the difference of the chosen file
        let mut ru = u.new_child(UiBuilder::new().max_rect(right));
        ru.set_clip_rect(right.intersect(u.clip_rect()));
        let bsl = g.selected.as_deref().is_some_and(|s| s.ends_with(".bsl"));
        ru.horizontal(|ui| {
            let t = g.selected.clone().unwrap_or_default();
            let (a, r) = git::counts(&g.diff);
            let w = (ui.available_width() - 220.0).max(80.0);
            let (lr, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
            kit::line(ui.painter(), lr.left(), lr.center().y, &t, kit::mono(12.0), l.text, w);
            resp.on_hover_text(&t);
            if !t.is_empty() {
                kit::chip(ui, &format!("+{a}"), l.ok);
                kit::chip(ui, &format!("−{r}"), l.bad);
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if bsl && kit::btn(tr("к модулю →")).small().ghost().tip(tr("Открыть модуль на первой изменённой строке")).show(ui).clicked() {
                    let line = g.diff.iter().find(|d| d.kind == git::LineKind::Added).and_then(|d| d.new).or_else(|| g.diff.iter().find_map(|d| d.new)).unwrap_or(1);
                    act = Some(GitAct::Open(line));
                }
            });
        });
        ru.add_space(4.0);
        let row_h = 20.0;
        let font = kit::mono(12.5);
        egui::ScrollArea::both().id_salt(("git-diff", &g.selected)).auto_shrink([false, false]).show_rows(&mut ru, row_h, g.diff.len(), |ui, range| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for d in &g.diff[range] {
                let w = ui.available_width().max(900.0);
                let (r, resp) = ui.allocate_exact_size(vec2(w, row_h), Sense::click());
                let p = ui.painter();
                let (bg, sign, sc) = match d.kind {
                    git::LineKind::Added => (alpha(l.ok, 0.12), "+", l.ok),
                    git::LineKind::Removed => (alpha(l.bad, 0.12), "−", l.bad),
                    git::LineKind::Hunk => (alpha(l.accent, 0.08), "", l.accent),
                    git::LineKind::Same => (egui::Color32::TRANSPARENT, "", l.text3),
                };
                p.rect_filled(r, 0.0, bg);
                if d.kind == git::LineKind::Hunk {
                    p.text(pos2(r.left() + 8.0, r.center().y), egui::Align2::LEFT_CENTER, &d.text, font.clone(), l.accent);
                    continue;
                }
                let num = |n: Option<usize>| n.map(|x| x.to_string()).unwrap_or_default();
                p.text(pos2(r.left() + 40.0, r.center().y), egui::Align2::RIGHT_CENTER, num(d.old), font.clone(), l.text3);
                p.text(pos2(r.left() + 84.0, r.center().y), egui::Align2::RIGHT_CENTER, num(d.new), font.clone(), l.text3);
                p.text(pos2(r.left() + 96.0, r.center().y), egui::Align2::LEFT_CENTER, sign, font.clone(), sc);
                p.text(pos2(r.left() + 112.0, r.center().y), egui::Align2::LEFT_CENTER, d.text.replace('\t', "    "), font.clone(), l.text);
                if bsl && d.new.is_some() && resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    act = Some(GitAct::Open(d.new.unwrap_or(1)));
                }
            }
        });
        if g.selected.is_none() {
            widgets::note(&mut ru, tr("Выберите файл слева, чтобы увидеть, что в нём изменилось"));
        }
        self.git_confirm(&ctx);
        let Some(act) = act else { return };
        let g = &mut self.editor.git;
        match act {
            GitAct::Reload => {
                if let Some(p) = g.project.clone() {
                    g.load(&p);
                }
            }
            GitAct::Select(p) => {
                g.selected = Some(p);
                g.load_diff();
            }
            GitAct::Commit => {
                let Some(root) = g.root.clone() else { return };
                let files: Vec<String> = g.changes.iter().filter(|c| g.checked.contains(&c.path)).map(|c| c.path.clone()).collect();
                match git::commit(&root, &files, g.message.trim()) {
                    Ok(h) => {
                        g.message.clear();
                        if let Some(p) = g.project.clone() {
                            g.load(&p);
                        }
                        self.toast_ok(&ctx, tr("Зафиксировано"), trf("{} · файлов {}", &[&h, &files.len()]));
                    }
                    Err(e) => self.toast_bad(&ctx, tr("Фиксация не прошла"), e),
                }
            }
            GitAct::Open(line) => {
                let (Some(root), Some(sel)) = (g.root.clone(), g.selected.clone()) else { return };
                let full = root.join(&sel);
                let full = full.canonicalize().unwrap_or(full);
                let Some(pi) = self.editor.current_project() else { return };
                let m = self.editor.modules(pi).iter().find(|m| m.path.canonicalize().is_ok_and(|x| x == full)).cloned();
                match m {
                    Some(m) => {
                        if let Err(e) = self.editor.open_module(pi, &m) {
                            self.toast_bad(&ctx, tr("Модуль не открылся"), e);
                            return;
                        }
                        if let Some(d) = self.editor.tabs.get_mut() {
                            d.show_form = false;
                            d.goto = Some(line);
                        }
                        self.editor.git.open = false;
                    }
                    None => self.toast_info(&ctx, tr("Модуль не найден в проекте"), sel),
                }
            }
        }
    }

    /// «Вернуть файл» asked: the file goes back to the last commit, its changes are lost.
    fn git_confirm(&mut self, ctx: &egui::Context) {
        let Some(c) = self.editor.git.confirm_revert.clone() else { return };
        let mut answer = None;
        egui::Modal::new(id("git-revert")).show(ctx, |ui| {
            ui.set_width(380.0);
            widgets::title(ui, &trf("Вернуть «{}»?", &[&c.path.rsplit('/').next().unwrap_or(&c.path)]));
            let text = if c.kind == git::ChangeKind::New { tr("Файла нет в git: он будет удалён.") } else { tr("Файл станет как в последней фиксации; изменения в нём пропадут.") };
            widgets::note(ui, text);
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if kit::btn(tr("Вернуть")).solid().show(ui).clicked() {
                    answer = Some(true);
                }
                if kit::btn(tr("Отмена")).ghost().show(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    answer = Some(false);
                }
            });
        });
        let Some(yes) = answer else { return };
        self.editor.git.confirm_revert = None;
        if !yes {
            return;
        }
        let Some(root) = self.editor.git.root.clone() else { return };
        match git::revert(&root, &c) {
            Ok(()) => {
                // an open tab of the file reads it again
                let full = root.join(&c.path);
                if let Some(i) = self.editor.tabs.items.iter().position(|d| d.path.canonicalize().ok() == full.canonicalize().ok()) {
                    self.editor.tabs.close(i);
                }
                if let Some(p) = self.editor.git.project.clone() {
                    self.editor.git.load(&p);
                }
                self.toast_ok(ctx, tr("Файл возвращён"), c.path);
            }
            Err(e) => self.toast_bad(ctx, tr("Не вернулось"), e),
        }
    }

    fn editor_build(&mut self, ctx: &egui::Context) {
        let Some(i) = self.editor.current_project() else {
            self.toast_info(ctx, tr("Выберите проект"), tr("Щёлкните проект в дереве слева или откройте его модуль"));
            return;
        };
        if self.editor.build.as_mut().is_some_and(|b| b.job.running()) {
            return;
        }
        match self.editor.start_build(ctx, i) {
            Ok(saved) if saved > 0 => self.toast_info(ctx, tr("Сборка"), trf("Сохранено модулей перед сборкой: {}", &[&saved])),
            Ok(_) => {}
            Err(e) => self.toast_bad(ctx, tr("Сборка не началась"), e),
        }
    }

    fn editor_close(&mut self, i: usize) {
        let e = &mut self.editor;
        if e.tabs.items.get(i).is_some_and(Doc::dirty) {
            e.confirm_close = Some(i);
        } else {
            e.tabs.close(i);
        }
    }

    pub fn show_editor(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        if self.editor.scanned.as_deref() != Some(Path::new(self.editor.ws.trim())) {
            self.editor.rescan();
        }
        self.editor_keys(&ctx);
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();

        // the header: where we are, and the actions of the project
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        let cur = self.editor.current_project();
        let about = match cur.map(|i| &self.editor.projects[i]) {
            Some(p) => trf("{} › {} · {} · {}", &[&self.editor.ws, &p.name, &kind_title(p.kind), &p.format.word().to_uppercase()]),
            None => trf("Рабочая область: {}", &[&self.editor.ws]),
        };
        let mut right = widgets::header(ui, head, Section::Editor.label(), &about, &l);
        let building = self.editor.build.as_mut().is_some_and(|b| b.job.running());
        if kit::btn(tr("Собрать проект"))
            .icon(icons::PACKAGE)
            .solid()
            .enabled(cur.is_some() && !building)
            .tip(tr("Собрать .cf/.cfe/.epf/.erf из исходников проекта без 1С (Ctrl+B)"))
            .show(&mut right)
            .clicked()
        {
            self.editor_build(&ctx);
        }
        let built = cur.and_then(|i| {
            let p = &self.editor.projects[i];
            let out = p.output(&self.editor.root());
            out.is_file().then_some(out)
        });
        if kit::btn(tr("Загрузить в базу…"))
            .icon(icons::DATABASE)
            .enabled(built.is_some())
            .tip(if built.is_some() { tr("Загрузить собранный .cf/.cfe в файловую базу (ibcmd), с подтверждением и копией базы") } else { tr("Сначала соберите проект") })
            .show(&mut right)
            .clicked()
        {
            self.load_open(&ctx);
        }
        // git of the project: the panel «Изменения» instead of the module
        let cur_root = cur.map(|i| self.editor.projects[i].root.clone());
        if let Some(r) = &cur_root
            && self.editor.git.project.as_ref() != Some(r) {
                self.editor.git.load(r);
            }
        if self.editor.git.root.is_some() {
            let n = self.editor.git.changes.len();
            let label = if n > 0 { trf("Изменения {}", &[&n]) } else { tr("Изменения").to_string() };
            if kit::btn(&label).icon(icons::HISTORY).ghost().on(self.editor.git.open).tip(tr("Что изменилось в проекте с последней фиксации git; сравнение и фиксация")).show(&mut right).clicked() {
                self.editor.git.open = !self.editor.git.open;
                if let (true, Some(r)) = (self.editor.git.open, &cur_root) {
                    self.editor.git.load(r);
                }
            }
        } else {
            self.editor.git.open = false;
        }
        let dirty = self.editor.tabs.get().is_some_and(Doc::dirty);
        if kit::btn(tr("Сохранить")).icon(icons::SAVE).ghost().enabled(dirty).tip(tr("Записать модуль в исходники (Ctrl+S)")).show(&mut right).clicked() {
            self.editor_save(&ctx);
        }

        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        let left_w = (body.width() * 0.2).clamp(240.0, 320.0);
        let right_w = (body.width() * 0.2).clamp(240.0, 300.0);
        let left = Rect::from_min_size(body.min, vec2(left_w, body.height()));
        let side = Rect::from_min_max(pos2(body.right() - right_w, body.top()), body.max);
        let mid = Rect::from_min_max(pos2(left.right() + GAP, body.top()), pos2(side.left() - GAP, body.bottom()));
        // the form has no remarks of the check: it takes the whole middle
        let form = self.editor.tabs.get().is_some_and(|d| d.show_form && d.form.is_some());
        let probs_h = if form { -GAP } else { (mid.height() * 0.24).clamp(120.0, 220.0) };
        let code = Rect::from_min_max(mid.min, pos2(mid.right(), mid.bottom() - probs_h - GAP));
        let probs = Rect::from_min_max(pos2(mid.left(), code.bottom() + GAP), mid.max);

        self.editor_tree(ui, &fx, left);
        if self.editor.git.open {
            self.editor_git(ui, &fx, mid);
        } else {
            self.editor_code(ui, &fx, code);
            if !form {
                self.editor_problems(ui, &fx, probs);
            }
        }
        self.editor_side(ui, &fx, side);
        self.editor_confirm(&ctx);
        if self.editor.tabs.get_mut().is_some_and(|d| std::mem::take(&mut d.want_query)) {
            self.query_open(&ctx);
        }
        if self.editor.tabs.get_mut().is_some_and(|d| std::mem::take(&mut d.want_destroys)) {
            self.query_destroys(&ctx);
        }
        self.query_window(&ctx);
        self.load_window(&ctx);
        self.objects_keys(&ctx);
        self.objects_window(&ctx);
        let _ = (l, Sense::hover());
    }

    fn editor_tree(&mut self, ui: &mut egui::Ui, fx: &onec_reader_ui::fx::Fx, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let mut u = widgets::card(ui, fx, rect);
        u.horizontal(|ui| {
            widgets::title(ui, tr("Проекты"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::REFRESH_CW, tr("Прочитать рабочую область заново")).small().show(ui).clicked() {
                    self.editor.rescan();
                }
                let r = kit::icon_btn(icons::PLUS, tr("Новый объект проекта (Ctrl+Shift+N)")).small().show(ui);
                let mut want = None;
                egui::Popup::menu(&r).show(|ui| {
                    ui.set_min_width(240.0);
                    if ui.button(tr("Новый объект…")).clicked() {
                        want = Some(false);
                        ui.close();
                    }
                    if ui.button(tr("Заимствовать из конфигурации…")).clicked() {
                        want = Some(true);
                        ui.close();
                    }
                });
                if let Some(adopt) = want {
                    self.objects_open(&ctx, adopt);
                }
                let importing = self.editor.import.as_mut().is_some_and(|(_, j)| j.running());
                if kit::icon_btn(icons::FILE_DOWN, tr("Создать проект из файла .cf/.cfe/.epf/.erf")).small().enabled(!importing).show(ui).clicked()
                    && let Some(f) = rfd::FileDialog::new().add_filter("1C", &["cf", "cfe", "epf", "erf"]).pick_file() {
                        self.import_project(&ctx, f);
                    }
                if kit::icon_btn(icons::FOLDER_OPEN, tr("Выбрать папку рабочей области")).small().show(ui).clicked()
                    && let Some(d) = rfd::FileDialog::new().set_directory(self.editor.root()).pick_folder() {
                        self.editor.ws = d.display().to_string();
                        self.cfg.editor_workspace = self.editor.ws.clone();
                    }
            });
        });
        u.add_space(6.0);
        let w = u.available_width();
        kit::search(&mut u, id("editor-filter"), &mut self.editor.filter, tr("Объект или модуль (Ctrl+P)"), w);
        u.add_space(6.0);
        if let Some((dst, j)) = self.editor.import.as_mut() {
            let note = j.lines_from(j.line_count().saturating_sub(1)).pop().map(|l| l.text).unwrap_or_default();
            let title = trf("Создаю проект {} · {}", &[&dst.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), &proc::duration_text(j.elapsed())]);
            if widgets::progress_line(&mut u, id("editor-import"), &title, &note, j.fraction()) {
                j.cancel();
            }
            u.add_space(6.0);
        }
        if self.editor.projects.is_empty() {
            let r = u.available_rect_before_wrap();
            widgets::empty(&mut u, r, icons::FOLDER, tr("В рабочей области нет проектов"), tr("Положите в её папку выгрузку XML или проект EDT, или создайте проект из файла .cf/.epf"));
            return;
        }
        let filter = self.editor.filter.trim().to_lowercase();
        let mut open_mod: Option<(usize, Module)> = None;
        egui::ScrollArea::vertical().id_salt("editor-tree").auto_shrink([false, false]).show(&mut u, |ui| {
            for pi in 0..self.editor.projects.len() {
                let p = self.editor.projects[pi].clone();
                let pk = key(&p.root, &[]);
                let open = self.editor.open.contains(&pk) || !filter.is_empty();
                let sub = match (&p.base, p.platform.as_deref()) {
                    (Some(b), _) => trf("{} → {} · {}", &[&kind_title(p.kind), b, &p.format.word().to_uppercase()]),
                    (None, Some(v)) => format!("{} · {} · {v}", kind_title(p.kind), p.format.word().to_uppercase()),
                    (None, None) => format!("{} · {}", kind_title(p.kind), p.format.word().to_uppercase()),
                };
                let r = Row {
                    glyph: kind_glyph(p.kind),
                    title: &p.name,
                    sub: &sub,
                    right: match (self.editor.git.count_for(&p.root) > 0, open) {
                        (true, true) => "● ▾",
                        (true, false) => "● ▸",
                        (false, true) => "▾",
                        (false, false) => "▸",
                    },
                    right_color: (self.editor.git.count_for(&p.root) > 0).then_some(l.warn),
                    selected: self.editor.selected == Some(pi) && self.editor.tabs.get().is_none_or(|d| d.project != p.root),
                    dim: false,
                    indent: 0.0,
                }
                .show(ui, id(("ed-p", &pk)));
                if r.clicked() {
                    self.editor.selected = Some(pi);
                    if !self.editor.open.remove(&pk) {
                        self.editor.open.insert(pk.clone());
                    }
                }
                if !open {
                    continue;
                }
                let mods = self.editor.modules(pi).to_vec();
                let dirty: HashSet<PathBuf> = self.editor.tabs.items.iter().filter(|d| d.dirty()).map(|d| d.path.clone()).collect();
                let active = self.editor.tabs.get().map(|d| d.path.clone());
                let external = matches!(p.kind, Kind::Processor | Kind::Report);
                for (class, objs) in workspace::tree(&mods) {
                    let hit = |i: &usize| {
                        let m = &mods[*i];
                        filter.is_empty() || m.object.to_lowercase().contains(&filter) || part_title(m).to_lowercase().contains(&filter)
                    };
                    let n: usize = objs.iter().map(|(_, v)| v.iter().filter(|i| hit(i)).count()).sum();
                    if n == 0 {
                        continue;
                    }
                    let ck = key(&p.root, &[&class]);
                    // an external processor or report is one object: its modules right under the project
                    let c_open = external || self.editor.open.contains(&ck) || !filter.is_empty();
                    let title = class_title(&class);
                    let count = n.to_string();
                    if !external {
                        let r = Row { glyph: if c_open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, title: &title, sub: "", right: &count, right_color: None, selected: false, dim: false, indent: 12.0 }
                            .show(ui, id(("ed-c", &ck)));
                        if r.clicked() && !self.editor.open.remove(&ck) {
                            self.editor.open.insert(ck.clone());
                        }
                    }
                    if !c_open {
                        continue;
                    }
                    for (object, list) in objs {
                        let list: Vec<usize> = list.into_iter().filter(|i| hit(i)).collect();
                        if list.is_empty() {
                            continue;
                        }
                        // one module of an object (or the configuration's own): no level of the object
                        let flat = external || object.is_empty() || list.len() == 1;
                        let ok_ = key(&p.root, &[&class, &object]);
                        let o_open = flat || self.editor.open.contains(&ok_) || !filter.is_empty();
                        if !flat {
                            let r = Row { glyph: if o_open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT }, title: &object, sub: "", right: "", right_color: None, selected: false, dim: false, indent: 24.0 }
                                .show(ui, id(("ed-o", &ok_)));
                            if r.clicked() && !self.editor.open.remove(&ok_) {
                                self.editor.open.insert(ok_.clone());
                            }
                        }
                        if !o_open {
                            continue;
                        }
                        for i in list {
                            let m = &mods[i];
                            let title = if flat && !object.is_empty() && !external { format!("{} · {}", object, part_title(m)) } else { part_title(m) };
                            let r = Row {
                                glyph: if m.part.starts_with("Form:") { icons::LAYOUT_GRID } else { icons::BRACES },
                                title: &title,
                                sub: "",
                                right: if dirty.contains(&m.path) { "●" } else { "" },
                                right_color: Some(l.warn),
                                selected: active.as_deref() == Some(m.path.as_path()),
                                dim: false,
                                indent: if external { 12.0 } else if flat { 24.0 } else { 36.0 },
                            }
                            .show(ui, id(("ed-m", &m.path)));
                            if r.clicked() {
                                open_mod = Some((pi, m.clone()));
                            }
                        }
                    }
                }
            }
        });
        if let Some((pi, m)) = open_mod
            && let Err(e) = self.editor.open_module(pi, &m) {
                self.toast_bad(&ctx, tr("Модуль не открылся"), e);
            }
    }

    fn editor_code(&mut self, ui: &mut egui::Ui, fx: &onec_reader_ui::fx::Fx, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let mut u = widgets::card(ui, fx, rect);
        if self.editor.tabs.items.is_empty() {
            let r = u.available_rect_before_wrap();
            widgets::empty(&mut u, r, icons::BRACES, tr("Откройте модуль"), tr("Щёлкните модуль в дереве проекта слева; Ctrl+S — сохранить, Ctrl+B — собрать"));
            return;
        }
        // the tabs
        let mut close = None;
        let mut pick = None;
        egui::ScrollArea::horizontal().id_salt("editor-tabs").max_height(34.0).show(&mut u, |ui| {
            ui.horizontal(|ui| {
                for (i, d) in self.editor.tabs.items.iter().enumerate() {
                    let on = i == self.editor.tabs.active;
                    let label = if d.dirty() { format!("{} ●", d.title) } else { d.title.clone() };
                    if kit::btn(&label).ghost().small().on(on).tip(&d.path.display().to_string()).show(ui).clicked() {
                        pick = Some(i);
                    }
                    if kit::icon_btn(icons::X, tr("Закрыть (Ctrl+W)")).small().show(ui).clicked() {
                        close = Some(i);
                    }
                    ui.add_space(6.0);
                }
            });
        });
        if let Some(i) = pick {
            self.editor.tabs.active = i;
        }
        if let Some(i) = close {
            self.editor_close(i);
        }
        u.add_space(4.0);
        self.editor_tools(&mut u);
        u.add_space(4.0);
        if self.editor.tabs.get().is_some_and(|d| d.show_form && d.form.is_some()) {
            let area = u.available_rect_before_wrap();
            self.editor_form(&mut u, area);
            return;
        }
        if self.editor.find.open {
            self.editor_find_bar(&mut u);
            u.add_space(4.0);
        }
        let area = u.available_rect_before_wrap();
        let s = &self.reader.settings;
        let font = kit::mono(s.code_font);
        let pal = Palette::of(s, &l);
        let (max_line, ws, indent_rb, tab) = (s.code_max_line, s.code_ws, s.code_indent_rainbow, s.code_tab as usize);
        let (find_open, find_text, find_case) = (self.editor.find.open, self.editor.find.text.clone(), self.editor.find.case);
        let help = self.editor.help();
        let ix = self.editor.tabs.get().and_then(|d| self.editor.index.get(&d.project).cloned());
        // the object the module belongs to (ED-2b: `Объект.`, `ЭтотОбъект.`, attributes written bare)
        let owner = self.editor.tabs.get().and_then(|d| {
            let p = self.editor.projects.iter().find(|p| p.root == d.project)?;
            workspace::Module::of(p, d.path.clone()).map(|m| complete::Owner::of(&m))
        });
        let mut open_target: Option<(PathBuf, usize)> = None;
        let mut f1_page: Option<Page> = None;
        let mut not_found: Option<String> = None;
        let Some(d) = self.editor.tabs.get_mut() else { return };
        u.painter().rect_filled(area, l.r_card().min(12.0), alpha(l.bg, 0.35));
        let mut inner = u.new_child(UiBuilder::new().max_rect(area.shrink(6.0)));
        inner.set_clip_rect(area.shrink(1.0).intersect(u.clip_rect()));
        let total = d.text.split('\n').count();
        let digits = total.to_string().len() as f32;
        let row_h = inner.fonts_mut(|f| f.row_height(&font));
        // numbers of lines and, left of them, the arrows of folding
        let fold_w = 14.0;
        let gutter = fold_w + 14.0 + digits * 7.0;
        let text_id = d.edit_id();
        // the blocks that can fold, found again after each edit
        if d.blocks.as_ref().map(|b| b.0) != Some(d.edits) {
            d.blocks = Some((d.edits, Arc::new(workspace::foldable(&d.text))));
        }
        let fo = d.blocks.as_ref().map(|b| b.1.clone()).unwrap_or_default();
        // a place asked for must not hide in a folded block
        let want = d.goto.map(|l| l.saturating_sub(1)).or_else(|| d.select.as_ref().map(|r| workspace::line_col(&d.text, r.start).0 - 1));
        if let Some(t) = want {
            let hiding: Vec<usize> = d.folds.iter().copied().filter(|s| fo.get(s).is_some_and(|e| *s < t && t <= *e)).collect();
            for s in hiding {
                d.folds.remove(&s);
                d.refold = true;
            }
        }
        let mut view = workspace::View::new(&d.text, &d.folds, &fo);
        if std::mem::take(&mut d.refold)
            && let Some(mut st) = egui::text_edit::TextEditState::load(&ctx, text_id) {
                st.clear_undoer();
                st.store(&ctx, text_id);
            }
        // completion (Ctrl+Space, after a dot, after two letters), the hint of the call, F1: by the cursor
        let focused = ctx.memory(|m| m.has_focus(text_id));
        if !focused && d.pop_click.is_none() {
            d.pop.clear();
            d.auto = false;
        }
        let cur_full = egui::text_edit::TextEditState::load(&ctx, text_id)
            .and_then(|s| s.cursor.char_range())
            .map(|r| view.to_full(byte_index(&view.text, r.primary.index.0)).min(d.text.len()));
        if cur_full.is_some() {
            d.cursor = cur_full;
        }
        if ctx.memory(|m| m.focused().is_none() || m.has_focus(text_id)) && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Q)) {
            d.want_query = true;
        }
        // F1 also when the text has given its focus away (Esc): the cursor stays where it was
        let f1_key = ctx.memory(|m| m.focused().is_none() || m.has_focus(text_id)) && ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::F1));
        if let (true, Some(cf)) = (focused || d.pop_click.is_some() || f1_key, cur_full) {
            let ls = d.text[..cf].rfind('\n').map_or(0, |i| i + 1);
            let line0 = d.text[..cf].matches('\n').count();
            let before = d.text[ls..cf].to_string();
            let open = !d.pop.is_empty();
            let (space, f1, up, down, accept, esc) = ctx.input_mut(|i| {
                (
                    i.consume_key(Modifiers::COMMAND, Key::Space),
                    f1_key,
                    open && i.consume_key(Modifiers::NONE, Key::ArrowUp),
                    open && i.consume_key(Modifiers::NONE, Key::ArrowDown),
                    open && (i.consume_key(Modifiers::NONE, Key::Enter) || i.consume_key(Modifiers::NONE, Key::Tab)),
                    open && i.consume_key(Modifiers::NONE, Key::Escape),
                )
            });
            if space {
                d.auto = true;
                d.forced = true;
                d.pop_key = None;
            }
            if esc {
                d.auto = false;
                d.pop.clear();
            }
            if up {
                d.pop_sel = d.pop_sel.saturating_sub(1);
            }
            if down {
                d.pop_sel = (d.pop_sel + 1).min(d.pop.len().saturating_sub(1));
            }
            let mut cf = cf;
            if accept || d.pop_click.is_some() {
                let k = d.pop_click.take().unwrap_or(d.pop_sel);
                // a field after `ВЫРАЗИТЬ(... КАК Документ.X).` in a query, or code
                let start = complete::query_cast(&d.text, cf).map(|q| q.start).or_else(|| complete::context(&before).map(|cx| ls + cx.start));
                if let (Some(c), Some(a)) = (d.pop.get(k).cloned(), start) {
                    d.text.replace_range(a..cf, &c.insert);
                    d.edits += 1;
                    d.edited_at = ctx.input(|i| i.time);
                    cf = a + c.insert.len();
                    view = workspace::View::new(&d.text, &d.folds, &fo);
                    if let Some(v) = view.to_view(&d.text, cf) {
                        let mut st = egui::text_edit::TextEditState::load(&ctx, text_id).unwrap_or_default();
                        st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(char_index(&view.text, v)))));
                        st.store(&ctx, text_id);
                    }
                    ctx.memory_mut(|m| m.request_focus(text_id));
                }
                d.pop.clear();
                d.auto = false;
            }
            let before = d.text[ls..cf].to_string();
            if d.auto && d.pop_key != Some((d.edits, cf)) {
                d.pop_key = Some((d.edits, cf));
                if let Some(q) = complete::query_cast(&d.text, cf) {
                    let c = complete::query_cast_candidates(&q, ix.as_deref());
                    if c.first().map(|x| &x.label) != d.pop.first().map(|x| &x.label) {
                        d.pop_sel = 0;
                    }
                    d.pop_sel = d.pop_sel.min(c.len().saturating_sub(1));
                    d.pop = c;
                } else {
                match complete::context(&before) {
                    Some(cx) if d.forced || !cx.chain.is_empty() || cx.new || cx.prefix.chars().count() >= 2 => {
                        let c = complete::candidates(&cx, &d.text, line0, ix.as_deref(), help.as_deref(), owner.as_ref());
                        if c.first().map(|x| &x.label) != d.pop.first().map(|x| &x.label) {
                            d.pop_sel = 0;
                        }
                        d.pop_sel = d.pop_sel.min(c.len().saturating_sub(1));
                        d.pop = c;
                    }
                    _ => d.pop.clear(),
                }
                }
                if d.pop.is_empty() {
                    d.auto = false;
                    d.forced = false;
                }
            }
            if d.hint_key != Some((d.edits, cf)) {
                d.hint_key = Some((d.edits, cf));
                let from = (0..20).fold(ls, |at, _| d.text[..at.saturating_sub(1)].rfind('\n').map_or(0, |i| i + 1));
                d.hint = complete::call_at(&d.text[from..cf]).and_then(|(chain, n)| complete::signature(&chain, &d.text, line0, ix.as_deref(), help.as_deref(), owner.as_ref()).map(|s| (s, n)));
            }
            if f1 {
                let le = d.text[cf..].find('\n').map_or(d.text.len(), |i| cf + i);
                let line = &d.text[ls..le];
                if let Some((chain, word)) = complete::word_at(line, cf - ls) { match complete::resolve(&chain, &word, &d.text, line0, ix.as_deref(), help.as_deref(), owner.as_ref()) {
                    Some(Target::Here(l)) => d.goto = Some(l + 1),
                    Some(Target::Module(p, l)) => open_target = Some((p, l)),
                    Some(Target::Help(it)) => f1_page = help.as_ref().and_then(|h| h.page(&it)),
                    None => not_found = Some(word),
                } }
            }
        }
        let pop = d.pop.clone();
        let pop_sel = d.pop_sel;
        let hint = if focused { d.hint.clone() } else { None };
        let mut pop_clicked = None;
        let mut typed: Option<char> = None;
        let view_char = |full: usize| view.to_view(&d.text, full).map(|v| char_index(&view.text, v));
        let row_of = |line0: usize| view.lines.iter().position(|&x| x >= line0).unwrap_or(0);
        // a jump (a remark, a match): the cursor there and the line in view
        let mut scroll_to = None;
        if let Some(r) = d.select.take() {
            // the cursor after the match, so typing in the text goes on from it; Enter stays in the search
            let mut st = egui::text_edit::TextEditState::load(&ctx, text_id).unwrap_or_default();
            st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(view_char(r.end).unwrap_or(0)))));
            st.store(&ctx, text_id);
            scroll_to = Some(row_of(workspace::line_col(&d.text, r.start).0 - 1));
            d.current = Some(r);
        }
        // the matches of the search, painted over the text (the current one stronger)
        let hits: Vec<(usize, usize, bool)> = if find_open && !find_text.is_empty() {
            workspace::find_all(&d.text, &find_text, find_case)
                .into_iter()
                .filter_map(|h| Some((view_char(h.start)?, view_char(h.end)?, d.current.as_ref() == Some(&h))))
                .collect()
        } else {
            vec![]
        };
        if let Some(line) = d.goto.take() {
            let at = workspace::line_start(&d.text, line);
            let mut st = egui::text_edit::TextEditState::load(&ctx, text_id).unwrap_or_default();
            st.cursor.set_char_range(Some(CCursorRange::one(CCursor::new(view_char(at).unwrap_or(0)))));
            st.store(&ctx, text_id);
            ctx.memory_mut(|m| m.request_focus(text_id));
            scroll_to = Some(row_of(line.saturating_sub(1)));
        }
        let marks: Vec<(usize, bool)> = d.findings.iter().map(|f| (f.line, f.error)).collect();
        let mut sa = egui::ScrollArea::both().id_salt(("editor-scroll", &d.path)).auto_shrink(false);
        if let Some(row) = scroll_to {
            sa = sa.vertical_scroll_offset(((row as f32 - 5.0).max(0.0)) * row_h);
        }
        let mut buf = view.text.clone();
        let mut changed = false;
        let mut fold_click = None;
        let mut colored = std::mem::take(&mut d.colored);
        sa.show(&mut inner, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 10.0;
                let (g, _) = ui.allocate_exact_size(vec2(gutter, row_h * view.lines.len() as f32 + 8.0), Sense::hover());
                // the coloured text is kept while it is the same (scrolling, the blink of the cursor)
                let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                    let job = colored.get(text.as_str(), &pal, &font);
                    ui.fonts_mut(|f| f.layout_job((*job).clone()))
                };
                let out = egui::TextEdit::multiline(&mut buf)
                    .id(text_id)
                    .code_editor()
                    .font(font.clone())
                    .desired_width(f32::INFINITY)
                    .frame(egui::Frame::NONE)
                    .margin(egui::Margin::symmetric(0, 4))
                    .lock_focus(true)
                    .layouter(&mut layouter)
                    .show(ui);
                changed = out.response.changed();
                let cur = out.cursor_range.map(|r| r.primary.index.0);
                if changed && buf.len() > view.text.len() {
                    typed = cur.and_then(|c| c.checked_sub(1)).and_then(|c| buf.chars().nth(c));
                }
                // the list of completion under the cursor and the hint of the call over it
                if let Some(c) = cur {
                    let at = out.galley.pos_from_cursor(CCursor::new(c)).translate(out.galley_pos.to_vec2());
                    if !pop.is_empty() {
                        pop_clicked = completion_list(ui.ctx(), &l, &font, at.left_bottom() + vec2(-4.0, 2.0), &pop, pop_sel);
                    }
                    if let Some((s, n)) = &hint {
                        call_hint(ui.ctx(), &l, &font, at.left_top(), s, *n);
                    }
                }
                // as in «Чтение базы»: indent levels in colours and blanks as dots and arrows (settings of the editor)
                if indent_rb {
                    editor::indent_rainbow(ui.painter(), &out.galley, out.galley_pos, tab, if l.dark() { 0.16 } else { 0.2 });
                }
                if ws {
                    editor::whitespace(ui.painter(), &out.galley, out.galley_pos, alpha(l.text3, 0.45));
                }
                for (a, b, cur) in &hits {
                    let ra = out.galley.pos_from_cursor(CCursor::new(*a)).translate(out.galley_pos.to_vec2());
                    let rb = out.galley.pos_from_cursor(CCursor::new(*b)).translate(out.galley_pos.to_vec2());
                    let rect = Rect::from_min_max(ra.min, pos2(rb.max.x.max(ra.min.x + 2.0), ra.max.y));
                    if ui.clip_rect().intersects(rect) {
                        ui.painter().rect_filled(rect, 2.0, alpha(l.accent, if *cur { 0.45 } else { 0.18 }));
                        if *cur {
                            ui.painter().rect_stroke(rect, 2.0, Stroke::new(1.0, l.accent), egui::StrokeKind::Outside);
                        }
                    }
                }
                let cw = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж')).max(1.0);
                let x = out.galley_pos.x + max_line as f32 * cw;
                ui.painter().vline(x, ui.clip_rect().y_range(), Stroke::new(1.0, alpha(l.text, 0.08)));
                // numbers of lines (of the whole text), a line under the rows with remarks, arrows of folding
                let clip = ui.clip_rect();
                let mut vi = 0usize;
                let mut new_line = true;
                for row in &out.galley.rows {
                    let rr = row.rect().translate(out.galley_pos.to_vec2());
                    let y = rr.center().y;
                    if new_line && y > clip.top() - 20.0 && y < clip.bottom() + 20.0 {
                        let line = view.lines.get(vi).copied().unwrap_or(vi);
                        let mark = marks.iter().filter(|(ln, _)| *ln == line).map(|(_, e)| *e).max();
                        let color = match mark {
                            Some(true) => l.bad,
                            Some(false) => l.warn,
                            None => l.text3,
                        };
                        kit::line_right(ui.painter(), g.right(), y, &(line + 1).to_string(), kit::mono(11.0), color);
                        if let Some(e) = mark {
                            let c = if e { l.bad } else { l.warn };
                            ui.painter().hline(rr.left()..=rr.right().max(rr.left() + 40.0), rr.bottom() - 1.0, Stroke::new(1.5, alpha(c, 0.8)));
                        }
                        let folded = view.folded.contains(&vi);
                        if fo.contains_key(&line) {
                            let ar = Rect::from_center_size(pos2(g.left() + fold_w / 2.0, y), vec2(fold_w, row_h));
                            let resp = ui.interact(ar, text_id.with(("fold", line)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                            let c = if resp.hovered() { l.text } else if folded { l.accent } else { alpha(l.text3, 0.7) };
                            kit::icon(ui.painter(), ar.center(), if folded { icons::CHEVRON_RIGHT } else { icons::CHEVRON_DOWN }, 11.0, c);
                            if resp.clicked() {
                                fold_click = Some(line);
                            }
                        }
                        if folded {
                            // «⋯ N» after the line: what is hidden; a click opens it
                            let hidden = fo.get(&line).map_or(0, |e| e - line);
                            let label = format!("⋯ {hidden}");
                            let w = 14.0 + label.chars().count() as f32 * 7.0;
                            let pill = Rect::from_min_size(pos2(rr.right() + 8.0, rr.top() + 2.0), vec2(w, rr.height() - 4.0));
                            let resp = ui.interact(pill, text_id.with(("unfold", line)), Sense::click()).on_hover_text(tr("Развернуть блок"));
                            ui.painter().rect_filled(pill, 4.0, alpha(l.accent, if resp.hovered() { 0.3 } else { 0.16 }));
                            ui.painter().text(pill.center(), egui::Align2::CENTER_CENTER, label, kit::mono(11.0), l.text2);
                            if resp.clicked() {
                                fold_click = Some(line);
                            }
                        }
                    }
                    new_line = row.ends_with_newline;
                    if row.ends_with_newline {
                        vi += 1;
                    }
                }
            });
        });
        d.colored = colored;
        if pop_clicked.is_some() {
            d.pop_click = pop_clicked;
        }
        if changed {
            match typed {
                Some(c) if c == '.' || c.is_alphanumeric() || c == '_' => d.auto = true,
                _ => {
                    d.auto = false;
                    d.forced = false;
                    d.pop.clear();
                }
            }
            match workspace::apply_view(&d.text, &view, &buf) {
                ViewEdit::Text(t, line, delta) => {
                    d.text = t;
                    if delta != 0 && !d.folds.is_empty() {
                        d.folds = workspace::shift_folds(&d.folds, line, delta);
                    }
                    d.edits += 1;
                    d.edited_at = ctx.input(|i| i.time);
                    ctx.request_repaint_after_secs(CHECK_PAUSE as f32 + 0.02);
                }
                ViewEdit::Unfold(k) => {
                    d.folds.remove(&k);
                    d.refold = true;
                }
            }
        }
        if let Some(k) = fold_click {
            if !d.folds.remove(&k) {
                d.folds.insert(k);
            }
            d.refold = true;
        }
        if let Some(p) = f1_page {
            self.editor.f1 = Some(p);
        }
        if let Some(w) = not_found {
            let why = if help.is_some() { tr("Нет ни в модуле, ни в проекте, ни в справке платформы") } else { tr("Справка платформы не найдена: установите платформу 1С или откройте процедуру этого проекта") };
            self.toast_info(&ctx, &trf("«{}» не найдено", &[&w]), why);
        }
        if let Some((path, line)) = open_target {
            let pi = self.editor.tabs.get().and_then(|d| self.editor.projects.iter().position(|p| p.root == d.project));
            if let Some(pi) = pi {
                let m = self.editor.modules(pi).iter().find(|m| m.path == path).cloned();
                if let Some(m) = m
                    && self.editor.open_module(pi, &m).is_ok()
                        && let Some(d) = self.editor.tabs.get_mut() {
                            d.goto = Some(line + 1);
                        }
            }
        }
        self.editor_f1(&ctx);
    }

    /// The page of the help F1 opened, in a window of its own.
    fn editor_f1(&mut self, ctx: &egui::Context) {
        let Some(p) = self.editor.f1.clone() else { return };
        let l = self.reader.look.clone();
        let mut open = true;
        if ctx.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
            open = false;
        }
        let title = p.title.split(" (").next().unwrap_or(&p.title).to_string();
        egui::Window::new(egui::RichText::new(&title).font(kit::medium(T_SMALL)).color(l.text))
            .id(id("editor-f1"))
            .open(&mut open)
            .collapsible(false)
            .resizable(true)
            .default_size(vec2(560.0, 420.0))
            .default_pos(ctx.content_rect().right_top() + vec2(-600.0, 96.0))
            .frame(egui::Frame::popup(&ctx.global_style()).fill(onec_reader_ui::theme::mix(l.bg, l.text, 0.05)).stroke(Stroke::new(1.0, alpha(l.text, 0.16))).inner_margin(14))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, true]).max_height(460.0).show(ui, |ui| {
                    ui.label(egui::RichText::new(&p.title).font(kit::sans(T_META)).color(l.text3));
                    if !p.since.is_empty() {
                        ui.label(egui::RichText::new(&p.since).font(kit::sans(T_META)).color(l.text3));
                    }
                    let chapter = |ui: &mut egui::Ui, t: &str| {
                        ui.add_space(8.0);
                        ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.accent));
                    };
                    if !p.syntax.is_empty() {
                        chapter(ui, tr("СИНТАКСИС"));
                        for s in &p.syntax {
                            ui.add(egui::Label::new(egui::RichText::new(s).font(kit::mono(12.5)).color(l.text)).wrap());
                        }
                    }
                    if !p.params.is_empty() {
                        chapter(ui, tr("ПАРАМЕТРЫ"));
                        for x in &p.params {
                            ui.horizontal_wrapped(|ui| {
                                ui.label(egui::RichText::new(&x.name).font(kit::medium(T_SMALL)).color(l.text));
                                ui.label(egui::RichText::new(if x.required { tr("обязательный") } else { tr("необязательный") }).font(kit::sans(T_META)).color(l.text3));
                            });
                            ui.add(egui::Label::new(egui::RichText::new(&x.text).font(kit::sans(T_SMALL)).color(l.text2)).wrap());
                        }
                    }
                    if !p.returns.is_empty() {
                        chapter(ui, tr("ВОЗВРАЩАЕМОЕ ЗНАЧЕНИЕ"));
                        ui.add(egui::Label::new(egui::RichText::new(&p.returns).font(kit::sans(T_SMALL)).color(l.text2)).wrap());
                    }
                    if !p.text.is_empty() {
                        chapter(ui, tr("ОПИСАНИЕ"));
                        ui.add(egui::Label::new(egui::RichText::new(&p.text).font(kit::sans(T_SMALL)).color(l.text2)).wrap());
                    }
                    ui.add_space(8.0);
                    widgets::note(ui, tr("Из справки установленной платформы 1С. Esc — закрыть."));
                });
            });
        if !open {
            self.editor.f1 = None;
        }
    }

    /// Over the text: module or form (for a form module), folding, «Выровнять», copy, settings of the editor.
    fn editor_tools(&mut self, u: &mut egui::Ui) {
        let ctx = u.ctx().clone();
        let rules = self.reader.settings.fmt_rules();
        let help_note = match &self.editor.help {
            HelpState::Ready(h) => (trf("Справка {}", &[&h.version()]), trf("Подсказки, параметры и F1 — из справки платформы {}: {} страниц", &[&h.version(), &h.items.len()])),
            HelpState::Loading(_) => (tr("Справка загружается…").to_string(), String::new()),
            HelpState::Missing => (tr("Без справки платформы").to_string(), tr("Платформа 1С не найдена: подсказки — только из модуля и проекта").to_string()),
            HelpState::Idle => (String::new(), String::new()),
        };
        let Some(d) = self.editor.tabs.get_mut() else { return };
        let mut settings = false;
        let mut formatted = None;
        if let Some((n, t)) = d.magic.as_mut()
            && let Some(r) = t.poll() {
                let n = *n;
                d.magic = None;
                if let Ok(new) = r
                    && n == d.edits {
                        formatted = Some(new != d.text);
                        if new != d.text {
                            d.text = new;
                            if !d.folds.is_empty() {
                                d.folds.clear();
                                d.refold = true;
                            }
                            d.edits += 1;
                            d.edited_at = ctx.input(|i| i.time);
                        }
                    }
            }
        let mut copied = false;
        u.horizontal(|ui| {
            if d.form.is_some() {
                if kit::btn(tr("Модуль")).icon(icons::BRACES).ghost().small().on(!d.show_form).tip(tr("Текст модуля формы")).show(ui).clicked() {
                    d.show_form = false;
                }
                if kit::btn(tr("Форма")).icon(icons::LAYOUT_GRID).ghost().small().on(d.show_form).tip(tr("Элементы формы: вид, дерево и свойства (Form.xml, Form.form)")).show(ui).clicked() {
                    d.show_form = true;
                }
                ui.add_space(10.0);
            }
            if d.show_form && d.form.is_some() {
                return;
            }
            if kit::icon_btn(icons::MINIMIZE_2, tr("Свернуть все процедуры и функции")).small().show(ui).clicked() {
                d.folds = workspace::methods(&d.text);
                d.refold = true;
            }
            if kit::icon_btn(icons::MAXIMIZE_2, tr("Развернуть всё")).small().enabled(!d.folds.is_empty()).show(ui).clicked() {
                d.folds.clear();
                d.refold = true;
            }
            // «Magic» aligns the text in the background (a module of thousands of lines takes tens of ms): the
            // frame of the click stays short; the text typed meanwhile wins over the aligned one
            if kit::icon_btn(icons::WAND_SPARKLES, tr("Выровнять код по правилам из настроек: отступы по блокам, пробелы вместо табуляции, пустые строки у блоков, вид запросов, пробел после запятой")).small().enabled(d.magic.is_none()).show(ui).clicked() {
                let (text, rules) = (d.text.clone(), rules.clone());
                d.magic = Some((d.edits, Task::spawn("magic", crate::task::repainter(ui.ctx()), move |_| {
                    let lines: Vec<&str> = text.split('\n').collect();
                    Ok(onec_1cd::format::format(&lines, &rules).join("\n"))
                })));
            }
            if kit::icon_btn(icons::TABLE_2, tr("Конструктор запроса (Ctrl+Shift+Q): курсор в тексте запроса — правка его, в пустом месте — новый запрос")).small().show(ui).clicked() {
                d.want_query = true;
            }
            if kit::icon_btn(icons::BAN, tr("Расставить УНИЧТОЖИТЬ в запросе под курсором: каждая временная таблица уничтожается сразу после последнего пакета, где она нужна")).small().show(ui).clicked() {
                d.want_destroys = true;
            }
            if kit::icon_btn(icons::COPY, tr("Копировать весь текст")).small().show(ui).clicked() {
                ui.ctx().copy_text(d.text.clone());
                copied = true;
            }
            if kit::icon_btn(icons::SLIDERS_HORIZONTAL, tr("Настройки редактора: шрифт, табуляция, цвета, радуга скобок и отступов, пробелы точками")).small().show(ui).clicked() {
                settings = true;
            }
            if !d.folds.is_empty() {
                ui.label(egui::RichText::new(trf("Свёрнуто блоков: {}", &[&d.folds.len()])).font(kit::sans(T_META)).color(self.reader.look.text3));
            }
            if !help_note.0.is_empty() {
                ui.label(egui::RichText::new(&help_note.0).font(kit::sans(T_META)).color(self.reader.look.text3)).on_hover_text(&help_note.1);
            }
        });
        match formatted {
            Some(true) => self.toast_ok(&ctx, tr("Код выровнен"), tr("Ctrl+Z — вернуть как было, Ctrl+S — сохранить")),
            Some(false) => self.toast_info(&ctx, tr("Код уже выровнен"), ""),
            None => {}
        }
        if copied {
            self.toast_info(&ctx, tr("Текст модуля скопирован"), "");
        }
        if settings {
            self.reader.want_settings = true;
        }
    }

    /// The form of a form module: the elements as a tree with their properties, and its sketch as in «Чтение базы».
    fn editor_form(&mut self, u: &mut egui::Ui, area: Rect) {
        let ctx = u.ctx().clone();
        let l = self.reader.look.clone();
        let Some(d) = self.editor.tabs.get_mut() else { return };
        let title = d.title.clone();
        let Some(f) = d.form.as_mut() else { return };
        let tree_w = (area.width() * 0.36).clamp(220.0, 340.0);
        let left = Rect::from_min_size(area.min, vec2(tree_w, area.height()));
        let right = Rect::from_min_max(pos2(left.right() + GAP, area.top()), area.max);
        let sel = f.selected.clone().filter(|n| f.form.find(n).is_some());
        let mut act: Option<FormAct> = None;
        // the elements: tools over the tree
        let mut lu = u.new_child(UiBuilder::new().max_rect(left));
        lu.set_clip_rect(left.intersect(u.clip_rect()));
        lu.horizontal_wrapped(|ui| {
            let has = sel.is_some();
            if kit::icon_btn(icons::ARROW_UP, tr("Выше среди соседей")).small().enabled(has).show(ui).clicked() {
                act = Some(FormAct::Shift(true));
            }
            if kit::icon_btn(icons::ARROW_DOWN, tr("Ниже среди соседей")).small().enabled(has).show(ui).clicked() {
                act = Some(FormAct::Shift(false));
            }
            if kit::icon_btn(icons::TYPE, tr("Добавить надпись (после выбранного элемента)")).small().show(ui).clicked() {
                act = Some(FormAct::Add(formxml::NewKind::Label));
            }
            if kit::icon_btn(icons::LAYERS, tr("Добавить группу (после выбранного элемента)")).small().show(ui).clicked() {
                act = Some(FormAct::Add(formxml::NewKind::Group));
            }
            let r = kit::btn(tr("Поле")).icon(icons::PLUS).small().tip(tr("Поле для реквизита формы или объекта (после выбранного элемента)")).show(ui);
            egui::Popup::menu(&r).show(|ui| field_menu(ui, &l, f, &mut act));
            let r = kit::btn(tr("Кнопка")).icon(icons::PLUS).small().tip(tr("Кнопка для команды формы (после выбранного элемента)")).show(ui);
            egui::Popup::menu(&r).show(|ui| button_menu(ui, &l, f, &mut act));
            if kit::icon_btn(icons::X, tr("Удалить элемент со всем, что в нём")).small().enabled(has).show(ui).clicked() {
                act = Some(FormAct::Delete);
            }
            ui.add_space(6.0);
            if kit::icon_btn(icons::UNDO_2, tr("Отменить (Ctrl+Z)")).small().enabled(!f.undo.is_empty()).show(ui).clicked() {
                act = Some(FormAct::Undo);
            }
        });
        lu.add_space(4.0);
        let mut pick = None;
        // a dragged attribute dropped here: what it becomes, after which element
        let mut drop_at: Option<String> = None;
        let dragging = egui::DragAndDrop::has_payload_of_type::<AttrDrag>(&ctx);
        let tree_h = (lu.available_height() * 0.56).max(120.0);
        egui::ScrollArea::vertical().id_salt(("form-tree", &f.path)).max_height(tree_h).auto_shrink([false, false]).show(&mut lu, |ui| {
            for (depth, n) in f.form.flat() {
                let caption = if n.title.is_empty() { n.name.clone() } else { n.title.clone() };
                let on = sel.as_deref() == Some(n.name.as_str());
                let right = tag_title(&n.tag);
                let r = (Row { glyph: tag_glyph(&n.tag), title: &caption, sub: "", right, right_color: None, selected: on, dim: !n.visible, indent: depth as f32 * 14.0 }).show(ui, id(("form-el", &n.name))).on_hover_text(&n.name);
                if r.clicked() {
                    pick = Some(n.name.clone());
                }
                if dragging && r.contains_pointer() {
                    ui.painter().hline(r.rect.x_range(), r.rect.bottom(), Stroke::new(2.0, l.accent));
                }
                if let Some(p) = r.dnd_release_payload::<AttrDrag>() {
                    act = Some(p.act());
                    drop_at = Some(n.name.clone());
                }
            }
        });
        // the attributes of the form and of its object: a click adds after the chosen element, a drag — where dropped
        lu.add_space(6.0);
        lu.label(egui::RichText::new(tr("РЕКВИЗИТЫ")).font(kit::sans(T_META)).color(l.text3)).on_hover_text(tr("перетащите на эскиз или в дерево"));
        egui::ScrollArea::vertical().id_salt(("form-attrs", &f.path)).auto_shrink([false, false]).show(&mut lu, |ui| {
            let (own, obj) = attr_offers(f);
            if own.is_empty() && obj.as_ref().is_none_or(|o| o.is_empty()) {
                widgets::note(ui, tr("все реквизиты уже на форме"));
            }
            for o in own.iter().chain(obj.iter().flatten()) {
                if let Some(a) = offer_row(ui, &l, o) {
                    act = Some(a);
                }
            }
        });
        if let Some(n) = pick {
            f.title = f.form.find(&n).map(|x| x.title.clone()).unwrap_or_default();
            f.selected = Some(n);
        }
        // the properties of the chosen element, or the events and commands of the form
        let mut ru = u.new_child(UiBuilder::new().max_rect(right));
        ru.set_clip_rect(right.intersect(u.clip_rect()));
        let chosen = sel.as_ref().and_then(|n| f.form.find(n)).cloned();
        ru.horizontal(|ui| {
            match &chosen {
                Some(n) => {
                    ui.label(egui::RichText::new(&n.name).font(kit::medium(T_SMALL)).color(l.text));
                    kit::chip(ui, tag_title(&n.tag), l.accent);
                    ui.label(egui::RichText::new(format!("id {}", n.id)).font(kit::mono(11.0)).color(l.text3));
                }
                None => {
                    ui.label(egui::RichText::new(tr("Форма")).font(kit::medium(T_SMALL)).color(l.text));
                    kit::chip(ui, &trf("элементов {}", &[&f.form.flat().len()]), l.text2);
                }
            }
        });
        ru.horizontal(|ui| {
            let tabs: &[(u8, &str)] = if chosen.is_some() { &[(0, tr("Свойства")), (1, tr("События"))] } else { &[(1, tr("События формы")), (2, tr("Команды"))] };
            if !tabs.iter().any(|t| t.0 == f.tab) {
                f.tab = tabs[0].0;
            }
            for (k, t) in tabs {
                if kit::btn(t).ghost().small().on(f.tab == *k).show(ui).clicked() {
                    f.tab = *k;
                }
            }
        });
        ru.add_space(4.0);
        let props_h = (right.height() * 0.42).clamp(150.0, 320.0);
        egui::ScrollArea::vertical().id_salt(("form-props", &f.path, f.tab)).max_height(props_h).auto_shrink([false, true]).show(&mut ru, |ui| {
            match (&chosen, f.tab) {
                (Some(n), 0) => form_props(ui, &l, f, n, &mut act),
                (Some(n), _) => form_events(ui, &l, &f.text, Some(n), &mut act),
                (None, 1) => form_events(ui, &l, &f.text, None, &mut act),
                (None, _) => form_commands(ui, &l, f, &mut act),
            }
        });
        ru.add_space(8.0);
        // the sketch, drawn as «Чтение базы» draws a form
        let els = f.form.elements();
        let view = egui::ScrollArea::both().id_salt(("form-view", &f.path)).auto_shrink(false).show(&mut ru, |ui| {
            let frame = egui::Frame::new()
                .fill(onec_reader_ui::theme::mix(l.bg, l.text, 0.05))
                .stroke(Stroke::new(1.0, alpha(l.text, 0.16)))
                .corner_radius(8.0)
                .inner_margin(egui::Margin { left: 14, right: 14, top: 44, bottom: 14 })
                .show(ui, |ui| {
                    ui.set_min_width(520.0);
                    formview::show(ui, &els, &l, &mut f.pages);
                });
            let r = frame.response.rect;
            let bar = Rect::from_min_size(r.min, vec2(r.width(), 32.0));
            ui.painter().rect_filled(bar.shrink(1.0), egui::CornerRadius { nw: 7, ne: 7, sw: 0, se: 0 }, alpha(l.text, 0.06));
            kit::line(ui.painter(), bar.left() + 14.0, bar.center().y, &title, kit::medium(T_SMALL), l.text, bar.width() - 28.0);
        });
        // an attribute dragged over the sketch: the element it goes after is outlined; released — added there
        if dragging
            && let Some(pos) = ctx.pointer_interact_pos().filter(|p| view.inner_rect.contains(*p)) {
                let target = f.pages.element_at(pos).map(|(n, r)| (n.to_string(), r));
                let p = ru.painter().clone().with_clip_rect(view.inner_rect);
                match &target {
                    Some((_, r)) => {
                        p.rect_stroke(r.expand(2.0), 4.0, Stroke::new(2.0, l.accent), egui::StrokeKind::Outside);
                        p.hline(r.x_range(), r.bottom() + 4.0, Stroke::new(3.0, l.accent));
                    }
                    None => {
                        p.rect_stroke(view.inner_rect.shrink(2.0), 8.0, Stroke::new(2.0, alpha(l.accent, 0.6)), egui::StrokeKind::Inside);
                    }
                }
                if ctx.input(|i| i.pointer.any_released())
                    && let Some(d) = egui::DragAndDrop::take_payload::<AttrDrag>(&ctx) {
                        act = Some(d.act());
                        drop_at = target.map(|t| t.0);
                    }
            }
        if f.pages.pressed.take().is_some() {
            self.toast_info(&ctx, tr("Это эскиз формы"), tr("Команды здесь не выполняются"));
        }
        let Some(d) = self.editor.tabs.get_mut() else { return };
        let Some(f) = d.form.as_mut() else { return };
        // keys of the form: Ctrl+Z, Ctrl+Y when no field is being typed in
        if act.is_none() && ctx.memory(|m| m.focused().is_none()) {
            let (z, y) = ctx.input_mut(|i| (i.consume_key(Modifiers::COMMAND, Key::Z), i.consume_key(Modifiers::COMMAND, Key::Y)));
            if z {
                act = Some(FormAct::Undo);
            } else if y {
                act = Some(FormAct::Redo);
            }
        }
        let Some(act) = act else { return };
        let name = sel.clone().unwrap_or_default();
        // a new element goes after the one it was dropped on, else after the chosen one
        let after = drop_at.or_else(|| sel.clone());
        // what goes to the module: a procedure to add, a procedure to show
        let mut module_add: Option<(String, String)> = None;
        let mut module_go: Option<String> = None;
        let new = match act {
            FormAct::Field(path, boolean) => formedit::add_field(&f.text, after.as_deref(), &path, boolean).map(|(t, n)| {
                f.tab = 0;
                f.title.clear();
                f.selected = Some(n);
                t
            }),
            FormAct::Table(path, cols) => formedit::add_table(&f.text, after.as_deref(), &path, &cols).map(|(t, n)| {
                f.tab = 0;
                f.title.clear();
                f.selected = Some(n);
                t
            }),
            FormAct::Button(cmd) => formedit::add_button(&f.text, after.as_deref(), &cmd).map(|(t, n)| {
                f.tab = 0;
                f.title.clear();
                f.selected = Some(n);
                t
            }),
            FormAct::Command(cmd) => {
                let t = formedit::add_command(&f.text, &cmd, &cmd);
                if t.is_some() {
                    module_add = Some((cmd.clone(), formedit::handler_stub(&cmd, "Команда", false)));
                    f.new_cmd.clear();
                }
                t
            }
            FormAct::Prop(tag, v) => formedit::set_prop(&f.text, &name, tag, v.as_deref()),
            FormAct::Event { element, event, handler, params } => {
                if let Some(h) = &handler {
                    module_add = Some((h.clone(), formedit::handler_stub(h, params, event.ends_with("AtServer"))));
                }
                formedit::set_event(&f.text, element.as_deref(), event, handler.as_deref())
            }
            FormAct::Code(h) => {
                module_go = Some(h);
                None
            }
            FormAct::Undo => {
                f.undo();
                return;
            }
            FormAct::Redo => {
                f.redo();
                return;
            }
            FormAct::Title(t) => formxml::set_title(&f.text, &name, &t),
            FormAct::Visible(v) => formxml::set_visible(&f.text, &name, v),
            FormAct::Delete => formxml::delete(&f.text, &name),
            FormAct::Shift(up) => formxml::shift(&f.text, &name, up),
            FormAct::Add(k) => {
                let caption = match k {
                    formxml::NewKind::Label => tr("Новая надпись"),
                    formxml::NewKind::Group => tr("Новая группа"),
                };
                formxml::add(&f.text, sel.as_deref(), k, caption).map(|(t, n)| {
                    f.title = caption.to_string();
                    f.selected = Some(n);
                    t
                })
            }
        };
        match new {
            Some(t) => f.set(t),
            None if module_go.is_some() => {}
            None => self.toast_info(&ctx, tr("Нельзя"), tr("Элемент уже первый или последний среди соседей")),
        }
        // the module of the form: the new procedure at its end, or the one asked for; the module is shown there
        let go = module_add.as_ref().map(|m| m.0.clone()).or(module_go);
        let Some(h) = go else { return };
        let Some(d) = self.editor.tabs.get_mut() else { return };
        if let Some((proc_name, stub)) = module_add
            && formedit::procedure_line(&d.text, &proc_name).is_none() {
                if !d.text.ends_with('\n') && !d.text.is_empty() {
                    d.text.push('\n');
                }
                d.text.push_str(&stub);
                d.edits += 1;
                d.edited_at = ctx.input(|i| i.time);
            }
        match formedit::procedure_line(&d.text, &h) {
            Some(line) => {
                d.goto = Some(line + 2);
                d.show_form = false;
            }
            None => self.toast_info(&ctx, tr("Процедуры нет в модуле"), &h),
        }
    }
}

/// The properties of the chosen element by its kind: what is set is shown with «×» to put the default back.
fn form_props(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, f: &mut FormDoc, n: &formxml::Node, act: &mut Option<FormAct>) {
    let label_w = 160.0;
    let row = |ui: &mut egui::Ui, title: &str, add: &mut dyn FnMut(&mut egui::Ui)| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(label_w, 24.0), Sense::hover());
            kit::line(ui.painter(), r.left(), r.center().y, title, kit::sans(T_SMALL), l.text2, label_w - 8.0);
            add(ui);
        });
    };
    row(ui, tr("Заголовок"), &mut |ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut f.title).desired_width(220.0).hint_text(tr("из данных")));
        if r.lost_focus() && f.title != n.title {
            *act = Some(FormAct::Title(f.title.clone()));
        }
    });
    if let Some(p) = formedit::prop(&f.text, &n.name, "DataPath") {
        row(ui, tr("Данные"), &mut |ui| {
            ui.label(egui::RichText::new(&p).font(kit::mono(12.0)).color(l.text));
        });
    }
    if let Some(c) = formedit::prop(&f.text, &n.name, "CommandName") {
        row(ui, tr("Команда"), &mut |ui| {
            ui.label(egui::RichText::new(&c).font(kit::mono(12.0)).color(l.text));
        });
    }
    row(ui, tr("Видимость"), &mut |ui| {
        let mut vis = n.visible;
        if ui.checkbox(&mut vis, "").changed() {
            *act = Some(FormAct::Visible(vis));
        }
    });
    for (tag, title, kind) in formedit::kind_props(&n.tag) {
        let value = formedit::prop(&f.text, &n.name, tag);
        row(ui, tr(title), &mut |ui| {
            match kind {
                formedit::PropKind::Bool => {
                    let mut on = value.as_deref() == Some("true");
                    if ui.checkbox(&mut on, "").changed() {
                        *act = Some(FormAct::Prop(tag, Some(on.to_string())));
                    }
                }
                formedit::PropKind::Choice(options) => {
                    let shown = value.clone().unwrap_or_else(|| tr("по умолчанию").to_string());
                    egui::ComboBox::from_id_salt(("form-prop", &n.name, *tag)).selected_text(shown).width(200.0).show_ui(ui, |ui| {
                        for o in *options {
                            if ui.selectable_label(value.as_deref() == Some(*o), *o).clicked() {
                                *act = Some(FormAct::Prop(tag, Some(o.to_string())));
                            }
                        }
                    });
                }
                formedit::PropKind::Number | formedit::PropKind::Text => {
                    let key = egui::Id::unique(("form-prop-text", &n.name, *tag));
                    let mut buf: String = ui.data_mut(|d| d.get_temp(key)).unwrap_or_else(|| value.clone().unwrap_or_default());
                    let number = matches!(kind, formedit::PropKind::Number);
                    let r = ui.add(egui::TextEdit::singleline(&mut buf).desired_width(if number { 80.0 } else { 200.0 }).hint_text(tr("по умолчанию")));
                    if r.lost_focus() {
                        let v = buf.trim().to_string();
                        let ok = !number || v.is_empty() || v.parse::<f64>().is_ok();
                        if ok && Some(&v) != value.as_ref() && !(v.is_empty() && value.is_none()) {
                            *act = Some(FormAct::Prop(tag, (!v.is_empty()).then_some(v)));
                        }
                        ui.data_mut(|d| d.remove::<String>(key));
                    } else if r.changed() || r.has_focus() {
                        ui.data_mut(|d| d.insert_temp(key, buf));
                    }
                }
            }
            if value.is_some() && kit::icon_btn(icons::X, tr("Вернуть значение по умолчанию")).small().ghost().show(ui).clicked() {
                *act = Some(FormAct::Prop(tag, None));
            }
        });
    }
}

/// The events of an element (or of the form): the handler, «к коду», or «＋ создать».
fn form_events(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, text: &str, n: Option<&formxml::Node>, act: &mut Option<FormAct>) {
    let set = formedit::events(text, n.map(|n| n.name.as_str()));
    let list = formedit::kind_events(n.map(|n| n.tag.as_str()));
    if list.is_empty() && set.is_empty() {
        widgets::note(ui, tr("У элемента этого вида нет событий в редакторе"));
        return;
    }
    let mut shown: Vec<(&'static str, &'static str, &'static str)> = list.to_vec();
    // events set in the form but not in the list: shown as they are
    let extra: Vec<(String, String)> = set.iter().filter(|(e, _)| !list.iter().any(|x| x.0 == e)).cloned().collect();
    for (ev, title, params) in shown.drain(..) {
        let handler = set.iter().find(|(e, _)| e == ev).map(|x| x.1.clone());
        event_row(ui, l, tr(title), ev, handler.as_deref(), &mut |kind| {
            *act = Some(match kind {
                0 => FormAct::Code(handler.clone().unwrap_or_default()),
                1 => FormAct::Event { element: n.map(|n| n.name.clone()), event: ev, handler: Some(formedit::handler_name(n.map(|n| n.name.as_str()), title)), params },
                _ => FormAct::Event { element: n.map(|n| n.name.clone()), event: ev, handler: None, params },
            })
        });
    }
    for (ev, h) in extra {
        event_row(ui, l, &ev, "", Some(&h), &mut |kind| {
            if kind == 0 {
                *act = Some(FormAct::Code(h.clone()));
            }
        });
    }
}

/// One event: its title, then the handler with «к коду →» and «×», or «＋ создать». `pick`: 0 to the code, 1 create, 2 remove.
fn event_row(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, title: &str, ev: &str, handler: Option<&str>, pick: &mut dyn FnMut(u8)) {
    ui.horizontal(|ui| {
        let (r, resp) = ui.allocate_exact_size(vec2(170.0, 24.0), Sense::hover());
        kit::line(ui.painter(), r.left(), r.center().y, title, kit::sans(T_SMALL), l.text2, 162.0);
        if !ev.is_empty() {
            resp.on_hover_text(ev);
        }
        match handler {
            Some(h) => {
                let w = (ui.available_width() - 120.0).clamp(60.0, 260.0);
                let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                kit::line(ui.painter(), r.left(), r.center().y, h, kit::mono(12.0), l.text, w - 4.0);
                resp.on_hover_text(h);
                if kit::btn(tr("к коду →")).small().ghost().show(ui).clicked() {
                    pick(0);
                }
                if !ev.is_empty() && kit::icon_btn(icons::X, tr("Убрать обработчик из формы (процедура в модуле остаётся)")).small().ghost().show(ui).clicked() {
                    pick(2);
                }
            }
            None => {
                if kit::btn(tr("создать")).icon(icons::PLUS).small().ghost().tip(tr("Обработчик в форме и процедура в модуле")).show(ui).clicked() {
                    pick(1);
                }
            }
        }
    });
}

/// The commands of the form: action, «к коду», a button for it; a new command.
fn form_commands(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, f: &mut FormDoc, act: &mut Option<FormAct>) {
    let used = formedit::used_commands(&f.text);
    let cmds = formedit::commands(&f.text);
    if cmds.is_empty() {
        widgets::note(ui, tr("У формы пока нет своих команд"));
    }
    for c in &cmds {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(vec2(190.0, 24.0), Sense::hover());
            let t = if c.title.is_empty() { c.name.clone() } else { c.title.clone() };
            kit::line(ui.painter(), r.left(), r.center().y, &t, kit::sans(T_SMALL), l.text, 182.0);
            ui.label(egui::RichText::new(&c.action).font(kit::mono(12.0)).color(l.text2));
            if !c.action.is_empty() && kit::btn(tr("к коду →")).small().ghost().show(ui).clicked() {
                *act = Some(FormAct::Code(c.action.clone()));
            }
            if !used.contains(&c.name) && kit::btn(tr("Кнопка")).icon(icons::PLUS).small().ghost().tip(tr("Кнопка для команды формы (после выбранного элемента)")).show(ui).clicked() {
                *act = Some(FormAct::Button(c.name.clone()));
            }
        });
    }
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        let r = ui.add(egui::TextEdit::singleline(&mut f.new_cmd).desired_width(220.0).hint_text(tr("Имя новой команды")));
        let ok = valid_name(&f.new_cmd) && !cmds.iter().any(|c| c.name == f.new_cmd);
        let enter = r.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
        if (kit::btn(tr("команда")).icon(icons::PLUS).small().enabled(ok).tip(tr("Команда формы и процедура в модуле")).show(ui).clicked() || enter) && ok {
            *act = Some(FormAct::Command(f.new_cmd.clone()));
        }
    });
}

/// A name of 1C: a letter or `_` first, then letters, digits, `_`.
fn valid_name(s: &str) -> bool {
    let mut c = s.chars();
    c.next().is_some_and(|f| f.is_alphabetic() || f == '_') && c.all(|x| x.is_alphanumeric() || x == '_')
}

/// An attribute being dragged from the list onto the form: a field, or a table with its columns.
#[derive(Clone)]
struct AttrDrag {
    path: String,
    boolean: bool,
    columns: Option<Vec<(String, bool)>>,
}

impl AttrDrag {
    fn act(&self) -> FormAct {
        match &self.columns {
            Some(c) => FormAct::Table(self.path.clone(), c.clone()),
            None => FormAct::Field(self.path.clone(), self.boolean),
        }
    }
}

/// One attribute the form can show: its path, its type and what it becomes, under its table if it is a column.
struct Offer {
    column: bool,
    ty: String,
    kind: &'static str,
    drag: AttrDrag,
}

/// The attributes not shown yet: of the form, and of its object (None: the form has no main attribute). A table
/// not shown is offered whole (with all its columns); a table shown — by its columns not shown yet.
fn attr_offers(f: &FormDoc) -> (Vec<Offer>, Option<Vec<Offer>>) {
    let used = formedit::used_paths(&f.text);
    let attrs = formedit::attributes(&f.text);
    let main = attrs.iter().find(|a| a.main).map(|a| a.path.clone());
    let list = |all: &[formedit::Attr]| -> Vec<Offer> {
        let mut out = Vec::new();
        for a in all.iter().filter(|a| !a.main) {
            if a.table {
                let cols = formedit::columns_of(all, &a.path);
                if formedit::table_showing(&f.text, &a.path).is_some() {
                    for c in cols.into_iter().filter(|c| !used.contains(&c.path)) {
                        out.push(Offer { column: true, ty: c.ty_words(), kind: if c.boolean() { tr("колонка-флажок") } else { tr("колонка") }, drag: AttrDrag { path: c.path.clone(), boolean: c.boolean(), columns: None } });
                    }
                } else {
                    let columns = cols.iter().map(|c| (c.path.clone(), c.boolean())).collect();
                    out.push(Offer { column: false, ty: a.ty_words(), kind: tr("таблица"), drag: AttrDrag { path: a.path.clone(), boolean: false, columns: Some(columns) } });
                }
            } else if formedit::table_of(all, &a.path).is_none() && !used.contains(&a.path) {
                out.push(Offer { column: false, ty: a.ty_words(), kind: if a.boolean() { tr("флажок") } else { tr("поле ввода") }, drag: AttrDrag { path: a.path.clone(), boolean: a.boolean(), columns: None } });
            }
        }
        out
    };
    let own = list(&attrs);
    let obj = main.map(|m| {
        let all: Vec<formedit::Attr> = f.obj_attrs.iter().map(|a| formedit::Attr { path: a.path.replacen("Объект", &m, 1), ..a.clone() }).collect();
        list(&all)
    });
    (own, obj)
}

/// A row of an attribute: a click gives its action, a drag carries it to the sketch or the tree.
fn offer_row(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, o: &Offer) -> Option<FormAct> {
    // the path without the main attribute (the tooltip has it whole)
    let caption = if o.column { format!("    ↳ {}", o.drag.path.rsplit('.').next().unwrap_or(&o.drag.path)) } else { o.drag.path.strip_prefix("Объект.").unwrap_or(&o.drag.path).to_string() };
    let r = ui
        .add(egui::Button::new(egui::RichText::new(caption).font(kit::sans(T_SMALL))).right_text(egui::RichText::new(format!("{} · {}", o.ty, o.kind)).color(l.text3)).frame(false).wrap_mode(egui::TextWrapMode::Truncate).min_size(vec2(ui.available_width(), 24.0)).sense(egui::Sense::click_and_drag()))
        .on_hover_text(&o.drag.path)
        .on_hover_cursor(egui::CursorIcon::Grab);
    if r.drag_started() {
        egui::DragAndDrop::set_payload(ui.ctx(), o.drag.clone());
    }
    if r.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
        if let Some(p) = ui.ctx().pointer_interact_pos() {
            let painter = ui.ctx().layer_painter(egui::LayerId::new(egui::Order::Tooltip, egui::Id::NULL.with("attr-drag")));
            let g = painter.layout_no_wrap(o.drag.path.clone(), kit::sans(T_SMALL), l.text);
            let rect = Rect::from_min_size(p + vec2(14.0, 6.0), g.size() + vec2(16.0, 8.0));
            painter.rect_filled(rect, 6.0, l.bg);
            painter.rect_stroke(rect, 6.0, Stroke::new(1.0, l.accent), egui::StrokeKind::Inside);
            painter.galley(rect.min + vec2(8.0, 4.0), g, l.text);
        }
    }
    r.clicked().then(|| o.drag.act())
}

/// «＋ Поле»: the attributes of the form and of its object not shown yet; a boolean becomes a check box, a tabular
/// section or value table — a table with its columns.
fn field_menu(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, f: &FormDoc, act: &mut Option<FormAct>) {
    ui.set_min_width(300.0);
    let (own, obj) = attr_offers(f);
    ui.label(egui::RichText::new(tr("РЕКВИЗИТЫ ФОРМЫ")).font(kit::sans(T_META)).color(l.text3));
    if own.is_empty() {
        widgets::note(ui, tr("все уже на форме"));
    }
    let mut pick = |ui: &mut egui::Ui, o: &Offer| {
        if let Some(a) = offer_row(ui, l, o) {
            *act = Some(a);
            ui.close();
        }
    };
    for o in &own {
        pick(ui, o);
    }
    if let Some(obj) = obj {
        ui.add_space(4.0);
        ui.label(egui::RichText::new(tr("РЕКВИЗИТЫ ОБЪЕКТА")).font(kit::sans(T_META)).color(l.text3));
        if obj.is_empty() {
            widgets::note(ui, tr("все уже на форме"));
        }
        for o in &obj {
            pick(ui, o);
        }
    }
}

/// «＋ Кнопка»: the commands of the form; a new one is made on the tab «Команды».
fn button_menu(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, f: &mut FormDoc, act: &mut Option<FormAct>) {
    ui.set_min_width(260.0);
    let cmds = formedit::commands(&f.text);
    ui.label(egui::RichText::new(tr("КОМАНДЫ ФОРМЫ")).font(kit::sans(T_META)).color(l.text3));
    for c in &cmds {
        let t = if c.title.is_empty() { c.name.clone() } else { c.title.clone() };
        if ui.add(egui::Button::new(egui::RichText::new(&t).font(kit::sans(T_SMALL))).right_text(egui::RichText::new(&c.name).color(l.text3)).frame(false).min_size(vec2(ui.available_width(), 24.0))).clicked() {
            *act = Some(FormAct::Button(c.name.clone()));
            ui.close();
        }
    }
    ui.add_space(4.0);
    if ui.add(egui::Button::new(egui::RichText::new(tr("＋ Новая команда…")).font(kit::sans(T_SMALL)).color(l.accent)).frame(false)).clicked() {
        f.selected = None;
        f.tab = 2;
        ui.close();
    }
}

impl Studio {

    fn editor_find_bar(&mut self, u: &mut egui::Ui) {
        let f = &mut self.editor.find;
        let Some(d) = self.editor.tabs.items.get_mut(self.editor.tabs.active) else { return };
        let hits = workspace::find_all(&d.text, &f.text, f.case);
        let mut next = false;
        let mut replace = false;
        u.horizontal(|ui| {
            let field = kit::search(ui, id("editor-find"), &mut f.text, tr("Найти (Ctrl+F)"), 200.0);
            if std::mem::take(&mut f.focus) {
                field.response.request_focus();
            }
            if field.response.changed() {
                f.at = 0;
            }
            next |= field.submitted;
            kit::search(ui, id("editor-with"), &mut f.with, tr("Заменить на"), 160.0);
            kit::pill_toggle(ui, icons::TYPE, tr("Регистр"), &mut f.case);
            let shown = if hits.is_empty() { tr("нет").to_string() } else { trf("{} из {}", &[&f.at.min(hits.len()), &hits.len()]) };
            kit::chip(ui, &shown, if hits.is_empty() && !f.text.is_empty() { kit::look(ui.ctx()).warn } else { kit::look(ui.ctx()).text2 });
            if kit::icon_btn(icons::ARROW_DOWN, tr("Следующее (Enter)")).small().enabled(!hits.is_empty()).show(ui).clicked() {
                next = true;
            }
            if kit::btn(tr("Заменить все")).small().enabled(!hits.is_empty()).show(ui).clicked() {
                replace = true;
            }
            if kit::icon_btn(icons::X, tr("Закрыть поиск (Esc)")).small().show(ui).clicked() {
                f.open = false;
            }
        });
        if next && !hits.is_empty() {
            let i = f.at % hits.len();
            d.select = Some(hits[i].clone());
            f.at = i + 1;
        }
        if replace {
            let (t, n) = workspace::replace_all(&d.text, &f.text, &f.with, f.case);
            if n > 0 {
                d.text = t;
                d.edits += 1;
                d.edited_at = u.ctx().input(|i| i.time);
            }
        }
    }

    fn editor_problems(&mut self, ui: &mut egui::Ui, fx: &onec_reader_ui::fx::Fx, rect: Rect) {
        let l = self.reader.look.clone();
        let mut u = widgets::card(ui, fx, rect);
        let Some(d) = self.editor.tabs.get_mut() else {
            u.horizontal(|ui| widgets::title(ui, tr("Проблемы")));
            widgets::note(&mut u, tr("Замечания проверки появятся здесь, пока вы печатаете"));
            return;
        };
        let errors = d.findings.iter().filter(|f| f.error).count();
        let checking = d.check.is_some() || d.edits != d.checked;
        u.horizontal(|ui| {
            widgets::title(ui, tr("Проблемы"));
            kit::chip(ui, &trf("ошибок {}", &[&errors]), if errors > 0 { l.bad } else { l.ok });
            kit::chip(ui, &trf("предложений {}", &[&(d.findings.len() - errors)]), l.warn);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let t = if checking { tr("проверяю…") } else { tr("bsl-check, при каждом изменении") };
                ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.text3));
            });
        });
        u.add_space(4.0);
        let mut go = None;
        egui::ScrollArea::vertical().id_salt("editor-problems").auto_shrink([false, false]).show_rows(&mut u, 26.0, d.findings.len(), |ui, range| {
            for f in &d.findings[range] {
                let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 26.0), Sense::click());
                let p = ui.painter();
                if resp.hovered() {
                    p.rect_filled(r, 6.0, alpha(l.text, 0.05));
                }
                let c = if f.error { l.bad } else { l.warn };
                kit::icon(p, pos2(r.left() + 12.0, r.center().y), if f.error { icons::CIRCLE_ALERT } else { icons::TRIANGLE_ALERT }, 13.0, c);
                let place = format!("{}:{}", f.line + 1, f.col + 1);
                let w = kit::line_right(p, r.right() - 8.0, r.center().y, &format!("{place} · {}", f.key), kit::mono(11.0), l.text3);
                kit::line(p, r.left() + 28.0, r.center().y, &f.message, kit::sans(T_SMALL), l.text, (r.width() - w - 44.0).max(40.0));
                if resp.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                    go = Some(f.line + 1);
                }
            }
        });
        if let Some(line) = go {
            d.goto = Some(line);
        }
    }

    fn editor_side(&mut self, ui: &mut egui::Ui, fx: &onec_reader_ui::fx::Fx, rect: Rect) {
        let l = self.reader.look.clone();
        let mut u = widgets::card(ui, fx, rect);
        let Some(pi) = self.editor.current_project() else {
            u.horizontal(|ui| widgets::title(ui, tr("Проект")));
            widgets::note(&mut u, tr("Выберите проект слева: здесь — его сборка и процедуры модуля"));
            return;
        };
        let p = self.editor.projects[pi].clone();
        let ws = self.editor.root();
        u.horizontal(|ui| widgets::title(ui, &p.name));
        widgets::kv(&mut u, tr("Вид"), kind_title(p.kind), 90.0);
        widgets::kv(&mut u, tr("Формат"), if p.format == workspace::Format::Edt { tr("проект EDT") } else { tr("выгрузка XML") }, 90.0);
        if let Some(v) = &p.platform {
            widgets::kv(&mut u, tr("Платформа"), v, 90.0);
        }
        if let Some(b) = &p.base {
            widgets::kv(&mut u, tr("Для"), b, 90.0);
        }
        u.add_space(10.0);
        u.label(egui::RichText::new(tr("СБОРКА — БЕЗ 1С (Ctrl+B)")).font(kit::sans(T_META)).color(l.text3));
        u.add_space(4.0);
        let out = p.output(&ws);
        u.horizontal(|ui| {
            kit::chip(ui, &p.conversion(), l.accent);
            ui.label(egui::RichText::new(out.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default()).font(kit::medium(T_SMALL)).color(l.text));
        });
        if let Some(b) = self.editor.build.as_mut().filter(|b| b.project == p.root)
            && b.job.running() {
                let note = b.job.lines_from(b.job.line_count().saturating_sub(1)).pop().map(|l| l.text).unwrap_or_default();
                let title = trf("Сборка · {}", &[&proc::duration_text(b.job.elapsed())]);
                if widgets::progress_line(&mut u, id("editor-build"), &title, &note, b.job.fraction()) {
                    b.job.cancel();
                }
            }
        if let Some((root, text, ok)) = &self.editor.last_build
            && *root == p.root {
                u.add(egui::Label::new(egui::RichText::new(text).font(kit::sans(T_META)).color(if *ok { l.ok } else { l.bad })).wrap());
                if *ok && kit::btn(tr("Показать файл")).icon(icons::FOLDER_OPEN).small().ghost().show(&mut u).clicked() {
                    widgets::open_path(out.parent().unwrap_or(&ws));
                }
            }
        widgets::note(&mut u, tr("Наш конвертер: платформа 1С, ibcmd и Java не нужны."));
        // the procedures of the open module
        let Some(d) = self.editor.tabs.get_mut().filter(|d| d.project == p.root) else { return };
        u.add_space(10.0);
        u.label(egui::RichText::new(tr("СТРУКТУРА МОДУЛЯ")).font(kit::sans(T_META)).color(l.text3));
        let items = workspace::outline(&d.text);
        let mut go = None;
        egui::ScrollArea::vertical().id_salt("editor-outline").auto_shrink([false, false]).show(&mut u, |ui| {
            if items.is_empty() {
                widgets::note(ui, tr("В модуле нет процедур и функций"));
            }
            for (line, name, export) in &items {
                let right = if *export { tr("Экспорт") } else { "" };
                if (Row { glyph: icons::HASH, title: name, sub: "", right, right_color: Some(l.accent), selected: false, dim: false, indent: 0.0 }).show(ui, id(("ed-out", line))).clicked() {
                    go = Some(*line);
                }
            }
        });
        if let Some(line) = go {
            d.goto = Some(line);
        }
    }

    /// A tab with unsaved changes asked to close.
    fn editor_confirm(&mut self, ctx: &egui::Context) {
        let Some(i) = self.editor.confirm_close else { return };
        let Some(title) = self.editor.tabs.items.get(i).map(|d| d.title.clone()) else {
            self.editor.confirm_close = None;
            return;
        };
        let mut answer = None;
        egui::Modal::new(id("editor-confirm")).show(ctx, |ui| {
            ui.set_width(360.0);
            widgets::title(ui, &trf("Сохранить «{}»?", &[&title]));
            widgets::note(ui, tr("В модуле есть несохранённые изменения."));
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if kit::btn(tr("Сохранить")).solid().show(ui).clicked() {
                    answer = Some(1);
                }
                if kit::btn(tr("Не сохранять")).show(ui).clicked() {
                    answer = Some(2);
                }
                if kit::btn(tr("Отмена")).ghost().show(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    answer = Some(0);
                }
            });
        });
        match answer {
            Some(1) => {
                if let Some(Err(e)) = self.editor.tabs.items.get_mut(i).map(Doc::save) {
                    self.toast_bad(ctx, tr("Не сохранилось"), e);
                } else {
                    self.editor.tabs.close(i);
                }
                self.editor.confirm_close = None;
            }
            Some(2) => {
                self.editor.tabs.close(i);
                self.editor.confirm_close = None;
            }
            Some(_) => self.editor.confirm_close = None,
            None => {}
        }
    }
}

/// What was asked in «Изменения».
enum GitAct {
    Reload,
    Select(String),
    Commit,
    /// To the module of the chosen file, at this line.
    Open(usize),
}

/// The query builder over a module: the query being built and where its text goes.
pub struct QueryDlg {
    doc: PathBuf,
    /// The literal replaced (its bytes in the module), or none: the text goes in at `at`.
    range: Option<std::ops::Range<usize>>,
    at: usize,
    indent: String,
    /// A new query on an empty line: a whole statement (`Запрос = Новый Запрос; Запрос.Текст = …`), not a bare text.
    statement: bool,
    q: Query,
    tables: Vec<qb::Table>,
    filter: String,
    open: HashSet<String>,
    tab: u8,
    /// Where it was opened: the module and line, for the title.
    place: String,
}

impl Studio {
    /// «Расставить УНИЧТОЖИТЬ»: the query literal at the cursor gets `УНИЧТОЖИТЬ Т` right after the last batch
    /// that uses each temporary table (see [`qb::place_destroys`]).
    fn query_destroys(&mut self, ctx: &egui::Context) {
        let Some(d) = self.editor.tabs.get_mut() else { return };
        let at = d.cursor.unwrap_or(d.text.len()).min(d.text.len());
        let Some((range, text)) = qb::literal_at(&d.text, at) else {
            self.toast_info(ctx, tr("Курсор не в тексте запроса"), tr("Поставьте курсор внутрь строки с пакетным запросом"));
            return;
        };
        let Some(r) = qb::place_destroys(&text) else {
            self.toast_info(ctx, tr("УНИЧТОЖИТЬ уже на своих местах"), tr("Временные таблицы уничтожаются после последнего использования, или их нет"));
            return;
        };
        // the indent of the continued lines (`|`) of the literal, else of its line
        let lit = &d.text[range.clone()];
        let indent: String = match lit.split_once('\n') {
            Some((_, rest)) => rest.chars().take_while(|c| *c == '\t' || *c == ' ').collect(),
            None => {
                let ls = d.text[..range.start].rfind('\n').map_or(0, |i| i + 1);
                d.text[ls..].chars().take_while(|c| *c == '\t' || *c == ' ').collect()
            }
        };
        d.text.replace_range(range, &qb::to_literal(&r.text, &indent));
        d.edits += 1;
        d.edited_at = ctx.input(|i| i.time);
        let mut note = trf("Таблицы: {}. Ctrl+Z — вернуть как было", &[&r.placed.join(", ")]);
        if r.renumbered {
            note = format!("{note}. {}", tr("Номера пакетов сдвинулись: проверьте ВыполнитьПакет()"));
        }
        self.toast_ok(ctx, tr("УНИЧТОЖИТЬ расставлены"), note);
    }

    /// Opens the builder at the cursor of the module: the query of the literal there, or a new one.
    fn query_open(&mut self, ctx: &egui::Context) {
        let Some(d) = self.editor.tabs.get() else { return };
        let at = d.cursor.unwrap_or(d.text.len()).min(d.text.len());
        let found = qb::literal_at(&d.text, at);
        let (range, q) = match &found {
            Some((r, t)) if !t.trim().is_empty() => match qb::parse(t) {
                Some(q) => (Some(r.clone()), q),
                None => {
                    self.toast_info(ctx, tr("Этот запрос конструктор не показывает"), tr("Пакет, ПОМЕСТИТЬ, ОБЪЕДИНИТЬ, ИТОГИ, ИМЕЮЩИЕ или вложенный запрос — правьте его в тексте"));
                    return;
                }
            },
            Some((r, _)) => (Some(r.clone()), Query::default()),
            None => (None, Query::default()),
        };
        let start = range.as_ref().map_or(at, |r| r.start);
        let ls = d.text[..start].rfind('\n').map_or(0, |i| i + 1);
        let le = d.text[start..].find('\n').map_or(d.text.len(), |i| start + i);
        let statement = range.is_none() && d.text[ls..le].trim().is_empty();
        let mut indent: String = d.text[ls..].chars().take_while(|c| *c == '\t' || *c == ' ').collect();
        if statement {
            // an empty line: the indent of the code above it
            let above = d.text[..ls].trim_end_matches(['\n', '\r']).rsplit('\n').find(|l| !l.trim().is_empty()).unwrap_or("");
            indent = above.chars().take_while(|c| *c == '\t' || *c == ' ').collect();
        }
        let line = d.text[..start].matches('\n').count() + 1;
        let place = trf("{} · строка {}", &[&d.title, &line]);
        let doc = d.path.clone();
        // the tables: of this project, else of a configuration of the workspace (a processor reads the base's tables)
        let cur = self.editor.current_project();
        let mut tables = cur.map(|i| qb::project_tables(&self.editor.projects[i].root)).unwrap_or_default();
        if tables.is_empty()
            && let Some(p) = self.editor.projects.iter().find(|p| p.kind == Kind::Configuration) {
                tables = qb::project_tables(&p.root);
            }
        self.editor.query = Some(QueryDlg { doc, range, at: if statement { ls } else { at }, indent, statement, q, tables, filter: String::new(), open: HashSet::new(), tab: 0, place });
    }

    fn query_window(&mut self, ctx: &egui::Context) {
        let l = self.reader.look.clone();
        let Some(dlg) = self.editor.query.as_mut() else { return };
        let mut close = false;
        let mut insert = false;
        let screen = ctx.content_rect();
        let size = vec2((screen.width() - 80.0).min(1240.0), (screen.height() - 80.0).min(760.0));
        egui::Modal::new(id("query-builder")).show(ctx, |ui| {
            ui.set_width(size.x);
            ui.set_height(size.y);
            ui.horizontal(|ui| {
                widgets::title(ui, tr("Конструктор запроса"));
                kit::chip(ui, &dlg.place, l.text2);
                ui.add_space(12.0);
                for (k, t) in [(0u8, tr("Таблицы и поля")), (1, tr("Связи")), (2, tr("Условия")), (3, tr("Порядок")), (4, tr("Текст"))] {
                    if kit::btn(t).ghost().small().on(dlg.tab == k).show(ui).clicked() {
                        dlg.tab = k;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let can = dlg.q.from.is_some();
                    if kit::btn(tr("Вставить в модуль")).icon(icons::CHECK).solid().enabled(can).tip(tr("Текст запроса — на место старого (или под курсор), строки с «|»")).show(ui).clicked() {
                        insert = true;
                    }
                    if kit::btn(tr("Отмена")).ghost().show(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            });
            ui.add_space(8.0);
            let body = ui.available_rect_before_wrap();
            let body = Rect::from_min_size(body.min, vec2(size.x, (size.y - 44.0).max(200.0)));
            let mut bu = ui.new_child(UiBuilder::new().max_rect(body));
            match dlg.tab {
                0 => query_tab_tables(&mut bu, &l, dlg, body),
                1 => query_tab_joins(&mut bu, &l, dlg),
                2 => query_tab_conditions(&mut bu, &l, dlg),
                3 => query_tab_order(&mut bu, &l, dlg),
                _ => {
                    let t = dlg.q.text();
                    egui::ScrollArea::both().id_salt("query-text-all").auto_shrink([false, false]).show(&mut bu, |ui| {
                        ui.add(egui::Label::new(egui::RichText::new(t.replace('\t', "    ")).font(kit::mono(13.0)).color(l.text)).extend().selectable(true));
                    });
                }
            }
            ui.allocate_rect(body, Sense::hover());
        });
        if insert {
            let dlg = self.editor.query.take().unwrap();
            let lit = if dlg.statement {
                let i = &dlg.indent;
                format!("{i}Запрос = Новый Запрос;\n{i}Запрос.Текст =\n{i}\t{};", qb::to_literal(&dlg.q.text(), &format!("{i}\t")))
            } else {
                qb::to_literal(&dlg.q.text(), &dlg.indent)
            };
            let Some(d) = self.editor.tabs.items.iter_mut().find(|d| d.path == dlg.doc) else { return };
            match dlg.range {
                Some(r) if r.end <= d.text.len() => d.text.replace_range(r, &lit),
                _ if dlg.statement => {
                    // the empty line is replaced
                    let at = dlg.at.min(d.text.len());
                    let end = d.text[at..].find('\n').map_or(d.text.len(), |i| at + i);
                    let keep_cr = d.text[at..end].ends_with('\r');
                    d.text.replace_range(at..end, &format!("{lit}{}", if keep_cr { "\r" } else { "" }));
                }
                _ => {
                    let at = dlg.at.min(d.text.len());
                    d.text.insert_str(at, &lit);
                }
            }
            d.edits += 1;
            d.edited_at = ctx.input(|i| i.time);
            self.toast_ok(ctx, tr("Запрос вставлен в модуль"), tr("Ctrl+Z — вернуть как было, Ctrl+S — сохранить"));
        } else if close {
            self.editor.query = None;
        }
    }
}

/// The section of the database a table belongs to, in words.
fn query_group(table: &str) -> &'static str {
    match table.split('.').next().unwrap_or("") {
        "Справочник" => tr("Справочники"),
        "Документ" => tr("Документы"),
        "Перечисление" => tr("Перечисления"),
        "РегистрСведений" => tr("Регистры сведений"),
        "РегистрНакопления" => tr("Регистры накопления"),
        "РегистрБухгалтерии" => tr("Регистры бухгалтерии"),
        "Константа" => tr("Константы"),
        _ => tr("Прочее"),
    }
}

/// Adds a table to the query; a second one is joined by a field of the first that refers to it.
fn query_add_table(dlg: &mut QueryDlg, table: &str) -> String {
    let alias = dlg.q.add_table(table);
    if let (Some(from), Some(j)) = (dlg.q.from.clone(), dlg.q.joins.last_mut())
        && j.source.alias == alias {
            let refers = table.splitn(3, '.').take(2).collect::<Vec<_>>().join(" ");
            let fields = dlg.tables.iter().find(|t| t.name == from.table).map(|t| t.fields.clone()).unwrap_or_default();
            if let Some(f) = fields.iter().find(|f| f.ty == refers) {
                j.on = format!("{}.{} = {alias}.Ссылка", from.alias, f.name);
            }
        }
    alias
}

fn query_tab_tables(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, dlg: &mut QueryDlg, body: Rect) {
    let c1 = Rect::from_min_size(body.min, vec2(340.0, body.height()));
    let c2 = Rect::from_min_size(pos2(c1.right() + GAP, body.top()), vec2(290.0, body.height()));
    let c3 = Rect::from_min_max(pos2(c2.right() + GAP, body.top()), body.max);
    let head = |ui: &mut egui::Ui, t: &str| {
        ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.text3));
    };
    // the database
    let mut u1 = ui.new_child(UiBuilder::new().max_rect(c1));
    u1.set_clip_rect(c1.intersect(ui.clip_rect()));
    head(&mut u1, tr("БАЗА ДАННЫХ"));
    kit::search(&mut u1, id("query-filter"), &mut dlg.filter, tr("Таблица или поле"), 330.0);
    u1.add_space(4.0);
    let filter = dlg.filter.trim().to_lowercase();
    let mut add_table: Option<String> = None;
    let mut add_field: Option<(String, String)> = None;
    egui::ScrollArea::vertical().id_salt("query-db").auto_shrink([false, false]).show(&mut u1, |ui| {
        if dlg.tables.is_empty() {
            widgets::note(ui, tr("Таблиц нет: в рабочей области нет выгрузки конфигурации (XML)"));
        }
        let mut last_group = "";
        for t in &dlg.tables {
            let hit_t = filter.is_empty() || t.name.to_lowercase().contains(&filter);
            let hit_f: Vec<&qb::Field> = t.fields.iter().filter(|f| filter.is_empty() || hit_t || f.name.to_lowercase().contains(&filter)).collect();
            if !hit_t && hit_f.is_empty() {
                continue;
            }
            let g = query_group(&t.name);
            if g != last_group {
                ui.add_space(4.0);
                ui.label(egui::RichText::new(g).font(kit::medium(T_SMALL)).color(l.text2));
                last_group = g;
            }
            let open = dlg.open.contains(&t.name) || (!filter.is_empty() && !hit_t);
            let short = t.name.split_once('.').map(|x| x.1).unwrap_or(&t.name).to_string();
            let virt = !t.virtual_params.is_empty();
            let r = ui.add(egui::Button::new(egui::RichText::new(format!("{} {short}", if open { "▾" } else { "▸" })).font(kit::sans(T_SMALL)).color(l.text)).right_text(egui::RichText::new(if virt { tr("вирт.") } else { "" }).color(l.accent)).frame(false).truncate().min_size(vec2(ui.available_width(), 24.0)));
            let r = r.on_hover_text(tr("Двойной щелчок — в запрос"));
            if r.double_clicked() {
                add_table = Some(t.name.clone());
            } else if r.clicked() && !dlg.open.remove(&t.name) {
                dlg.open.insert(t.name.clone());
            }
            if open {
                for f in hit_f {
                    let r = ui.add(egui::Button::new(egui::RichText::new(format!("      {}", f.name)).font(kit::sans(T_SMALL)).color(l.text)).right_text(egui::RichText::new(&f.ty).color(l.text3)).frame(false).min_size(vec2(ui.available_width(), 22.0)));
                    if r.on_hover_text(tr("Двойной щелчок — поле в запрос")).double_clicked() {
                        add_field = Some((t.name.clone(), f.name.clone()));
                    }
                }
            }
        }
    });
    if let Some(t) = add_table {
        query_add_table(dlg, &t);
    }
    if let Some((t, f)) = add_field {
        let alias = match dlg.q.from.iter().chain(dlg.q.joins.iter().map(|j| &j.source)).find(|s| s.table == t) {
            Some(s) => s.alias.clone(),
            None => query_add_table(dlg, &t),
        };
        dlg.q.fields.push(qb::Sel { expr: format!("{alias}.{f}"), agg: Agg::None, alias: String::new() });
    }
    // the tables of the query and the parameters
    let mut u2 = ui.new_child(UiBuilder::new().max_rect(c2));
    u2.set_clip_rect(c2.intersect(ui.clip_rect()));
    head(&mut u2, tr("ТАБЛИЦЫ ЗАПРОСА"));
    let mut remove: Option<usize> = None;
    let virt_of = |dlg: &QueryDlg, table: &str| dlg.tables.iter().find(|t| t.name == table).map(|t| t.virtual_params).unwrap_or("");
    let sources: Vec<(usize, qb::Source)> = dlg.q.from.iter().cloned().chain(dlg.q.joins.iter().map(|j| j.source.clone())).enumerate().collect();
    if sources.is_empty() {
        widgets::note(&mut u2, tr("Двойной щелчок по таблице слева добавит её сюда"));
    }
    for (i, s) in sources {
        u2.horizontal(|ui| {
            if kit::icon_btn(icons::X, tr("Убрать таблицу и её поля")).small().ghost().show(ui).clicked() {
                remove = Some(i);
            }
            let w = ui.available_width();
            let (r, resp) = ui.allocate_exact_size(vec2(w, 22.0), Sense::hover());
            kit::line(ui.painter(), r.left(), r.center().y, &s.alias, kit::medium(T_SMALL), l.text, w);
            resp.on_hover_text(&s.table);
        });
        u2.label(egui::RichText::new(&s.table).font(kit::sans(T_META)).color(l.text3));
        let vp = virt_of(dlg, &s.table);
        if !vp.is_empty() {
            let src = if i == 0 { dlg.q.from.as_mut().map(|f| &mut f.params) } else { dlg.q.joins.get_mut(i - 1).map(|j| &mut j.source.params) };
            if let Some(p) = src {
                u2.add(egui::TextEdit::singleline(p).font(kit::mono(12.0)).desired_width(280.0).hint_text(vp));
            }
        }
        u2.add_space(4.0);
    }
    if let Some(i) = remove {
        let alias = if i == 0 { dlg.q.from.as_ref().map(|f| f.alias.clone()) } else { dlg.q.joins.get(i - 1).map(|j| j.source.alias.clone()) }.unwrap_or_default();
        if i == 0 {
            // the first join becomes the main table
            dlg.q.from = if dlg.q.joins.is_empty() { None } else { Some(dlg.q.joins.remove(0).source) };
        } else {
            dlg.q.joins.remove(i - 1);
        }
        let pre = format!("{alias}.");
        dlg.q.fields.retain(|f| !f.expr.starts_with(&pre));
    }
    u2.add_space(10.0);
    head(&mut u2, tr("ПАРАМЕТРЫ"));
    let ps = dlg.q.parameters();
    if ps.is_empty() {
        widgets::note(&mut u2, tr("Параметров нет: &Имя в условиях и параметрах таблиц"));
    }
    for p in ps {
        u2.label(egui::RichText::new(format!("&{p}")).font(kit::mono(12.0)).color(l.warn));
    }
    // the fields and the text
    let mut u3 = ui.new_child(UiBuilder::new().max_rect(c3));
    u3.set_clip_rect(c3.intersect(ui.clip_rect()));
    u3.horizontal(|ui| {
        head(ui, tr("ПОЛЯ"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.checkbox(&mut dlg.q.distinct, tr("Различные"));
            ui.add(egui::DragValue::new(&mut dlg.q.first).range(0..=100000));
            ui.label(egui::RichText::new(tr("Первые")).font(kit::sans(T_SMALL)).color(l.text2));
        });
    });
    let fields_h = (c3.height() * 0.45).max(120.0);
    let mut drop: Option<usize> = None;
    let mut up: Option<usize> = None;
    egui::ScrollArea::vertical().id_salt("query-fields").max_height(fields_h).auto_shrink([false, true]).show(&mut u3, |ui| {
        if dlg.q.fields.is_empty() {
            widgets::note(ui, tr("Поля — двойным щелчком по полю таблицы слева"));
        }
        for (i, f) in dlg.q.fields.iter_mut().enumerate() {
            ui.horizontal(|ui| {
                let w = (ui.available_width() - 320.0).max(120.0);
                let (r, resp) = ui.allocate_exact_size(vec2(w, 24.0), Sense::hover());
                kit::line(ui.painter(), r.left(), r.center().y, &f.expr, kit::mono(12.0), l.text, w - 4.0);
                resp.on_hover_text(&f.expr);
                let shown = match f.agg {
                    Agg::None => "—".to_string(),
                    Agg::CountDistinct => tr("Количество различных").to_string(),
                    a => agg_title(a).to_string(),
                };
                egui::ComboBox::from_id_salt(("query-agg", i)).selected_text(shown).width(120.0).show_ui(ui, |ui| {
                    for a in Agg::ALL {
                        let t = if a == Agg::None { "—" } else { agg_title(a) };
                        ui.selectable_value(&mut f.agg, a, t);
                    }
                });
                ui.add(egui::TextEdit::singleline(&mut f.alias).desired_width(110.0).hint_text(tr("имя")));
                if kit::icon_btn(icons::ARROW_UP, tr("Выше")).small().ghost().enabled(i > 0).show(ui).clicked() {
                    up = Some(i);
                }
                if kit::icon_btn(icons::X, tr("Убрать поле")).small().ghost().show(ui).clicked() {
                    drop = Some(i);
                }
            });
        }
    });
    if let Some(i) = up {
        dlg.q.fields.swap(i, i - 1);
    }
    if let Some(i) = drop {
        dlg.q.fields.remove(i);
    }
    u3.add_space(8.0);
    head(&mut u3, tr("ТЕКСТ ЗАПРОСА (меняется вместе с выбором)"));
    let t = dlg.q.text();
    egui::Frame::new().fill(alpha(l.text, 0.04)).corner_radius(8.0).inner_margin(10).show(&mut u3, |ui| {
        egui::ScrollArea::both().id_salt("query-text").auto_shrink([false, false]).show(ui, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(t.replace('\t', "    ")).font(kit::mono(12.0)).color(l.text)).extend());
        });
    });
}

fn agg_title(a: Agg) -> &'static str {
    match a {
        Agg::None => "—",
        Agg::Sum => tr("Сумма"),
        Agg::Count => tr("Количество"),
        Agg::CountDistinct => tr("Количество различных"),
        Agg::Max => tr("Максимум"),
        Agg::Min => tr("Минимум"),
        Agg::Avg => tr("Среднее"),
    }
}

fn query_tab_joins(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, dlg: &mut QueryDlg) {
    let main = dlg.q.from.as_ref().map(|f| f.alias.clone()).unwrap_or_default();
    if dlg.q.joins.is_empty() {
        widgets::note(ui, tr("Связей нет: вторая и следующие таблицы соединяются с первой"));
        return;
    }
    for (i, j) in dlg.q.joins.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(&main).font(kit::medium(T_SMALL)).color(l.text));
            egui::ComboBox::from_id_salt(("query-join", i)).selected_text(join_title(j.kind)).width(150.0).show_ui(ui, |ui| {
                for k in [JoinKind::Left, JoinKind::Inner, JoinKind::Right, JoinKind::Full] {
                    ui.selectable_value(&mut j.kind, k, join_title(k));
                }
            });
            ui.label(egui::RichText::new(&j.source.alias).font(kit::medium(T_SMALL)).color(l.text));
            ui.label(egui::RichText::new(tr("по")).font(kit::sans(T_SMALL)).color(l.text3));
            ui.add(egui::TextEdit::singleline(&mut j.on).font(kit::mono(12.0)).desired_width(520.0));
        });
        ui.add_space(4.0);
    }
}

fn join_title(k: JoinKind) -> &'static str {
    match k {
        JoinKind::Left => tr("Левое"),
        JoinKind::Inner => tr("Внутреннее"),
        JoinKind::Right => tr("Правое"),
        JoinKind::Full => tr("Полное"),
    }
}

fn query_tab_conditions(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, dlg: &mut QueryDlg) {
    widgets::note(ui, tr("Условия соединяются через И; параметры — &Имя"));
    ui.add_space(4.0);
    let mut drop = None;
    for (i, c) in dlg.q.conditions.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if i == 0 { tr("ГДЕ") } else { tr("И") }).font(kit::mono(12.0)).color(l.accent));
            ui.add(egui::TextEdit::singleline(c).font(kit::mono(12.0)).desired_width(640.0).hint_text(tr("Номенклатура.Артикул = &Артикул")));
            if kit::icon_btn(icons::X, tr("Убрать условие")).small().ghost().show(ui).clicked() {
                drop = Some(i);
            }
        });
    }
    if let Some(i) = drop {
        dlg.q.conditions.remove(i);
    }
    if kit::btn(tr("условие")).icon(icons::PLUS).small().show(ui).clicked() {
        dlg.q.conditions.push(String::new());
    }
}

fn query_tab_order(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, dlg: &mut QueryDlg) {
    let mut drop = None;
    for (i, (e, desc)) in dlg.q.order.iter_mut().enumerate() {
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(e.as_str()).font(kit::mono(12.0)).color(l.text));
            ui.checkbox(desc, tr("по убыванию"));
            if kit::icon_btn(icons::X, tr("Убрать")).small().ghost().show(ui).clicked() {
                drop = Some(i);
            }
        });
    }
    if let Some(i) = drop {
        dlg.q.order.remove(i);
    }
    ui.add_space(6.0);
    let names: Vec<String> = dlg.q.fields.iter().map(|f| if f.alias.is_empty() { f.expr.clone() } else { f.alias.clone() }).filter(|n| !dlg.q.order.iter().any(|o| &o.0 == n)).collect();
    if names.is_empty() && dlg.q.order.is_empty() {
        widgets::note(ui, tr("Сначала выберите поля на вкладке «Таблицы и поля»"));
    }
    ui.horizontal_wrapped(|ui| {
        for n in names {
            if kit::btn(&n).icon(icons::PLUS).small().ghost().show(ui).clicked() {
                dlg.q.order.push((n, false));
            }
        }
    });
}

/// What was asked of the form in the window.
enum FormAct {
    Shift(bool),
    Add(formxml::NewKind),
    Delete,
    Title(String),
    Visible(bool),
    Undo,
    Redo,
    /// A field for the data path; a check box for a boolean.
    Field(String, bool),
    /// A table for the rows at the path, with these columns (path, boolean).
    Table(String, Vec<(String, bool)>),
    /// A button for the command.
    Button(String),
    /// A new command of the form, with its handler in the module.
    Command(String),
    /// A simple property of the chosen element: set, or back to its default.
    Prop(&'static str, Option<String>),
    /// An event of the element (or of the form, `None`): its handler made (with the procedure in the module) or removed.
    Event { element: Option<String>, event: &'static str, handler: Option<String>, params: &'static str },
    /// To the procedure in the module.
    Code(String),
}

/// The kind of an element of a form in words.
fn tag_title(tag: &str) -> &'static str {
    match tag {
        "UsualGroup" => tr("Группа"),
        "ColumnGroup" => tr("Группа колонок"),
        "Pages" => tr("Страницы"),
        "Page" => tr("Страница"),
        "InputField" => tr("Поле ввода"),
        "LabelField" => tr("Поле надписи"),
        "CheckBoxField" => tr("Флажок"),
        "RadioButtonField" => tr("Переключатель"),
        "PictureField" => tr("Поле картинки"),
        "LabelDecoration" => tr("Надпись"),
        "PictureDecoration" => tr("Картинка"),
        "Button" => tr("Кнопка"),
        "Table" => tr("Таблица"),
        "CommandBar" | "AutoCommandBar" => tr("Командная панель"),
        "ButtonGroup" => tr("Группа кнопок"),
        "Popup" => tr("Подменю"),
        _ => tr("Поле"),
    }
}

fn tag_glyph(tag: &str) -> char {
    match tag {
        "UsualGroup" | "ColumnGroup" | "ButtonGroup" => icons::LAYERS,
        "Pages" | "Page" => icons::LAYOUT_GRID,
        "LabelDecoration" | "LabelField" => icons::TYPE,
        "CheckBoxField" | "RadioButtonField" => icons::CHECK,
        "PictureField" | "PictureDecoration" => icons::IMAGE,
        "Button" | "Popup" => icons::MOUSE_POINTER_CLICK,
        "Table" => icons::TABLE_2,
        "CommandBar" | "AutoCommandBar" => icons::ROWS_3,
        _ => icons::TEXT,
    }
}

fn byte_index(text: &str, ch: usize) -> usize {
    text.char_indices().nth(ch).map_or(text.len(), |x| x.0)
}

fn cand_glyph(k: CandKind) -> (&'static str, fn(&onec_reader_ui::theme::Look) -> egui::Color32) {
    match k {
        CandKind::Variable => ("x", |l| l.text2),
        CandKind::Method => ("ƒ", |l| l.accent),
        CandKind::Module => ("M", |l| l.ok),
        CandKind::Meta => ("▦", |l| l.ok),
        CandKind::Property => ("◆", |l| l.warn),
        CandKind::Global => ("ƒ", |l| l.warn),
        CandKind::Type => ("T", |l| l.accent),
        CandKind::Event => ("⚡", |l| l.warn),
        CandKind::Keyword => ("K", |l| l.text3),
    }
}

/// The list of completion at `at`; the row clicked, if any.
fn completion_list(ctx: &egui::Context, l: &onec_reader_ui::theme::Look, font: &egui::FontId, at: egui::Pos2, items: &[Cand], sel: usize) -> Option<usize> {
    let mut clicked = None;
    let row_h = 24.0;
    egui::Area::new(id("editor-complete"))
        .order(egui::Order::Foreground)
        .fixed_pos(at)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.global_style()).fill(onec_reader_ui::theme::mix(l.bg, l.text, 0.05)).stroke(Stroke::new(1.0, alpha(l.text, 0.18))).inner_margin(4).show(ui, |ui| {
                ui.set_width(440.0);
                egui::ScrollArea::vertical().max_height(row_h * 10.0 + 4.0).auto_shrink([false, true]).show(ui, |ui| {
                    for (k, c) in items.iter().enumerate() {
                        let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), row_h), Sense::click());
                        if k == sel {
                            ui.painter().rect_filled(r, 4.0, alpha(l.accent, 0.22));
                            resp.scroll_to_me(None);
                        } else if resp.hovered() {
                            ui.painter().rect_filled(r, 4.0, alpha(l.text, 0.06));
                        }
                        let (g, color) = cand_glyph(c.kind);
                        ui.painter().text(pos2(r.left() + 14.0, r.center().y), egui::Align2::CENTER_CENTER, g, kit::mono(12.0), color(l));
                        let w = kit::line_right(ui.painter(), r.right() - 8.0, r.center().y, &c.detail, kit::sans(T_META), l.text3);
                        kit::line(ui.painter(), r.left() + 30.0, r.center().y, &c.label, egui::FontId::new(font.size.min(14.0), font.family.clone()), l.text, (r.width() - w - 46.0).max(60.0));
                        if resp.clicked() {
                            clicked = Some(k);
                        }
                    }
                });
                ui.label(egui::RichText::new(tr("Enter или Tab — вставить, ↑↓ — выбрать, Esc — закрыть, F1 — справка")).font(kit::sans(T_META)).color(l.text3));
            });
        });
    clicked
}

/// The hint of the call over the cursor line: the signature, the parameter the cursor is at and its text.
fn call_hint(ctx: &egui::Context, l: &onec_reader_ui::theme::Look, font: &egui::FontId, at: egui::Pos2, s: &Sig, n: usize) {
    let mono = egui::FontId::new(font.size.min(13.0), font.family.clone());
    let mut job = LayoutJob::default();
    let fmt = |c: egui::Color32| TextFormat { font_id: mono.clone(), color: c, ..Default::default() };
    // the signature with the current parameter in colour
    match (s.label.find('('), s.label.rfind(')')) {
        (Some(a), Some(b)) if a < b => {
            job.append(&s.label[..=a], 0.0, fmt(l.text));
            let parts: Vec<&str> = s.label[a + 1..b].split(", ").collect();
            for (k, p) in parts.iter().enumerate() {
                if k > 0 {
                    job.append(", ", 0.0, fmt(l.text2));
                }
                job.append(p, 0.0, if k == n || (k + 1 == parts.len() && n >= parts.len()) { TextFormat { background: alpha(l.accent, 0.25), ..fmt(l.accent) } } else { fmt(l.text2) });
            }
            job.append(&s.label[b..], 0.0, fmt(l.text));
        }
        _ => job.append(&s.label, 0.0, fmt(l.text)),
    }
    let param = s.params.get(n.min(s.params.len().saturating_sub(1)));
    let lines = 1 + param.is_some() as usize;
    egui::Area::new(id("editor-hint"))
        .order(egui::Order::Foreground)
        .fixed_pos(at - vec2(4.0, 30.0 + 20.0 * (lines - 1) as f32))
        .interactable(false)
        .show(ctx, |ui| {
            egui::Frame::popup(&ctx.global_style()).fill(onec_reader_ui::theme::mix(l.bg, l.text, 0.05)).stroke(Stroke::new(1.0, alpha(l.text, 0.18))).inner_margin(egui::Margin::symmetric(8, 4)).show(ui, |ui| {
                ui.set_max_width(620.0);
                ui.label(job);
                if let Some((name, text)) = param {
                    let first = text.lines().next().unwrap_or("");
                    ui.label(egui::RichText::new(if first.is_empty() { name.clone() } else { format!("{name} — {first}") }).font(kit::sans(T_META)).color(l.text3));
                }
            });
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ED-5b: a form of an EDT project opens from its module, takes a table and is written back as Form.form,
    /// and the project still builds into an .epf with the table in it.
    #[test]
    fn edt_form_edit_and_build() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/onec-convert/tests/fixtures/tool-edt");
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join("tool-edt");
        assert!(std::process::Command::new("cp").arg("-r").arg(&src).arg(&copy).status().unwrap().success());
        let form_dir = copy.join("src/ExternalDataProcessors/Tool1C/Forms/Форма");
        let before = std::fs::read(form_dir.join("Form.form")).unwrap();
        let mut f = FormDoc::open(&form_dir.join("Module.bsl")).expect("форма EDT");
        assert!(f.is_edt() && !f.form.items.is_empty());
        // unchanged: written back byte for byte
        f.save().unwrap();
        assert_eq!(std::fs::read(form_dir.join("Form.form")).unwrap(), before);
        let a = formedit::attributes(&f.text);
        let cols: Vec<(String, bool)> = formedit::columns_of(&a, "Расширения").iter().take(2).map(|c| (c.path.clone(), c.boolean())).collect();
        let first = f.form.items[0].name.clone();
        let (t, n) = formedit::add_table(&f.text, Some(&first), "Расширения", &cols).unwrap();
        f.set(t);
        f.save().unwrap();
        assert_eq!(n, "Расширения1");
        let again = FormDoc::open(&form_dir.join("Module.bsl")).unwrap();
        assert!(again.form.find("Расширения1").is_some_and(|t| t.children.len() == 2), "таблица после записи");
        let epf = dir.path().join("t.epf");
        onec_convert::api::convert("edt2epf", &copy, &epf).unwrap();
        let back = dir.path().join("back");
        std::fs::create_dir_all(&back).unwrap();
        onec_convert::api::convert("epf2xml", &epf, &back).unwrap();
        let x = std::fs::read_to_string(back.join("Tool1C/Forms/Форма/Ext/Form.xml")).unwrap();
        assert!(x.contains("<Table name=\"Расширения1\"") && x.contains("<DataPath>Расширения.Имя</DataPath>"));
    }
}
