//! The code of the configuration, laid out as in the Designer: the tree of classes, objects and modules takes
//! the place of the list of tables; the chosen module, its form or the properties of an object fill the page.
//! The text folds by procedures, regions, conditions and loops; a click on a method goes to it, the right button
//! finds where it is used.
use crate::i18n::{tr, trf};
use crate::editor::{self, Diag, Palette};
use crate::jobs::{self, Job};
use crate::kit::{self, Tone};
use crate::theme::{self, alpha, S3};
use crate::{formview, icons, App, Done};
use eframe::egui::{
    self, pos2, text::LayoutJob, vec2, Id, Rect, Sense, Stroke, TextFormat, UiBuilder,
};
use onec_1cd::bsl::{self, Block, BlockKind};
use onec_1cd::forms;
use onec_1cd::modules::{self, Method, Module, Use};
use onec_1cd::objects;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

const TREE_H: f32 = 26.0;

/// Lines of a module, or why it could not be read.
type Lines = Result<Arc<Vec<String>>, String>;
/// Elements of a form, or why they could not be read.
type Layout = Result<Arc<Vec<forms::Element>>, String>;
/// The search of uses: the places and whether there are more.
type UsesJob = Job<(Vec<Use>, bool)>;
/// Properties of an object, or why they could not be read.
pub type Props = Result<Arc<objects::Object>, String>;
/// Uses of a word: the word, the places, whether there are more.
type Uses = (String, Vec<Use>, bool);

/// How a form is shown.
#[derive(Clone, Copy, PartialEq, Default)]
pub enum FormMode {
    /// What the form is: its object, elements, handlers.
    #[default]
    Props,
    /// The form as a window.
    Form,
    /// The module of the form.
    Code,
}

#[derive(Default)]
pub struct Code {
    pub modules: Option<Arc<Vec<Module>>>,
    /// The list: its table, the modules, and whether objects already have their names (see `named`).
    pub job: Option<Job<(&'static str, Vec<Module>, bool)>>,
    /// The list has the names of objects. Without the name map it is shown at once with uuids for names and
    /// named in the background once the map is read (`name_job`); the index of methods and the export wait.
    named: bool,
    /// Naming the list: the named list and where each module went (`moved[old] = new`).
    name_job: Option<Job<(Vec<Module>, Vec<usize>)>>,
    /// The table the modules come from: CONFIG, or CONFIGSAVE when CONFIG is empty; "" in an empty base.
    pub table: &'static str,
    pub error: Option<String>,
    pub filter: String,
    /// Modules that pass the filter (indices), kept until the filter or the list changes.
    shown: Option<(String, Arc<Vec<usize>>)>,
    /// studio: objects without modules that pass the filter (roles, subsystems…), kept with `shown`.
    extra: Arc<Vec<(String, String)>>,
    /// studio: what the filter searches in, lowercased once per list of modules (by the list's address).
    hay: Option<(usize, Arc<Vec<String>>)>,
    /// studio: the rows of the tree, kept while nothing they depend on changes (by a fingerprint).
    rows: Option<(u64, Arc<Vec<TreeRow>>)>,
    /// studio: the subsystem the tree is filtered by («Продажи/Розница»), as in the Designer.
    pub subsystem: Option<String>,
    pub chosen: Option<usize>,
    /// The chosen module's lines and blocks, or why it could not be read.
    text: Option<(usize, Lines, Arc<Vec<Block>>)>,
    /// Folded blocks of the chosen module, by their first line.
    folded: HashSet<usize>,
    pub find: String,
    /// The line to bring into view, and the last line found.
    scroll_to: Option<usize>,
    found_at: Option<usize>,
    /// The line jumped to, lit for a moment.
    flash: Option<(usize, f64)>,
    /// Open nodes of the tree: «Справочники», «Справочники/Номенклатура», «Справочники/Номенклатура/Формы».
    pub open: HashSet<String>,
    /// Regions folded in the outline under a module in the tree: «модуль/строка».
    outline_closed: HashSet<String>,
    /// Depths of brackets at the lines of a text (by the address of the text).
    depths: Option<(usize, Arc<Vec<usize>>)>,
    pub form_mode: FormMode,
    /// The layout of the chosen form; open pages of its tabs.
    form: Option<(usize, Layout)>,
    pages: formview::Pages,
    /// Methods of all modules, read in the background, to go to a method of another module.
    index: Option<Arc<Vec<Method>>>,
    index_job: Option<Job<Vec<Method>>>,
    /// Where a word is used: the search running and the last result.
    uses_job: Option<(String, UsesJob)>,
    uses: Option<Uses>,
    /// The first line on screen, for «Назад».
    top: usize,
    /// The word a context menu was opened on: line, word before the dot, word.
    menu: Option<(usize, Option<String>, String)>,
    /// Places left by a jump, for «Назад».
    history: Vec<(usize, usize)>,
    /// The object whose properties are shown instead of a module: (class, object).
    pub object: Option<(String, String)>,
    /// Width of the tree.
    pub side_w: f32,
    /// The window of the settings of the editor is open.
    pub settings_open: bool,
    /// The chosen module is being edited in `edit_buf`.
    editing: bool,
    edit_buf: String,
    /// Texts changed here, by module: they are shown, saved and exported instead of those of the base.
    edits: HashMap<usize, Arc<Vec<String>>>,
    /// Remarks of the last check of a module, and the check running.
    diags: Option<(usize, Arc<Vec<Diag>>)>,
    check_job: Option<(usize, Job<Vec<Diag>>)>,
    /// The list under the text shows the remarks of the check instead of uses.
    problems: bool,
    /// The module the automatic check was started for.
    auto_checked: Option<usize>,
    /// studio: the module whose text changed after a check: checked again.
    recheck: Option<usize>,
    /// Types of objects by uuid, for the types of attributes; read once an object is opened.
    pub refs: Option<Arc<HashMap<String, String>>>,
    pub refs_job: Option<Job<HashMap<String, String>>>,
    /// The properties of the object shown, or why they could not be read.
    pub props: Option<((String, String), Props)>,
}

impl Code {
    /// The list was named and sorted again: what points at a module by its place follows it
    /// (`moved[old] = new`); what was worked out from the old order is worked out again.
    fn moved(&mut self, moved: &[usize]) {
        let to = |i: usize| moved.get(i).copied().unwrap_or(i);
        self.chosen = self.chosen.map(to);
        if let Some(t) = self.text.as_mut() {
            t.0 = to(t.0);
        }
        if let Some(f) = self.form.as_mut() {
            f.0 = to(f.0);
        }
        self.edits = std::mem::take(&mut self.edits).into_iter().map(|(i, v)| (to(i), v)).collect();
        if let Some(d) = self.diags.as_mut() {
            d.0 = to(d.0);
        }
        if let Some(j) = self.check_job.as_mut() {
            j.0 = to(j.0);
        }
        self.auto_checked = self.auto_checked.map(to);
        self.recheck = self.recheck.map(to);
        for h in &mut self.history {
            h.0 = to(h.0);
        }
        if let Some(u) = self.uses.as_mut() {
            for x in &mut u.1 {
                x.module = to(x.module);
            }
        }
        // a search running over the old list would answer with old places
        self.uses_job = None;
        self.index = None;
        self.index_job = None;
        // «#m<i>» and «#<i>/<line>»: folded outlines under a module
        self.outline_closed = std::mem::take(&mut self.outline_closed)
            .into_iter()
            .map(|k| {
                if let Some(n) = k.strip_prefix("#m").and_then(|n| n.parse::<usize>().ok()) {
                    return format!("#m{}", to(n));
                }
                if let Some((n, line)) = k.strip_prefix('#').and_then(|r| r.split_once('/')) {
                    if let Ok(n) = n.parse::<usize>() {
                        return format!("#{}/{line}", to(n));
                    }
                }
                k
            })
            .collect();
        self.shown = None;
        self.hay = None;
        self.rows = None;
    }
}

fn filter_id() -> Id {
    Id::NULL.with("code-filter")
}

impl App {
    fn code_poll(&mut self, ctx: &egui::Context) {
        if let Some(r) = self.code.job.as_mut().and_then(Job::poll) {
            self.code.job = None;
            match r {
                Ok((t, m, named)) => {
                    self.code.table = t;
                    self.code.modules = Some(Arc::new(m));
                    self.code.named = named;
                }
                Err(e) if jobs::cancelled(&e) => {}
                Err(e) => {
                    self.code.error = Some(format!("{e:#}"));
                    self.toasts
                        .push(ctx, Tone::Bad, tr("Модули не прочитались"), format!("{e:#}"));
                }
            }
        }
        // the list does not wait for the names of objects: from the cache it has them, else it is read with uuids
        // for names and named once the name map is there
        if self.code.modules.is_none() && self.code.job.is_none() && self.code.error.is_none() {
            if let Some(db) = self.db.clone() {
                let names = self.names.clone();
                self.code.job = Some(Job::spawn(
                    ctx,
                    tr("модули конфигурации"),
                    move |p| {
                        if db.is_sources() {
                            return Ok((onec_1cd::sources::TABLE, onec_1cd::sources::modules(&db.path)?, true));
                        }
                        match onec_1cd::config::main_table(&db) {
                            Some(t) => {
                                // the list of this very base file is kept in the cache
                                let cache = onec_core::paths::cache_dir().join("modules");
                                if let Some(m) = onec_1cd::modcache::load_list(&db, t, &cache) {
                                    return Ok((t, m, true));
                                }
                                let Some(names) = names else {
                                    return Ok((t, modules::list_unnamed(&db, t, p)?, false));
                                };
                                let m = modules::list(&db, t, &names, p)?;
                                let _ = onec_1cd::modcache::save_list(&db, t, &cache, &m);
                                Ok((t, m, true))
                            }
                            None => Ok(("", Vec::new(), true)),
                        }
                    },
                ));
            }
        }
        if let Some(r) = self.code.name_job.as_mut().and_then(Job::poll) {
            self.code.name_job = None;
            match r {
                Ok((m, moved)) => {
                    self.code.modules = Some(Arc::new(m));
                    self.code.named = true;
                    self.code.moved(&moved);
                }
                Err(e) if jobs::cancelled(&e) => {}
                Err(_) => self.code.named = true,
            }
        }
        if !self.code.named && self.code.name_job.is_none() {
            if let (Some(db), Some(mods)) = (self.db.clone(), self.code.modules.clone()) {
                if let Some(names) = self.names.clone() {
                    let t = self.code.table;
                    self.code.name_job = Some(Job::spawn(ctx, tr("модули конфигурации"), move |_| {
                        let mut m = (*mods).clone();
                        let moved = modules::apply_names(&mut m, &names);
                        let cache = onec_core::paths::cache_dir().join("modules");
                        let _ = onec_1cd::modcache::save_list(&db, t, &cache, &m);
                        Ok((m, moved))
                    }));
                } else if self.names_error.is_some() {
                    // no names: the list stays with uuids
                    self.code.named = true;
                }
            }
        }
        // studio: the tree of objects and subsystems, once the modules are there
        if let Some(r) = self.meta_job.as_mut().and_then(Job::poll) {
            self.meta_job = None;
            self.meta = Some(Arc::new(r.unwrap_or_default()));
            self.code.shown = None;
        }
        if self.meta.is_none() && self.meta_job.is_none() && self.code.modules.is_some() && self.code.named && !self.code.table.is_empty() {
            if let (Some(db), Some(names)) = (self.db.clone(), self.names.clone()) {
                let t = self.code.table;
                self.meta_job = Some(Job::spawn(ctx, tr("объекты и подсистемы"), move |_| {
                    if db.is_sources() {
                        Ok(onec_1cd::sources::from_dir(&db.path))
                    } else {
                        onec_1cd::sources::from_db(&db, t, &names)
                    }
                }));
            }
        }
        // the methods of all modules, once the list is there
        if let Some(r) = self.code.index_job.as_mut().and_then(Job::poll) {
            self.code.index_job = None;
            if let Ok(v) = r {
                self.code.index = Some(Arc::new(v));
            }
        }
        if self.code.index.is_none() && self.code.index_job.is_none() && self.code.named {
            if let (Some(db), Some(mods)) = (self.db.clone(), self.code.modules.clone()) {
                if !mods.is_empty() {
                    let t = self.code.table;
                    self.code.index_job =
                        Some(Job::spawn(ctx, tr("методы модулей"), move |p| {
                            let cache = onec_core::paths::cache_dir().join("modules");
                            if let Some(v) = onec_1cd::modcache::load_methods(&db, t, &cache, &mods) {
                                return Ok(v);
                            }
                            let v = modules::method_index(&db, t, &mods, p)?;
                            let _ = onec_1cd::modcache::save_methods(&db, t, &cache, &mods, &v);
                            Ok(v)
                        }));
                }
            }
        }
        if let Some((w, j)) = self.code.uses_job.as_mut() {
            if let Some(r) = j.poll() {
                let w = w.clone();
                self.code.uses_job = None;
                match r {
                    Ok((v, more)) => self.code.uses = Some((w, v, more)),
                    Err(e) if jobs::cancelled(&e) => {}
                    Err(e) => self
                        .toasts
                        .push(ctx, Tone::Bad, tr("Поиск не удался"), format!("{e:#}")),
                }
            }
        }
        if let Some((i, j)) = self.code.check_job.as_mut() {
            if let Some(r) = j.poll() {
                let i = *i;
                self.code.check_job = None;
                match r {
                    Ok(v) => {
                        let n = v.len();
                        self.code.diags = Some((i, Arc::new(v)));
                        self.code.problems = true;
                        if n == 0 {
                            self.toasts.push(ctx, Tone::Ok, tr("Замечаний нет"), "");
                        }
                    }
                    Err(e) if jobs::cancelled(&e) => {}
                    Err(e) => {
                        self.toasts
                            .push(ctx, Tone::Bad, tr("Проверка не удалась"), format!("{e:#}"))
                    }
                }
            }
        }
    }

    /// Ends the editing of the chosen module: the text typed becomes its text.
    fn commit_edit(&mut self) {
        if !self.code.editing {
            return;
        }
        self.code.editing = false;
        let Some(i) = self.code.chosen else { return };
        let lines: Vec<String> = self.code.edit_buf.split('\n').map(str::to_string).collect();
        self.set_text(i, lines);
    }

    /// Puts a new text for a module: shown, saved and exported instead of that of the base.
    fn set_text(&mut self, i: usize, lines: Vec<String>) {
        let same = matches!(&self.code.text, Some((k, Ok(t), _)) if *k == i && **t == lines);
        if same {
            return;
        }
        let lines = Arc::new(lines);
        self.code.edits.insert(i, lines.clone());
        let blocks = Arc::new(bsl::blocks(&lines));
        self.code.text = Some((i, Ok(lines), blocks));
        self.code.folded.clear();
        // the remarks were about the old text: checked again
        if self.code.diags.as_ref().is_some_and(|(k, _)| *k == i) {
            self.code.diags = None;
            self.code.recheck = Some(i);
        }
    }

    /// Fixes remarks of the check (indices into the remarks of module `i`); the rest stay, moved with the text.
    fn apply_fixes(&mut self, ctx: &egui::Context, i: usize, which: &[usize]) {
        self.commit_edit();
        let (Some((_, Ok(t), _)), Some((k, d))) = (self.code.text.clone(), self.code.diags.clone())
        else {
            return;
        };
        if k != i {
            return;
        }
        let mut lines: Vec<String> = (*t).clone();
        let mut diags: Vec<Diag> = (*d).clone();
        let mut order: Vec<usize> = which.to_vec();
        // from the bottom up: a fix does not move what is still to be fixed above it
        order.sort_by_key(|&n| std::cmp::Reverse((diags[n].line, diags[n].col)));
        let mut fixed = vec![false; diags.len()];
        for n in order {
            let before = lines.len();
            if editor::fix(&mut lines, &diags[n]) {
                fixed[n] = true;
                let gone = before - lines.len();
                if gone > 0 {
                    let at = diags[n].line;
                    for x in diags.iter_mut() {
                        if x.line > at {
                            x.line = x.line.saturating_sub(gone);
                            x.end_line = x.end_line.saturating_sub(gone);
                        }
                    }
                }
            }
        }
        let count = fixed.iter().filter(|f| **f).count();
        let rest: Vec<Diag> = diags
            .into_iter()
            .zip(fixed)
            .filter(|(_, f)| !f)
            .map(|(d, _)| d)
            .collect();
        if count == 0 {
            self.toasts.push(
                ctx,
                Tone::Info,
                tr("Исправлять нечего"),
                tr("Текст уже изменился: проверьте модуль снова"),
            );
            return;
        }
        let lines = Arc::new(lines);
        self.code.edits.insert(i, lines.clone());
        let blocks = Arc::new(bsl::blocks(&lines));
        self.code.text = Some((i, Ok(lines), blocks));
        self.code.diags = Some((i, Arc::new(rest)));
        self.code.recheck = Some(i);
        self.toasts.push(
            ctx,
            Tone::Ok,
            trf("Исправлено: {}", &[&count]),
            tr("Модуль изменён в окне; сохранить в файл — кнопка с дискетой"),
        );
    }

    /// studio: checks the text of a module with our own rules (edtconv check), in the background.
    fn check(&mut self, ctx: &egui::Context, i: usize, lines: &[String]) {
        let text = lines.join("\n");
        let max_line = self.settings.code_max_line as usize;
        let path = match self.code.modules.as_ref().and_then(|m| m.get(i)) {
            Some(m) => editor::module_path(&m.class, &m.object, &m.kind),
            None => String::new(),
        };
        self.code.recheck = None;
        self.code.check_job = Some((
            i,
            Job::spawn(ctx, tr("проверка модуля"), move |_| Ok(editor::analyze(&path, &text, max_line))),
        ));
        self.code.problems = true;
    }

    /// Opens a module at a line; the place left goes to the history when `remember`.
    pub(crate) fn code_go(&mut self, module: usize, line: usize, remember: bool) {
        if self.code.chosen != Some(module) {
            self.commit_edit();
        }
        if remember {
            if let (Some(i), Some(top)) = (self.code.chosen, self.code_top_line()) {
                self.code.history.push((i, top));
            }
        }
        self.code.object = None;
        self.code.chosen = Some(module);
        self.code.scroll_to = Some(line);
        self.code.found_at = None;
        self.code.flash = None;
        self.code.pending_flash(line);
        // a form opens on its code when a line of its module is asked for
        if let Some(m) = self.code.modules.as_ref().and_then(|v| v.get(module)) {
            if m.kind.starts_with("Форма ") && line > 0 {
                self.code.form_mode = FormMode::Code;
            }
            let key = format!("{}/{}", m.class, m.object);
            self.code.open.insert(m.class.clone());
            self.code.open.insert(key.clone());
            if let Some(f) = folder_of(m) {
                self.code.open.insert(format!("{key}/{f}"));
                if f == "Формы" {
                    self.code.open.insert(format!("{key}/{f}/{}", m.kind));
                }
            }
        }
    }

    fn code_top_line(&self) -> Option<usize> {
        Some(self.code.scroll_to.unwrap_or(self.code.top))
    }

    /// Where a method named at the pointer is declared: in the module itself, in the module named before the
    /// dot (a common module or a manager), or among exported methods of common modules.
    fn resolve(
        &self,
        here: usize,
        qual: Option<&str>,
        word: &str,
        blocks: &[Block],
    ) -> Option<(usize, usize)> {
        let w = word.to_lowercase();
        let mods = self.code.modules.as_ref()?;
        if qual.is_none() {
            if let Some(b) = blocks.iter().find(|b| {
                matches!(b.kind, BlockKind::Procedure | BlockKind::Function)
                    && b.name.to_lowercase() == w
            }) {
                return Some((here, b.start));
            }
        }
        let index = self.code.index.as_ref()?;
        let named = index.iter().filter(|m| m.name.to_lowercase() == w);
        match qual {
            Some(q) => {
                let q = q.to_lowercase();
                // `ОбщийМодуль.Метод` or `Справочники.Валюты.Метод` (the manager module)
                named
                    .filter(|m| m.export && mods[m.module].object.to_lowercase() == q)
                    .min_by_key(|m| {
                        (
                            mods[m.module].class != "ОбщиеМодули",
                            !mods[m.module].kind.contains("менеджера"),
                        )
                    })
                    .map(|m| (m.module, m.line))
            }
            None => named
                .filter(|m| m.export && mods[m.module].class == "ОбщиеМодули")
                .map(|m| (m.module, m.line))
                .next(),
        }
    }

    /// Starts the search of the places where `word` is used, in all modules.
    fn find_uses(&mut self, ctx: &egui::Context, word: String) {
        let (Some(db), Some(mods)) = (self.db.clone(), self.code.modules.clone()) else {
            return;
        };
        let t = self.code.table;
        let w = word.clone();
        self.code.uses = None;
        self.code.uses_job = Some((
            word,
            Job::spawn(ctx, tr("где используется"), move |p| {
                modules::find_uses(&db, t, &mods, &w, 2000, p)
            }),
        ));
    }

    /// The tree of the configuration, in place of the list of tables.
    pub fn code_side(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        self.code_poll(&ctx);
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
        let field = kit::search(
            &mut ui,
            filter_id(),
            &mut self.code.filter,
            tr("Найти модуль или объект"),
            inner.width(),
        );
        if field.response.changed() {
            self.code.shown = None;
        }
        let Some(mods) = self.code.modules.clone() else {
            ui.add_space(S3);
            let (text, f) = match (&self.code.job, &self.code.error, &self.names_job) {
                (_, Some(e), _) => (trf("Модули не прочитались: {}", &[&e]), 0.0),
                (Some(j), _, _) => (
                    tr("Читаю модули конфигурации…").to_string(),
                    j.progress.fraction(),
                ),
                (None, _, Some(_)) => (tr("Читаю имена объектов…").to_string(), 0.0),
                _ => (tr("Модули не найдены").to_string(), 0.0),
            };
            ui.label(
                egui::RichText::new(text)
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text2),
            );
            let (r, _) =
                ui.allocate_exact_size(vec2(inner.width().min(260.0), 4.0), Sense::hover());
            kit::progress(&ui, Id::NULL.with("code-progress"), r, f);
            return;
        };
        // studio: the subsystem filter, as in the Designer: only what the subsystem (and those under it) holds
        let meta = self.meta.clone();
        if let Some(m) = &meta {
            if !m.subsystems.is_empty() {
                let mut sub = self.code.subsystem.clone();
                let label = sub.clone().map(|p| p.rsplit('/').next().unwrap_or("").to_string()).unwrap_or_else(|| tr("Все подсистемы").to_string());
                ui.horizontal(|ui| {
                    kit::icon(ui.painter(), ui.cursor().min + vec2(8.0, 12.0), icons::LIST_FILTER, 13.0, if sub.is_some() { l.accent } else { l.text3 });
                    ui.add_space(20.0);
                    egui::ComboBox::from_id_salt("code-subsystem")
                        .selected_text(label)
                        .width(inner.width() - 60.0)
                        .show_ui(ui, |ui| {
                            ui.selectable_value(&mut sub, None, tr("Все подсистемы"));
                            for (p, depth) in m.subsystem_paths() {
                                let name = format!("{}{}", "    ".repeat(depth), p.rsplit('/').next().unwrap_or(""));
                                ui.selectable_value(&mut sub, Some(p.clone()), name);
                            }
                        });
                    if sub.is_some() && kit::icon_btn(icons::X, tr("Снять отбор по подсистеме")).small().show(ui).clicked() {
                        sub = None;
                    }
                });
                if sub != self.code.subsystem {
                    self.code.subsystem = sub;
                    self.code.shown = None;
                }
            }
        }
        let key = format!(
            "{}\u{1}{}\u{1}{}",
            self.code.filter.to_lowercase(),
            self.code.subsystem.as_deref().unwrap_or(""),
            meta.as_ref().map_or(0, |m| m.objects.len())
        );
        if self.code.shown.as_ref().is_none_or(|(k, _)| *k != key) {
            let t_shown = std::time::Instant::now();
            let _t = TraceOnDrop(t_shown, "shown");
            let low = self.code.filter.to_lowercase();
            let words: Vec<&str> = low.split_whitespace().collect();
            let addr = Arc::as_ptr(&mods) as usize;
            if self.code.hay.as_ref().is_none_or(|(a, _)| *a != addr) {
                // the file name too: a module can be found by the uuid of its object
                let h: Vec<String> = mods.iter().map(|m| format!("{} {}", m.title(), m.file).to_lowercase()).collect();
                self.code.hay = Some((addr, Arc::new(h)));
            }
            let hay = self.code.hay.as_ref().map(|(_, h)| h.clone()).unwrap_or_default();
            let within: Option<HashSet<String>> = self
                .code
                .subsystem
                .as_deref()
                .and_then(|p| meta.as_ref()?.find(p))
                .map(onec_1cd::sources::members);
            let inside = |class: &str, object: &str| within.as_ref().is_none_or(|w| w.contains(&format!("{class}.{object}")));
            let v: Vec<usize> = (0..mods.len())
                .filter(|&i| words.iter().all(|w| hay[i].contains(w)) && inside(&mods[i].class, &mods[i].object))
                .collect();
            let with_modules: HashSet<(&str, &str)> = mods.iter().map(|m| (m.class.as_str(), m.object.as_str())).collect();
            let extra: Vec<(String, String)> = meta
                .as_ref()
                .map(|m| {
                    m.objects
                        .iter()
                        .filter(|(c, o)| !with_modules.contains(&(c.as_str(), o.as_str())))
                        .filter(|(c, o)| {
                            let t = format!("{c}.{o}").to_lowercase();
                            words.iter().all(|w| t.contains(w)) && inside(c, o)
                        })
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            self.code.extra = Arc::new(extra);
            self.code.shown = Some((key, Arc::new(v)));
        }
        let shown = self
            .code
            .shown
            .as_ref()
            .map(|(_, v)| v.clone())
            .unwrap_or_default();
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(trf("модулей: {} из {}", &[&kit::num(shown.len() as u64), &kit::num(mods.len() as u64)]))
                .font(kit::sans(theme::T_META))
                .color(l.text3),
            );
            if self.code.index_job.is_some() {
                ui.label(
                    egui::RichText::new(tr("· читаю методы…"))
                        .font(kit::sans(theme::T_META))
                        .color(l.text3),
                );
            }
            if self.code.table != "CONFIG" && !self.code.table.is_empty() && self.code.table != onec_1cd::sources::TABLE {
                // where the code comes from, in a word: the whole story on hover
                let r = ui.label(
                    egui::RichText::new(format!("· {}", self.code.table))
                        .font(kit::sans(theme::T_META))
                        .color(l.warn),
                );
                kit::tip(
                    r,
                    &trf("Основная конфигурация базы (CONFIG) пустая: обновление конфигурации не завершено. Показана конфигурация конфигуратора из {}.", &[&self.code.table]),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::MINIMIZE_2, tr("Свернуть всё дерево"))
                    .small()
                    .show(ui)
                    .clicked()
                {
                    self.code.open.clear();
                    self.code.filter.clear();
                    self.code.shown = None;
                }
            });
        });
        let filtering = !self.code.filter.trim().is_empty();
        let extra = self.code.extra.clone();
        let subs = if filtering || self.code.subsystem.is_some() { None } else { meta.clone() };
        // the outline of the chosen module: its regions, procedures and functions
        let outline: Vec<(usize, String, usize, char)> = match (&self.code.text, self.code.chosen) {
            (Some((k, Ok(_), blocks)), Some(c)) if *k == c => outline(blocks),
            _ => Vec::new(),
        };
        let t_rows = std::time::Instant::now();
        let print = {
            use std::hash::{Hash, Hasher};
            let set = |v: &mut dyn Iterator<Item = u64>| v.fold(0u64, |a, x| a ^ x.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let one = |x: &dyn Fn(&mut std::collections::hash_map::DefaultHasher)| {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                x(&mut h);
                h.finish()
            };
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (Arc::as_ptr(&shown) as usize, Arc::as_ptr(&extra) as usize, Arc::as_ptr(&mods) as usize).hash(&mut h);
            subs.as_ref().map(|m| Arc::as_ptr(m) as usize).hash(&mut h);
            (filtering, self.code.chosen, outline.len()).hash(&mut h);
            outline.iter().for_each(|o| o.hash(&mut h));
            set(&mut self.code.open.iter().map(|k| one(&|h| k.hash(h)))).hash(&mut h);
            set(&mut self.code.outline_closed.iter().map(|k| one(&|h| k.hash(h)))).hash(&mut h);
            set(&mut self.code.folded.iter().map(|k| one(&|h| k.hash(h)))).hash(&mut h);
            (self.code.open.len(), self.code.outline_closed.len(), self.code.folded.len()).hash(&mut h);
            h.finish()
        };
        let rows = match &self.code.rows {
            Some((p, r)) if *p == print => r.clone(),
            _ => {
                let r = Arc::new(tree_rows(
                    &mods,
                    &shown,
                    &self.code.open,
                    filtering,
                    self.code.chosen,
                    &outline,
                    &self.code.outline_closed,
                    &self.code.folded,
                    &extra,
                    subs.as_deref(),
                ));
                self.code.rows = Some((print, r.clone()));
                r
            }
        };
        if std::env::var_os("STUDIO_FRAMES").is_some() && t_rows.elapsed().as_millis() > 2 {
            eprintln!("tree rows: {:.1} ms, {} rows", t_rows.elapsed().as_secs_f64() * 1000.0, rows.len());
        }
        let mut pick = None;
        let mut sub_pick: Option<String> = None;
        let mut form_pick = None;
        let mut toggle = None;
        let mut jump = None;
        let mut object = None;
        // studio: rows are TREE_H high with no gap: show_rows counts the gap of the Ui too, so
        // with a gap it drew fewer rows than fit and the bottom of the list stayed empty
        ui.spacing_mut().item_spacing.y = 0.0;
        egui::ScrollArea::vertical()
            .id_salt("code-tree")
            .auto_shrink(false)
            .show_rows(&mut ui, TREE_H, rows.len(), |ui, range| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for k in range {
                    let row = &rows[k];
                    let (rect, r) = ui.allocate_exact_size(
                        vec2(ui.available_width() - 8.0, TREE_H),
                        Sense::click(),
                    );
                    let mo = kit::motion(ui, &r);
                    let p = ui.painter();
                    let on = match &row.what {
                        Row::Module(i) => {
                            self.code.chosen == Some(*i)
                                && self.code.object.is_none()
                                && (!mods[*i].kind.starts_with("Форма ")
                                    || self.code.form_mode == FormMode::Code)
                        }
                        Row::Form(i, mode) => {
                            self.code.chosen == Some(*i)
                                && self.code.object.is_none()
                                && self.code.form_mode == *mode
                        }
                        Row::Object(c, o) => self
                            .code
                            .object
                            .as_ref()
                            .is_some_and(|(a, b)| a == c && b == o),
                        _ => false,
                    };
                    if on {
                        p.rect_filled(rect, 6.0, l.selected());
                    } else {
                        p.rect_filled(rect, 6.0, alpha(l.text, 0.06 * mo.hover));
                    }
                    kit::focus_ring(p, rect, 6.0, &l, mo.focus);
                    let mut x = rect.left() + 4.0 + row.depth as f32 * 14.0;
                    let y = rect.center().y;
                    if !row.key.is_empty() {
                        let g = if row.open {
                            icons::CHEVRON_DOWN
                        } else {
                            icons::CHEVRON_RIGHT
                        };
                        kit::icon(p, pos2(x + 6.0, y), g, 12.0, l.text3);
                    }
                    x += 16.0;
                    let ic = match &row.what {
                        Row::Module(_) | Row::Form(..) => l.accent,
                        Row::Line(_) => l.text3,
                        _ => row.tint.unwrap_or(l.text3),
                    };
                    if let Some(t) = row.tint {
                        // studio: our own class marks in the manner of the Designer: a tinted tile with the glyph
                        let tile = Rect::from_center_size(pos2(x + 7.0, y), vec2(17.0, 17.0));
                        p.rect_filled(tile, 4.0, alpha(t, 0.16));
                    }
                    kit::icon(p, pos2(x + 7.0, y), row.icon, 12.0, ic);
                    x += 20.0;
                    let font = if row.depth == 0 {
                        kit::medium(theme::T_SMALL)
                    } else {
                        kit::sans(theme::T_SMALL)
                    };
                    let color = match row.what {
                        Row::Line(_) => l.text2,
                        _ if on || row.depth == 0 => l.text,
                        _ => l.text2,
                    };
                    let w = rect.right() - x - 40.0;
                    kit::line(p, x, y, &row.label, font, color, w);
                    if row.count > 0 {
                        kit::line_right(
                            p,
                            rect.right() - 6.0,
                            y,
                            &kit::num(row.count as u64),
                            kit::mono(11.0),
                            l.text3,
                        );
                    }
                    let r = r.on_hover_cursor(egui::CursorIcon::PointingHand);
                    if r.clicked() {
                        match &row.what {
                            Row::Module(i) => {
                                // studio: the arrow (or a second click) folds the outline of the module
                                let arrow = rect.left() + 4.0 + row.depth as f32 * 14.0 + 16.0;
                                let on_arrow = r.interact_pointer_pos().is_some_and(|p| p.x < arrow);
                                if !row.key.is_empty() && (on_arrow || self.code.chosen == Some(*i)) {
                                    toggle = Some(row.key.clone());
                                } else {
                                    pick = Some(*i);
                                    form_pick = Some(FormMode::Code);
                                }
                            }
                            Row::Form(i, mode) => {
                                pick = Some(*i);
                                form_pick = Some(*mode);
                                if *mode == FormMode::Props {
                                    toggle = Some(row.key.clone());
                                }
                            }
                            Row::Line(n) => {
                                jump = Some(*n);
                                if !row.key.is_empty() {
                                    // a region: a click on its arrow folds it
                                    let arrow = rect.left() + 4.0 + row.depth as f32 * 14.0 + 16.0;
                                    if r.interact_pointer_pos().is_some_and(|p| p.x < arrow) {
                                        jump = None;
                                        toggle = Some(row.key.clone());
                                    }
                                }
                            }
                            Row::Object(c, o) => {
                                object = Some((c.clone(), o.clone()));
                                toggle = Some(row.key.clone());
                            }
                            Row::Node => toggle = Some(row.key.clone()),
                            Row::Subsystem(path) => {
                                // the arrow folds; the name filters the tree by the subsystem
                                let arrow = rect.left() + 4.0 + row.depth as f32 * 14.0 + 16.0;
                                if !row.key.is_empty() && r.interact_pointer_pos().is_some_and(|p| p.x < arrow) {
                                    toggle = Some(row.key.clone());
                                } else {
                                    sub_pick = Some(path.clone());
                                }
                            }
                        }
                    }
                }
            });
        if let Some(line) = toggle.as_deref().and_then(|k| k.strip_prefix('!')).and_then(|n| n.parse::<usize>().ok()) {
            if !self.code.folded.remove(&line) {
                self.code.folded.insert(line);
            }
        }
        let toggle = toggle.filter(|k| !k.starts_with('!'));
        if let Some(key) = toggle.clone().filter(|k| k.starts_with('#')) {
            if !self.code.outline_closed.remove(&key) {
                self.code.outline_closed.insert(key);
            }
        }
        if let Some(key) = toggle.filter(|k| !k.starts_with('#')) {
            // an object opens on a click and shows its properties; a second click folds it
            let opening = !self.code.open.contains(&key);
            if (opening || object.is_none() || self.code.object == object)
                && !self.code.open.remove(&key) {
                    self.code.open.insert(key);
                }
        }
        if let Some(o) = object {
            self.code.object = Some(o);
        }
        if let Some(p) = sub_pick {
            self.code.subsystem = Some(p);
            self.code.shown = None;
        }
        if let Some(i) = pick {
            if self.code.chosen != Some(i) {
                self.code_go(i, 0, true);
            } else {
                self.code.object = None;
            }
            if let Some(mode) = form_pick {
                self.code.form_mode = mode;
            }
        }
        if let Some(n) = jump {
            self.code.form_mode = FormMode::Code;
            self.code.scroll_to = Some(n);
            self.code.pending_flash(n);
        }
    }

    /// The page of the code: the chosen module, its form, or the properties of an object.
    pub fn code_page(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.code_poll(&ctx);
        let l = self.look.clone();
        let Some(db) = self.db.clone() else { return };
        let Some(mods) = self.code.modules.clone() else {
            ui.label(
                egui::RichText::new(tr("Код конфигурации"))
                    .font(kit::medium(20.0))
                    .color(l.text),
            );
            return;
        };
        if self.code.table.is_empty() {
            ui.label(
                egui::RichText::new(tr("Код конфигурации"))
                    .font(kit::medium(20.0))
                    .color(l.text),
            );
            ui.add_space(S3);
            ui.label(
                egui::RichText::new(tr("В этой базе нет конфигурации: база пустая или конфигурация в неё ещё не загружена."))
                    .font(kit::sans(theme::T_BODY))
                    .color(l.text2),
            );
            return;
        }
        if let Some((class, object)) = self.code.object.clone() {
            self.object_page(ui, &class, &object);
            return;
        }
        let Some(i) = self.code.chosen else {
            ui.horizontal(|ui| {
                ui.set_min_height(36.0);
                ui.label(
                    egui::RichText::new(tr("Код конфигурации"))
                        .font(kit::medium(20.0))
                        .color(l.text),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    self.export_button(ui, &ctx);
                });
            });
            ui.add_space(40.0);
            ui.vertical_centered(|ui| {
                let (dot, _) = ui.allocate_exact_size(vec2(40.0, 40.0), Sense::hover());
                kit::icon(ui.painter(), dot.center(), icons::BRACES, 28.0, l.text3);
                ui.label(
                    egui::RichText::new(tr("Выберите модуль, форму или объект в дереве слева"))
                        .font(kit::sans(theme::T_BODY))
                        .color(l.text2),
                );
            });
            return;
        };
        if self.code.text.as_ref().is_none_or(|(k, _, _)| *k != i) {
            let edited = self.code.edits.get(&i).cloned();
            let r = match edited {
                Some(t) => Ok(t),
                None => modules::text(&db, self.code.table, &mods[i])
                    .map(|t| {
                        Arc::new(
                            t.replace("\r\n", "\n")
                                .split('\n')
                                .map(str::to_string)
                                .collect::<Vec<_>>(),
                        )
                    })
                    .map_err(|e| format!("{e:#}")),
            };
            let blocks = match &r {
                Ok(lines) => Arc::new(bsl::blocks(lines)),
                Err(_) => Arc::new(Vec::new()),
            };
            self.code.text = Some((i, r, blocks));
            self.code.folded.clear();
        }
        let m = mods[i].clone();
        let (lines, _) = match &self.code.text {
            Some((_, Ok(t), b)) => (t.clone(), b.clone()),
            Some((_, Err(e), _)) => {
                ui.label(
                    egui::RichText::new(trf("Текст не читается: {}", &[&e]))
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.bad),
                );
                return;
            }
            None => return,
        };
        let is_form = m.kind.starts_with("Форма ");
        let mode = if is_form {
            self.code.form_mode
        } else {
            FormMode::Code
        };
        if mode == FormMode::Code {
            self.code_header(ui, &ctx, &m, &lines);
        } else {
            // the form and its properties need none of the buttons of the code
            ui.horizontal(|ui| {
                ui.set_min_height(36.0);
                let what = if mode == FormMode::Form {
                    tr("форма")
                } else {
                    tr("свойства формы")
                };
                ui.label(
                    egui::RichText::new(m.title())
                        .font(kit::medium(theme::T_BODY))
                        .color(l.text),
                );
                ui.label(
                    egui::RichText::new(what)
                        .font(kit::sans(theme::T_META))
                        .color(l.text3),
                );
            });
        }
        ui.add_space(4.0);
        // the header may have changed the text (aligned, returned to that of the base)
        let (lines, blocks) = match &self.code.text {
            Some((k, Ok(t), b)) if *k == i => (t.clone(), b.clone()),
            _ => {
                ctx.request_repaint();
                return;
            }
        };
        // studio: the text changed (Magic, «Выровнять», editing): the remarks are checked again, so their
        // lines are those of the new text
        if self.code.check_job.is_none()
            && ((self.settings.bsl_auto && self.code.auto_checked != Some(i)) || self.code.recheck == Some(i))
        {
            self.code.auto_checked = Some(i);
            self.check(&ctx, i, &lines);
        }
        let mut area = ui.available_rect_before_wrap();
        // the list of uses sits under the text
        let checking = self.code.check_job.as_ref().is_some_and(|(k, _)| *k == i);
        let has_diags = self.code.diags.as_ref().is_some_and(|(k, _)| *k == i);
        let show_problems = mode == FormMode::Code && self.code.problems && (checking || has_diags);
        let uses_h = if mode == FormMode::Code
            && (show_problems || self.code.uses.is_some() || self.code.uses_job.is_some())
        {
            (area.height() * 0.32).clamp(120.0, 260.0)
        } else {
            0.0
        };
        let uses_rect = Rect::from_min_max(pos2(area.left(), area.bottom() - uses_h), area.max);
        area.max.y -= if uses_h > 0.0 { uses_h + 8.0 } else { 0.0 };
        ui.allocate_rect(ui.available_rect_before_wrap(), Sense::hover());
        let (form_rect, code_rect) = match mode {
            FormMode::Form => (Some(area), None),
            FormMode::Props => {
                self.form_props(ui, &db, &m, i, &lines, &blocks, area);
                (None, None)
            }
            FormMode::Code => (None, Some(area)),
        };
        if let Some(r) = form_rect {
            self.form_window(ui, &db, &m, i, r);
        }
        if let Some(r) = code_rect {
            if self.code.editing {
                self.code_edit(ui, r);
            } else {
                self.code_text(ui, &ctx, i, &lines, &blocks, r);
            }
        }
        if uses_h > 0.0 {
            if show_problems {
                self.problems_panel(ui, i, uses_rect);
            } else {
                self.uses_panel(ui, &mods, uses_rect);
            }
        }
    }

    fn export_button(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let Some(db) = self.db.clone() else { return };
        let ready = self.code.named && self.code.modules.as_ref().is_some_and(|m| !m.is_empty());
        let r = kit::btn(tr("Выгрузить все…"))
            .icon(icons::DOWNLOAD)
            .enabled(ready && self.task.is_none())
            .tip(
                tr("Все модули в папку: Справочники/Номенклатура/МодульОбъекта.bsl, формы — в «Формы»"),
            )
            .show(ui);
        if r.clicked() {
            if let (Some(dir), Some(mods)) = (
                rfd::FileDialog::new().pick_folder(),
                self.code.modules.clone(),
            ) {
                let table = self.code.table;
                self.commit_edit();
                // texts changed here go out instead of those of the base
                let edits: Vec<(std::path::PathBuf, String)> = self
                    .code
                    .edits
                    .iter()
                    .map(|(i, t)| (mods[*i].path(), t.join("\r\n")))
                    .collect();
                self.start_task(
                    ctx,
                    tr("Выгрузка модулей"),
                    Box::new(move |p| {
                        let n = modules::export_all(&db, table, &mods, &dir, p)?;
                        for (path, text) in &edits {
                            let f = dir.join(path);
                            if let Some(d) = f.parent() {
                                std::fs::create_dir_all(d)?;
                            }
                            std::fs::write(
                                &f,
                                [&[0xEF, 0xBB, 0xBF][..], text.as_bytes()].concat(),
                            )?;
                        }
                        Done::ok(trf("Выгружено модулей: {}\n{}", &[&n, &dir.display()]))
                    }),
                );
            }
        }
    }

    /// The title of the module, «Назад», search in the text, copy, save, export of all modules.
    fn code_header(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        m: &Module,
        lines: &Arc<Vec<String>>,
    ) {
        let l = self.look.clone();
        ui.horizontal(|ui| {
            ui.set_min_height(34.0);
            if !self.code.history.is_empty()
                && kit::icon_btn(icons::ARROW_LEFT, tr("Назад: туда, откуда был переход"))
                    .show(ui)
                    .clicked()
            {
                if let Some((i, line)) = self.code.history.pop() {
                    self.code_go(i, line, false);
                }
            }
            // room for the button on the right
            let w = (ui.available_width() - 260.0).max(120.0);
            let r = ui.add_sized(
                vec2(
                    w.min(
                        ui.fonts_mut(|f| {
                            f.layout_no_wrap(m.title(), kit::medium(theme::T_BODY), l.text)
                                .size()
                                .x
                        }) + 4.0,
                    ),
                    24.0,
                ),
                egui::Label::new(
                    egui::RichText::new(m.title())
                        .font(kit::medium(theme::T_BODY))
                        .color(l.text),
                )
                .truncate(),
            );
            kit::tip(r, &trf("{}\nфайл {}", &[&m.title(), &m.file]));
            if self
                .code
                .chosen
                .is_some_and(|i| self.code.edits.contains_key(&i))
            {
                ui.label(
                    egui::RichText::new(tr("изменён"))
                        .font(kit::sans(theme::T_META))
                        .color(l.warn),
                );
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                self.export_button(ui, ctx);
            });
        });
        ui.horizontal(|ui| {
            ui.set_min_height(32.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(
                    icons::SETTINGS_2,
                    tr("Настройки редактора: шрифт, табуляция, цвета, проверка"),
                )
                .show(ui)
                .clicked()
                {
                    self.code.settings_open = true;
                }
                if let Some(i) = self.code.chosen {
                    let running = self.code.check_job.is_some();
                    let tip = if running {
                        tr("Проверка идёт…")
                    } else {
                        tr("Проверить код (свои правила, как edtconv check): ошибки, предупреждения, советы")
                    };
                    if kit::icon_btn(icons::SHIELD_CHECK, tip)
                        .enabled(!running)
                        .show(ui)
                        .clicked()
                    {
                        self.commit_edit();
                        if let Some((_, Ok(t), _)) = self.code.text.clone() {
                            self.check(ctx, i, &t);
                        }
                    }
                    // studio: fold every procedure and function, or open them all
                    if kit::icon_btn(icons::MINIMIZE_2, tr("Свернуть все процедуры и функции")).show(ui).clicked() {
                        if let Some((_, _, b)) = &self.code.text {
                            self.code.folded = b
                                .iter()
                                .filter(|b| matches!(b.kind, BlockKind::Procedure | BlockKind::Function) && b.end > b.start)
                                .map(|b| b.start)
                                .collect();
                        }
                    }
                    if kit::icon_btn(icons::MAXIMIZE_2, tr("Развернуть всё")).show(ui).clicked() {
                        self.code.folded.clear();
                    }
                    if kit::icon_btn(
                        icons::WAND_SPARKLES,
                        tr("Выровнять код по правилам из настроек: отступы по блокам, пробелы вместо табуляции, пустые строки у блоков, вид запросов, пробел после запятой"),
                    )
                    .show(ui)
                    .clicked()
                    {
                        self.commit_edit();
                        if let Some((_, Ok(t), _)) = self.code.text.clone() {
                            let new = onec_1cd::format::format(&t, &self.settings.fmt_rules());
                            if new == *t {
                                self.toasts.push(ctx, Tone::Info, tr("Код уже выровнен"), "");
                            } else {
                                self.set_text(i, new);
                                self.toasts.push(
                                    ctx,
                                    Tone::Ok,
                                    tr("Код выровнен"),
                                    tr("Сохранить в файл — кнопка с дискетой"),
                                );
                            }
                        }
                    }
                    if self.code.edits.contains_key(&i)
                        && kit::icon_btn(icons::UNDO_2, tr("Вернуть текст из базы"))
                            .show(ui)
                            .clicked()
                    {
                        self.code.editing = false;
                        self.code.edits.remove(&i);
                        self.code.text = None;
                        if self.code.diags.take().is_some() {
                            self.code.recheck = Some(i);
                        }
                    }
                    let (label, icon) = if self.code.editing {
                        (tr("Готово"), icons::CHECK)
                    } else {
                        (tr("Изменить"), icons::TYPE)
                    };
                    let mut b = kit::btn(label).icon(icon).small();
                    if self.code.editing {
                        b = b.solid();
                    }
                    if b.show(ui).clicked() {
                        if self.code.editing {
                            self.commit_edit();
                        } else if let Some((_, Ok(t), _)) = &self.code.text {
                            self.code.edit_buf = t.join("\n");
                            self.code.editing = true;
                        }
                    }
                }
                if kit::icon_btn(icons::SAVE, tr("Сохранить модуль в файл .bsl"))
                    .show(ui)
                    .clicked()
                {
                    self.commit_edit();
                    let lines = match &self.code.text {
                        Some((_, Ok(t), _)) => t.clone(),
                        _ => lines.clone(),
                    };
                    let name = m
                        .path()
                        .file_name()
                        .map(|x| x.to_string_lossy().to_string())
                        .unwrap_or_default();
                    if let Some(p) = rfd::FileDialog::new()
                        .add_filter(tr("Модуль 1С"), &["bsl"])
                        .set_file_name(name)
                        .save_file()
                    {
                        let body =
                            [&[0xEF, 0xBB, 0xBF][..], lines.join("\r\n").as_bytes()].concat();
                        match std::fs::write(&p, body) {
                            Err(e) => self.toasts.push(
                                ctx,
                                Tone::Bad,
                                tr("Не сохранилось"),
                                format!("{}: {e}", p.display()),
                            ),
                            Ok(()) => self.toasts.push(
                                ctx,
                                Tone::Ok,
                                tr("Модуль сохранён"),
                                p.display().to_string(),
                            ),
                        }
                    }
                }
                if kit::icon_btn(icons::COPY, tr("Копировать весь текст"))
                    .show(ui)
                    .clicked()
                {
                    ctx.copy_text(lines.join("\n"));
                    self.toasts
                        .push(ctx, Tone::Info, tr("Текст модуля скопирован"), "");
                }
                let f = kit::search(
                    ui,
                    Id::NULL.with("code-find"),
                    &mut self.code.find,
                    tr("Найти в тексте (Enter)"),
                    200.0,
                );
                if f.response.changed() {
                    self.code.found_at = None;
                }
                if f.submitted && !self.code.find.is_empty() {
                    let needle = self.code.find.to_lowercase();
                    let from = self.code.found_at.map_or(0, |x| x + 1);
                    let hit = (from..lines.len())
                        .chain(0..from)
                        .find(|&k| lines[k].to_lowercase().contains(&needle));
                    match hit {
                        Some(k) => {
                            self.code.found_at = Some(k);
                            self.code.scroll_to = Some(k);
                        }
                        None => {
                            self.toasts
                                .push(ctx, Tone::Info, tr("Не найдено"), self.code.find.clone())
                        }
                    }
                    f.response.request_focus();
                }
            });
        });
    }

    /// The form drawn as a window: a title bar with the name of the form, its elements inside.
    fn form_window(
        &mut self,
        ui: &mut egui::Ui,
        db: &onec_1cd::Db,
        m: &Module,
        i: usize,
        rect: Rect,
    ) {
        let l = self.look.clone();
        if self.code.form.as_ref().is_none_or(|(k, _)| *k != i) {
            let r = forms::layout(db, self.code.table, m)
                .map(Arc::new)
                .map_err(|e| format!("{e:#}"));
            self.code.form = Some((i, r));
            self.code.pages.clear();
        }
        ui.painter()
            .rect_filled(rect, l.r_card().min(12.0), alpha(l.bg, 0.35));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(12.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner.set_clip_rect(rect.shrink(1.0));
        let els = match self.code.form.as_ref().map(|(_, r)| r.clone()) {
            Some(Ok(els)) => els,
            Some(Err(e)) => {
                inner.label(
                    egui::RichText::new(trf("Вид формы не читается: {}", &[&e]))
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.text2),
                );
                return;
            }
            None => return,
        };
        let title = format!(
            "{} ({})",
            forms::words(&m.object),
            forms::words(m.kind.trim_start_matches("Форма ")).to_lowercase()
        );
        egui::ScrollArea::both()
            .id_salt(("form-view", i))
            .auto_shrink(false)
            .show(&mut inner, |ui| {
                let fill = theme::mix(l.bg, l.text, 0.05);
                let frame = egui::Frame::new()
                    .fill(fill)
                    .stroke(Stroke::new(1.0, alpha(l.text, 0.16)))
                    .corner_radius(8.0)
                    .inner_margin(egui::Margin {
                        left: 14,
                        right: 14,
                        top: 44,
                        bottom: 14,
                    })
                    .show(ui, |ui| {
                        ui.set_min_width(520.0);
                        formview::show(ui, &els, &l, &mut self.code.pages);
                    });
                // the title bar over the top margin of the frame
                let r = frame.response.rect;
                let bar = Rect::from_min_size(r.min, vec2(r.width(), 32.0));
                let p = ui.painter();
                p.rect_filled(
                    bar.shrink(1.0),
                    egui::CornerRadius {
                        nw: 7,
                        ne: 7,
                        sw: 0,
                        se: 0,
                    },
                    alpha(l.text, 0.06),
                );
                p.hline(
                    bar.x_range(),
                    bar.bottom(),
                    Stroke::new(1.0, alpha(l.text, 0.1)),
                );
                kit::icon(
                    p,
                    pos2(bar.left() + 16.0, bar.center().y),
                    icons::LAYOUT_GRID,
                    13.0,
                    l.accent,
                );
                kit::line(
                    p,
                    bar.left() + 30.0,
                    bar.center().y,
                    &title,
                    kit::medium(theme::T_SMALL),
                    l.text,
                    bar.width() - 120.0,
                );
                for (k, g) in [icons::X, icons::SQUARE, icons::MINUS].iter().enumerate() {
                    kit::icon(
                        p,
                        pos2(bar.right() - 16.0 - k as f32 * 22.0, bar.center().y),
                        *g,
                        12.0,
                        l.text3,
                    );
                }
            });
        // a pressed command is only named: 1C does not run here
        if let Some(cmd) = self.code.pages.pressed.take() {
            self.toasts.push(
                ui.ctx(),
                Tone::Info,
                trf("Команда «{}»", &[&cmd]),
                tr("В Читателе команды 1С не выполняются: форма открыта только для просмотра"),
            );
        }
    }

    /// What a form is: whose it is, its elements by kind, the handlers of its module, the tree of its elements.
    #[allow(clippy::too_many_arguments)]
    fn form_props(
        &mut self,
        ui: &mut egui::Ui,
        db: &onec_1cd::Db,
        m: &Module,
        i: usize,
        lines: &[String],
        blocks: &[Block],
        rect: Rect,
    ) {
        let l = self.look.clone();
        if self.code.form.as_ref().is_none_or(|(k, _)| *k != i) {
            let r = forms::layout(db, self.code.table, m)
                .map(Arc::new)
                .map_err(|e| format!("{e:#}"));
            self.code.form = Some((i, r));
            self.code.pages.clear();
        }
        let els = self.code.form.as_ref().map(|(_, r)| r.clone());
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner.set_clip_rect(rect.expand(2.0));
        let mut go: Option<usize> = None;
        let mut show = None;
        egui::ScrollArea::vertical()
            .id_salt(("form-props", i))
            .auto_shrink(false)
            .show(&mut inner, |ui| {
                ui.spacing_mut().item_spacing.y = 6.0;
                let pair = |ui: &mut egui::Ui, k: &str, v: &str| {
                    ui.horizontal_top(|ui| {
                        ui.allocate_ui_with_layout(
                            vec2(180.0, 20.0),
                            egui::Layout::left_to_right(egui::Align::Center),
                            |ui| {
                                ui.set_min_width(180.0);
                                ui.label(
                                    egui::RichText::new(k)
                                        .font(kit::sans(theme::T_SMALL))
                                        .color(l.text2),
                                );
                            },
                        );
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(v)
                                    .font(kit::sans(theme::T_SMALL))
                                    .color(l.text),
                            )
                            .wrap(),
                        );
                    });
                };
                let head = |ui: &mut egui::Ui, t: &str| {
                    ui.add_space(8.0);
                    ui.label(
                        egui::RichText::new(t)
                            .font(kit::medium(theme::T_BODY))
                            .color(l.text),
                    );
                };
                head(ui, tr("Форма"));
                let name = m.kind.trim_start_matches("Форма ");
                pair(ui, tr("Имя"), name);
                pair(ui, tr("Представление"), &forms::words(name));
                let owner = if m.object.is_empty() {
                    m.class.clone()
                } else {
                    format!("{}.{}", m.class, m.object)
                };
                pair(ui, tr("Объект"), &owner);
                let kind = match &els {
                    Some(Err(e)) if e.contains("обычная форма") => "обычная",
                    _ => tr("управляемая"),
                };
                pair(ui, tr("Вид"), kind);
                pair(ui, tr("Файл в конфигурации"), &m.file);
                pair(
                    ui,
                    tr("Модуль"),
                    &trf("{} строк, процедур и функций {}", &[&kit::num(lines.len() as u64), &blocks
                            .iter()
                            .filter(|b| matches!(
                                b.kind,
                                BlockKind::Procedure | BlockKind::Function
                            ))
                            .count()]),
                );
                ui.horizontal(|ui| {
                    if kit::btn(tr("Открыть форму"))
                        .icon(icons::MONITOR)
                        .small()
                        .show(ui)
                        .clicked()
                    {
                        show = Some(FormMode::Form);
                    }
                    if kit::btn(tr("Открыть модуль"))
                        .icon(icons::BRACES)
                        .small()
                        .show(ui)
                        .clicked()
                    {
                        show = Some(FormMode::Code);
                    }
                });
                // handlers: methods of the module named as events of a form
                let handlers: Vec<&Block> = blocks
                    .iter()
                    .filter(|b| {
                        matches!(b.kind, BlockKind::Procedure | BlockKind::Function)
                            && FORM_EVENTS
                                .iter()
                                .any(|e| b.name.eq_ignore_ascii_case(e) || b.name == *e)
                    })
                    .collect();
                head(ui, tr("События формы"));
                if handlers.is_empty() {
                    pair(ui, "—", tr("в модуле нет обработчиков событий формы"));
                }
                for b in handlers {
                    let r = ui.add(
                        egui::Label::new(
                            egui::RichText::new(trf("{}  ·  строка {}", &[&b.name, &(b.start + 1)]))
                                .font(kit::mono(12.0))
                                .color(l.accent),
                        )
                        .sense(Sense::click()),
                    );
                    if r.on_hover_cursor(egui::CursorIcon::PointingHand).clicked() {
                        go = Some(b.start);
                    }
                }
                match &els {
                    Some(Ok(els)) => {
                        let mut counts: Vec<(&str, usize)> = Vec::new();
                        fn walk(e: &[forms::Element], c: &mut Vec<(&'static str, usize)>) {
                            for x in e {
                                let k = kind_word(&x.kind);
                                match c.iter_mut().find(|(n, _)| *n == k) {
                                    Some(v) => v.1 += 1,
                                    None => c.push((k, 1)),
                                }
                                walk(&x.children, c);
                            }
                        }
                        walk(els, &mut counts);
                        counts.sort_by_key(|c| std::cmp::Reverse(c.1));
                        head(ui, tr("Элементы"));
                        let total: usize = counts.iter().map(|c| c.1).sum();
                        pair(
                            ui,
                            tr("Всего"),
                            &format!(
                                "{} ({})",
                                total,
                                counts
                                    .iter()
                                    .map(|(k, n)| format!("{k} {n}"))
                                    .collect::<Vec<_>>()
                                    .join(", ")
                            ),
                        );
                        ui.add_space(4.0);
                        fn tree(
                            ui: &mut egui::Ui,
                            e: &[forms::Element],
                            d: usize,
                            l: &theme::Look,
                        ) {
                            for x in e {
                                ui.horizontal(|ui| {
                                    ui.add_space(d as f32 * 16.0);
                                    ui.label(
                                        egui::RichText::new(&x.name)
                                            .font(kit::mono(12.0))
                                            .color(l.text),
                                    );
                                    let mut t = kind_word(&x.kind).to_string();
                                    if !x.title.is_empty() {
                                        t += &format!(" · «{}»", x.title);
                                    }
                                    ui.label(
                                        egui::RichText::new(t)
                                            .font(kit::sans(theme::T_META))
                                            .color(l.text3),
                                    );
                                });
                                tree(ui, &x.children, d + 1, l);
                            }
                        }
                        ui.spacing_mut().item_spacing.y = 2.0;
                        tree(ui, els, 0, &l);
                    }
                    Some(Err(e)) => {
                        head(ui, tr("Элементы"));
                        pair(ui, "—", e);
                    }
                    None => {}
                }
            });
        if let Some(mode) = show {
            self.code.form_mode = mode;
        }
        if let Some(line) = go {
            self.code.form_mode = FormMode::Code;
            self.code.scroll_to = Some(line);
            self.code.pending_flash(line);
        }
    }

    /// The text of a module: line numbers, fold marks, colours; methods are links, the right button finds uses.
    fn code_text(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        i: usize,
        lines: &Arc<Vec<String>>,
        blocks: &Arc<Vec<Block>>,
        area: Rect,
    ) {
        let l = self.look.clone();
        ui.painter()
            .rect_filled(area, l.r_card().min(12.0), alpha(l.bg, 0.35));
        // the lines on screen: a folded block shows only its first line
        let foldable: HashMap<usize, usize> = blocks
            .iter()
            .filter(|b| b.end > b.start)
            .map(|b| (b.start, b.end))
            .fold(HashMap::new(), |mut m, (s, e)| {
                m.entry(s)
                    .and_modify(|x: &mut usize| *x = (*x).max(e))
                    .or_insert(e);
                m
            });
        // a line asked for must not hide in a folded block
        if let Some(t) = self.code.scroll_to {
            let hiding: Vec<usize> = self
                .code
                .folded
                .iter()
                .copied()
                .filter(|s| foldable.get(s).is_some_and(|e| *s < t && t <= *e))
                .collect();
            for s in hiding {
                self.code.folded.remove(&s);
            }
        }
        let mut vis = Vec::with_capacity(lines.len());
        let mut k = 0;
        while k < lines.len() {
            vis.push(k);
            match foldable.get(&k) {
                Some(&e) if self.code.folded.contains(&k) => k = e + 1,
                _ => k += 1,
            }
        }
        let font = kit::mono(self.settings.code_font);
        let line_h = (self.settings.code_font * 1.42).round();
        let tab = " ".repeat(self.settings.code_tab as usize);
        let pal = Palette::of(&self.settings, &l);
        let ws = self.settings.code_ws;
        let indent_rb = self.settings.code_indent_rainbow;
        let rb_strength = if self.look.dark() { 0.16 } else { 0.2 };
        let max_line = self.settings.code_max_line as f32;
        // the depth of brackets at each line, counted once for a text
        let ptr = Arc::as_ptr(lines) as usize;
        if self.code.depths.as_ref().is_none_or(|(p, _)| *p != ptr) {
            self.code.depths = Some((ptr, Arc::new(editor::bracket_depths(lines))));
        }
        let depths = self
            .code
            .depths
            .as_ref()
            .map(|(_, d)| d.clone())
            .unwrap_or_default();
        // remarks of the check by line: the worst one colours the mark
        let mut marks: HashMap<usize, Vec<&Diag>> = HashMap::new();
        let diags = self
            .code
            .diags
            .clone()
            .filter(|(k, _)| *k == i)
            .map(|(_, d)| d);
        if let Some(d) = &diags {
            for x in d.iter() {
                marks.entry(x.line).or_default().push(x);
            }
        }
        let digits = lines.len().to_string().len() as f32;
        let numbers = 10.0 + digits * 7.0;
        let gutter = numbers + 18.0;
        let mut sa = egui::ScrollArea::both()
            .id_salt(("code-text", i))
            .auto_shrink(false);
        if let Some(t) = self.code.scroll_to.take() {
            let row = vis.iter().position(|&x| x >= t).unwrap_or(0);
            sa = sa.vertical_scroll_offset((row as f32 * line_h - area.height() / 3.0).max(0.0));
        }
        let found = self.code.found_at;
        let needle = self.code.find.to_lowercase();
        let now = ctx.input(|i| i.time);
        if let Some((n, t)) = self.code.flash {
            if t == f64::MAX {
                self.code.flash = Some((n, now));
            }
        }
        let flash = self
            .code
            .flash
            .filter(|(_, t)| now - t < 1.2)
            .map(|(n, t)| (n, (1.0 - (now - t) / 1.2) as f32));
        if flash.is_some() {
            ctx.request_repaint();
        }
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area.shrink2(vec2(6.0, 6.0))));
        inner.set_clip_rect(area.shrink(1.0));
        // lines follow each other without gaps: the scroll position of a row is `row * line_h`
        inner.spacing_mut().item_spacing.y = 0.0;
        let mut fold_click = None;
        let mut go = None;
        let mut find_word = None;
        let cw = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж')).max(1.0);
        let menu = self.code.menu.clone();
        let mut menu_new = None;
        let mut top = None;
        let width = lines
            .iter()
            .map(|s| s.chars().count() + s.matches('\t').count() * (tab.len().max(1) - 1))
            .max()
            .unwrap_or(0) as f32
            * cw
            + gutter
            + 40.0;
        sa.show_rows(&mut inner, line_h, vis.len(), |ui, range| {
            ui.set_min_width(width);
            top = vis.get(range.start).copied();
            for row in range {
                let k = vis[row];
                let (rect, r) = ui.allocate_exact_size(
                    vec2(width.max(ui.available_width()), line_h),
                    Sense::click(),
                );
                let p = ui.painter();
                if found == Some(k) {
                    p.rect_filled(rect, 3.0, alpha(l.accent, 0.22));
                } else if !needle.is_empty() && lines[k].to_lowercase().contains(&needle) {
                    p.rect_filled(rect, 3.0, alpha(l.accent, 0.08));
                }
                if let Some((n, a)) = flash {
                    if n == k {
                        p.rect_filled(rect, 3.0, alpha(l.accent, 0.3 * a));
                    }
                }
                kit::line_right(
                    p,
                    rect.left() + numbers,
                    rect.center().y,
                    &(k + 1).to_string(),
                    kit::mono(11.0),
                    l.text3,
                );
                if let Some(v) = marks.get(&k) {
                    let worst = v
                        .iter()
                        .map(|d| d.severity)
                        .min()
                        .unwrap_or(editor::Severity::Hint);
                    let c = worst.color(&l);
                    p.circle_filled(pos2(rect.left() + 4.0, rect.center().y), 3.0, c);
                    // the place of each remark underlined
                    for d in v {
                        let col = |c: usize| {
                            let pre: String = lines[k].chars().take(c).collect();
                            pre.replace('\t', &tab).chars().count() as f32
                        };
                        let a = col(d.col);
                        let e = if d.end_line == k {
                            col(d.end_col)
                        } else {
                            lines[k].chars().count() as f32
                        };
                        let x1 = rect.left() + gutter + a * cw;
                        let x2 = rect.left() + gutter + e.max(a + 1.0) * cw;
                        let y = rect.bottom() - 1.5;
                        p.line_segment(
                            [pos2(x1, y), pos2(x2, y)],
                            Stroke::new(1.5, alpha(d.severity.color(&l), 0.85)),
                        );
                    }
                    if r.hovered() {
                        let tip: Vec<String> = v
                            .iter()
                            .map(|d| format!("{}: {} ({})", d.severity.word(), d.message, d.code))
                            .collect();
                        r.clone().on_hover_text(tip.join("\n"));
                    }
                }
                let folded = self.code.folded.contains(&k);
                if foldable.contains_key(&k) {
                    let c = pos2(rect.left() + numbers + 9.0, rect.center().y);
                    let g = if folded {
                        icons::CHEVRON_RIGHT
                    } else {
                        icons::CHEVRON_DOWN
                    };
                    let fr = Rect::from_center_size(c, vec2(16.0, line_h));
                    let hover = ui.rect_contains_pointer(fr);
                    kit::icon(p, c, g, 11.0, if hover { l.text } else { l.text3 });
                    if hover && r.clicked() {
                        fold_click = Some(k);
                    }
                }
                // tabs are widened only on the screen: saved and copied text stays as it is
                let shown = lines[k].replace('\t', &tab);
                let x0 = rect.left() + gutter;
                let job = editor::highlight_at(&shown, &pal, &font, depths[k]);
                let g = ui.fonts_mut(|f| f.layout_job(job));
                let gw = g.size().x;
                let at = pos2(x0, rect.center().y - g.size().y / 2.0);
                // the longest line allowed
                p.vline(
                    x0 + max_line * cw,
                    rect.y_range(),
                    Stroke::new(1.0, alpha(l.text, 0.08)),
                );
                if indent_rb {
                    for (n, (c0, w)) in editor::indent_levels(&lines[k], tab.len())
                        .into_iter()
                        .enumerate()
                    {
                        let r = Rect::from_x_y_ranges(
                            x0 + c0 as f32 * cw..=x0 + (c0 + w) as f32 * cw,
                            rect.y_range(),
                        );
                        p.rect_filled(
                            r,
                            0.0,
                            editor::INDENT_RAINBOW[n % 4].gamma_multiply(rb_strength),
                        );
                    }
                }
                if ws {
                    // tabs were widened to spaces on the screen: marks from the text itself
                    let mut col = 0usize;
                    for c in lines[k].chars() {
                        match c {
                            '\t' => {
                                let a = x0 + col as f32 * cw + 2.0;
                                let b = x0 + (col + tab.len().max(1)) as f32 * cw - 3.0;
                                let y = rect.center().y;
                                let s = Stroke::new(1.0, alpha(l.text3, 0.45));
                                p.line_segment([pos2(a, y), pos2(b, y)], s);
                                p.line_segment([pos2(b - 3.0, y - 3.0), pos2(b, y)], s);
                                p.line_segment([pos2(b - 3.0, y + 3.0), pos2(b, y)], s);
                                col += tab.len().max(1);
                            }
                            ' ' => {
                                let c = pos2(x0 + (col as f32 + 0.5) * cw, rect.center().y);
                                p.circle_filled(c, 1.1, alpha(l.text3, 0.45));
                                col += 1;
                            }
                            _ => col += 1,
                        }
                    }
                }
                p.galley(at, g, l.text);
                if folded {
                    let end = foldable[&k];
                    let chip = Rect::from_min_size(
                        pos2(x0 + gw + 8.0, rect.top() + 2.0),
                        vec2(34.0, line_h - 4.0),
                    );
                    p.rect_filled(chip, 4.0, alpha(l.text, 0.1));
                    kit::line(
                        p,
                        chip.left() + 8.0,
                        chip.center().y,
                        "…",
                        kit::mono(11.0),
                        l.text2,
                        30.0,
                    );
                    let r2 = ui.interact(chip, Id::NULL.with(("fold-chip", k)), Sense::click());
                    if r2.clicked() {
                        fold_click = Some(k);
                    }
                    kit::tip(r2, &trf("Свёрнуто строк: {}", &[&(end - k)]));
                }
                // the word under the pointer: a method that can be opened is underlined
                let word_at = |pos: egui::Pos2| {
                    if pos.x < x0 {
                        return None;
                    }
                    bsl::word_at(&shown, ((pos.x - x0) / cw) as usize)
                };
                if let Some((q, w)) = r.hover_pos().and_then(word_at) {
                    if let Some(t) = self.resolve(i, q.as_deref(), &w, blocks) {
                        let col = ((r.hover_pos().unwrap_or_default().x - x0) / cw) as usize;
                        let chars: Vec<char> = shown.chars().collect();
                        let mut a = col.min(chars.len());
                        while a > 0 && (chars[a - 1].is_alphanumeric() || chars[a - 1] == '_') {
                            a -= 1;
                        }
                        let x = x0 + a as f32 * cw;
                        p.hline(
                            x..=x + w.chars().count() as f32 * cw,
                            rect.bottom() - 2.0,
                            Stroke::new(1.0, l.accent),
                        );
                        ctx.set_cursor_icon(egui::CursorIcon::PointingHand);
                        if r.clicked() {
                            go = Some(t);
                        }
                    }
                }
                if r.secondary_clicked() {
                    let (q, w) = r
                        .interact_pointer_pos()
                        .and_then(word_at)
                        .unwrap_or_default();
                    menu_new = Some((k, q, w));
                }
                let here = menu_new
                    .as_ref()
                    .or(menu.as_ref())
                    .filter(|m| m.0 == k)
                    .cloned();
                if let Some((_, q, w)) = here {
                    let target = if w.is_empty() {
                        None
                    } else {
                        self.resolve(i, q.as_deref(), &w, blocks)
                    };
                    r.context_menu(|ui| {
                        if let Some(t) = target {
                            if ui.button(tr("Перейти к определению")).clicked() {
                                go = Some(t);
                                ui.close();
                            }
                        }
                        if !w.is_empty() && ui.button(trf("Где используется «{}»", &[&w])).clicked()
                        {
                            find_word = Some(w.clone());
                            ui.close();
                        }
                        if ui.button(tr("Копировать строку")).clicked() {
                            ui.ctx().copy_text(lines[k].clone());
                            ui.close();
                        }
                    });
                }
            }
        });
        if menu_new.is_some() {
            self.code.menu = menu_new;
        }
        if let Some(t) = top {
            self.code.top = t;
        }
        if let Some(k) = fold_click {
            if !self.code.folded.remove(&k) {
                self.code.folded.insert(k);
            }
        }
        if let Some((m, line)) = go {
            self.code_go(m, line, true);
        }
        if let Some(w) = find_word {
            self.find_uses(ctx, w);
        }
    }

    /// Where a word is used: the places in all modules; a click opens one.
    fn uses_panel(&mut self, ui: &mut egui::Ui, mods: &Arc<Vec<Module>>, rect: Rect) {
        let l = self.look.clone();
        ui.painter()
            .rect_filled(rect, l.r_card().min(12.0), alpha(l.bg, 0.35));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(8.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner.set_clip_rect(rect.shrink(1.0));
        let mut close = false;
        let mut open = None;
        inner.horizontal(|ui| {
            let text = match (&self.code.uses_job, &self.code.uses) {
                (Some((w, j)), _) => trf("Ищу «{}» во всех модулях… {}%", &[&w, &format!("{:.0}", j.progress.fraction() * 100.0)]),
                (None, Some((w, v, more))) => trf("«{}» используется: {}{}", &[&w, &kit::num(v.len() as u64), &if *more { tr(" и больше") } else { "" }]),
                _ => String::new(),
            };
            ui.label(
                egui::RichText::new(text)
                    .font(kit::medium(theme::T_SMALL))
                    .color(l.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::X, tr("Закрыть список"))
                    .small()
                    .show(ui)
                    .clicked()
                {
                    close = true;
                }
            });
        });
        if let Some((_, v, _)) = &self.code.uses {
            let v = v.clone();
            // studio: rows are TREE_H high with no gap: show_rows counts the gap of the Ui too, so
            // with a gap it drew fewer rows than fit and the bottom of the list stayed empty
            inner.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("code-uses")
                .auto_shrink(false)
                .show_rows(&mut inner, 22.0, v.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for k in range {
                        let u = &v[k];
                        let (r, resp) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                        let p = ui.painter();
                        if resp.hovered() {
                            p.rect_filled(r, 4.0, alpha(l.text, 0.06));
                        }
                        let w = kit::line(
                            p,
                            r.left() + 6.0,
                            r.center().y,
                            &format!("{} : {}", mods[u.module].title(), u.line + 1),
                            kit::sans(theme::T_META),
                            l.accent,
                            r.width() * 0.45,
                        );
                        kit::line(
                            p,
                            r.left() + 18.0 + w,
                            r.center().y,
                            &u.text,
                            kit::mono(11.5),
                            l.text2,
                            r.width() - w - 24.0,
                        );
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            open = Some((u.module, u.line));
                        }
                    }
                });
        }
        if close {
            self.code.uses = None;
            self.code.uses_job = None;
        }
        if let Some((m, line)) = open {
            self.code_go(m, line, true);
        }
    }
}

impl App {
    /// The text of the chosen module as an editor: numbers of lines, colours, typing.
    fn code_edit(&mut self, ui: &mut egui::Ui, area: Rect) {
        let l = self.look.clone();
        ui.painter()
            .rect_filled(area, l.r_card().min(12.0), alpha(l.bg, 0.35));
        let font = kit::mono(self.settings.code_font);
        let pal = Palette::of(&self.settings, &l);
        let mut inner = ui.new_child(UiBuilder::new().max_rect(area.shrink(6.0)));
        inner.set_clip_rect(area.shrink(1.0));
        let n = self.code.edit_buf.split('\n').count();
        let digits = n.to_string().len() as f32;
        let row_h = inner.fonts_mut(|f| f.row_height(&font));
        let gutter = 14.0 + digits * 7.0;
        let id = self.code.chosen;
        egui::ScrollArea::both()
            .id_salt(("code-edit", id))
            .auto_shrink(false)
            .show(&mut inner, |ui| {
                ui.horizontal_top(|ui| {
                    ui.spacing_mut().item_spacing.x = 10.0;
                    let (g, _) = ui
                        .allocate_exact_size(vec2(gutter, row_h * n as f32 + 8.0), Sense::hover());
                    let mut layouter = |ui: &egui::Ui, text: &dyn egui::TextBuffer, _wrap: f32| {
                        let mut job = LayoutJob::default();
                        let mut depth = 0;
                        for (k, line) in text.as_str().split('\n').enumerate() {
                            if k > 0 {
                                job.append(
                                    "\n",
                                    0.0,
                                    TextFormat {
                                        font_id: font.clone(),
                                        ..Default::default()
                                    },
                                );
                            }
                            editor::append_at(&mut job, line, &pal, &font, &mut depth);
                        }
                        job.wrap.max_width = f32::INFINITY;
                        ui.fonts_mut(|f| f.layout_job(job))
                    };
                    let out = egui::TextEdit::multiline(&mut self.code.edit_buf)
                        .id_salt(("code-editor", id))
                        .code_editor()
                        .font(font.clone())
                        .desired_width(f32::INFINITY)
                        .frame(egui::Frame::NONE)
                        .margin(egui::Margin::symmetric(0, 4))
                        .lock_focus(true)
                        .layouter(&mut layouter)
                        .show(ui);
                    let cw = ui.fonts_mut(|f| f.glyph_width(&font, 'Ж')).max(1.0);
                    let x = out.galley_pos.x + self.settings.code_max_line as f32 * cw;
                    ui.painter().vline(
                        x,
                        ui.clip_rect().y_range(),
                        Stroke::new(1.0, alpha(l.text, 0.08)),
                    );
                    if self.settings.code_indent_rainbow {
                        editor::indent_rainbow(
                            ui.painter(),
                            &out.galley,
                            out.galley_pos,
                            self.settings.code_tab as usize,
                            if self.look.dark() { 0.16 } else { 0.2 },
                        );
                    }
                    if self.settings.code_ws {
                        editor::whitespace(
                            ui.painter(),
                            &out.galley,
                            out.galley_pos,
                            alpha(l.text3, 0.45),
                        );
                    }
                    // numbers of lines next to the rows the editor laid out
                    let clip = ui.clip_rect();
                    let mut line = 1;
                    let mut new_line = true;
                    for row in &out.galley.rows {
                        let y = out.galley_pos.y + row.rect().center().y;
                        if new_line && y > clip.top() - 20.0 && y < clip.bottom() + 20.0 {
                            kit::line_right(
                                ui.painter(),
                                g.right(),
                                y,
                                &line.to_string(),
                                kit::mono(11.0),
                                l.text3,
                            );
                        }
                        new_line = row.ends_with_newline;
                        if row.ends_with_newline {
                            line += 1;
                        }
                    }
                    let _ = row_h;
                });
            });
    }

    /// The remarks of the check of a module; a click goes to the line.
    fn problems_panel(&mut self, ui: &mut egui::Ui, i: usize, rect: Rect) {
        let l = self.look.clone();
        ui.painter()
            .rect_filled(rect, l.r_card().min(12.0), alpha(l.bg, 0.35));
        let mut inner = ui.new_child(
            UiBuilder::new()
                .max_rect(rect.shrink(8.0))
                .layout(egui::Layout::top_down(egui::Align::Min)),
        );
        inner.set_clip_rect(rect.shrink(1.0));
        let diags = self
            .code
            .diags
            .clone()
            .filter(|(k, _)| *k == i)
            .map(|(_, d)| d);
        let mut close = false;
        let mut open = None;
        let mut fix: Option<Vec<usize>> = None;
        inner.horizontal(|ui| {
            let text = match (&self.code.check_job, &diags) {
                (Some(_), _) => tr("Проверяю модуль…").to_string(),
                (None, Some(d)) => {
                    let count = |s: editor::Severity| d.iter().filter(|x| x.severity == s).count();
                    trf("Проверка: ошибок {}, предупреждений {}, замечаний {}, советов {}", &[&count(editor::Severity::Error), &count(editor::Severity::Warning), &count(editor::Severity::Info), &count(editor::Severity::Hint)])
                }
                _ => String::new(),
            };
            ui.label(
                egui::RichText::new(text)
                    .font(kit::medium(theme::T_SMALL))
                    .color(l.text),
            );
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::icon_btn(icons::X, tr("Закрыть список"))
                    .small()
                    .show(ui)
                    .clicked()
                {
                    close = true;
                }
                let can: Vec<usize> = diags
                    .as_ref()
                    .map(|d| {
                        (0..d.len())
                            .filter(|&n| editor::FIXABLE.contains(&d[n].code.as_str()))
                            .collect()
                    })
                    .unwrap_or_default();
                if !can.is_empty()
                    && kit::btn(&trf("Исправить все ({})", &[&can.len()]))
                        .icon(icons::WAND_SPARKLES)
                        .small()
                        .tip(tr("Исправить все замечания, у которых исправление однозначно: написание ключевых слов, пробел после //, точка с запятой, пробелы у знаков, лишние пустые строки и «;»"))
                        .show(ui)
                        .clicked()
                {
                    fix = Some(can);
                }
            });
        });
        if let Some(v) = diags {
            // studio: rows are TREE_H high with no gap: show_rows counts the gap of the Ui too, so
            // with a gap it drew fewer rows than fit and the bottom of the list stayed empty
            inner.spacing_mut().item_spacing.y = 0.0;
            egui::ScrollArea::vertical()
                .id_salt("code-problems")
                .auto_shrink(false)
                .show_rows(&mut inner, 22.0, v.len(), |ui, range| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for k in range {
                        let d = &v[k];
                        let (r, resp) = ui
                            .allocate_exact_size(vec2(ui.available_width(), 22.0), Sense::click());
                        if editor::FIXABLE.contains(&d.code.as_str()) {
                            let b = Rect::from_min_max(
                                pos2(r.right() - 92.0, r.top() + 1.0),
                                pos2(r.right() - 4.0, r.bottom() - 1.0),
                            );
                            if ui
                                .put(b, |ui: &mut egui::Ui| {
                                    kit::btn(tr("Исправить")).small().show(ui)
                                })
                                .clicked()
                            {
                                fix = Some(vec![k]);
                            }
                        }
                        let p = ui.painter();
                        if resp.hovered() {
                            p.rect_filled(r, 4.0, alpha(l.text, 0.06));
                        }
                        let c = d.severity.color(&l);
                        p.circle_filled(pos2(r.left() + 9.0, r.center().y), 3.5, c);
                        let w = kit::line(
                            p,
                            r.left() + 20.0,
                            r.center().y,
                            &trf("строка {}", &[&(d.line + 1)]),
                            kit::mono(11.5),
                            l.text2,
                            90.0,
                        );
                        let x = r.left() + 30.0 + w.max(70.0);
                        let w2 = kit::line(
                            p,
                            x,
                            r.center().y,
                            &d.message,
                            kit::sans(theme::T_SMALL),
                            l.text,
                            r.width() - (x - r.left()) - 260.0,
                        );
                        kit::line(
                            p,
                            x + w2 + 12.0,
                            r.center().y,
                            &d.code,
                            kit::sans(theme::T_META),
                            l.text3,
                            140.0,
                        );
                        if resp
                            .on_hover_cursor(egui::CursorIcon::PointingHand)
                            .clicked()
                        {
                            open = Some(d.line);
                        }
                    }
                });
        }
        if close {
            self.code.problems = false;
        }
        if let Some(v) = fix {
            self.apply_fixes(ui.ctx(), i, &v);
        } else if let Some(line) = open {
            self.commit_edit();
            self.code.form_mode = FormMode::Code;
            self.code.scroll_to = Some(line);
            self.code.pending_flash(line);
        }
    }
}

impl Code {
    /// studio: the list of the tree is computed again (the filter or the subsystem changed).
    pub fn reset_shown(&mut self) {
        self.shown = None;
    }

    /// Lights the line once the text is on screen.
    fn pending_flash(&mut self, line: usize) {
        self.flash = Some((line, f64::MAX));
    }
}

/// The folder of a module under its object: «Формы», «Команды» or none.
fn folder_of(m: &Module) -> Option<&'static str> {
    if m.kind.starts_with("Форма ") {
        Some("Формы")
    } else if m.kind.starts_with("Команда ") {
        Some("Команды")
    } else {
        None
    }
}

/// Regions, procedures and functions of a module: (depth, name, line, icon).
fn outline(blocks: &[Block]) -> Vec<(usize, String, usize, char)> {
    let mut out = Vec::new();
    let mut open: Vec<usize> = Vec::new(); // ends of the regions around
    for b in blocks {
        if !matches!(
            b.kind,
            BlockKind::Region | BlockKind::Procedure | BlockKind::Function
        ) {
            continue;
        }
        while open.last().is_some_and(|&e| e < b.start) {
            open.pop();
        }
        let (icon, name) = match b.kind {
            BlockKind::Region => (icons::FOLDER, b.name.clone()),
            BlockKind::Function => (
                icons::BRACES,
                format!("{}(){}", b.name, if b.export { " Экспорт" } else { "" }),
            ),
            _ => (
                icons::BRACES,
                format!("{}{}", b.name, if b.export { " Экспорт" } else { "" }),
            ),
        };
        out.push((open.len(), name, b.start, icon));
        if b.kind == BlockKind::Region {
            open.push(b.end);
        }
    }
    out
}

/// Classes in the order of the Designer's tree.
/// studio: our own marks of the classes of metadata, in the manner of the Designer (a glyph and a colour by
/// the kind of class: common objects, reference data, documents, registers, reports and processing).
pub fn class_mark(class: &str) -> (char, egui::Color32) {
    use egui::Color32 as C;
    let common = C::from_rgb(0x8a, 0x9b, 0xb8);
    let refs = C::from_rgb(0xe0, 0xa1, 0x2e);
    let docs = C::from_rgb(0x4c, 0x8d, 0xf0);
    let regs = C::from_rgb(0x3f, 0xb5, 0x7a);
    let tools = C::from_rgb(0xb0, 0x6c, 0xe8);
    let warm = C::from_rgb(0xe8, 0x6a, 0x5c);
    match class {
        "Конфигурация" => (icons::DATABASE, warm),
        "Подсистемы" => (icons::LAYERS, warm),
        "ОбщиеМодули" => (icons::BRACES, common),
        "ПараметрыСеанса" => (icons::KEY_ROUND, common),
        "Роли" => (icons::SHIELD, warm),
        "ОбщиеРеквизиты" => (icons::TAGS, common),
        "ПланыОбмена" => (icons::REFRESH_CW, refs),
        "КритерииОтбора" => (icons::FILTER, common),
        "ПодпискиНаСобытия" => (icons::ZAP, common),
        "РегламентныеЗадания" => (icons::CLOCK, common),
        "Боты" => (icons::SPARKLES, common),
        "ФункциональныеОпции" => (icons::TOGGLE_LEFT, common),
        "ПараметрыФункциональныхОпций" => (icons::SLIDERS_HORIZONTAL, common),
        "ОпределяемыеТипы" => (icons::TYPE, common),
        "ХранилищаНастроек" => (icons::SAVE, common),
        "ОбщиеФормы" => (icons::LAYOUT_GRID, common),
        "ОбщиеКоманды" => (icons::COMMAND, common),
        "ГруппыКоманд" => (icons::LIST, common),
        "ОбщиеМакеты" => (icons::FILE_SPREADSHEET, common),
        "ОбщиеКартинки" => (icons::IMAGE, common),
        "XDTOПакеты" => (icons::PACKAGE, common),
        "WebСервисы" => (icons::SATELLITE, common),
        "HTTPСервисы" => (icons::LINK, common),
        "WSСсылки" => (icons::EXTERNAL_LINK, common),
        "СервисыИнтеграции" => (icons::ORBIT, common),
        "ЭлементыСтиля" => (icons::PALETTE, common),
        "Стили" => (icons::DROPLETS, common),
        "Языки" => (icons::LANGUAGES, common),
        "Константы" => (icons::HASH, refs),
        "Справочники" => (icons::BOOK_OPEN, refs),
        "Документы" => (icons::FILE_TEXT, docs),
        "НумераторыДокументов" => (icons::LIST_FILTER, docs),
        "Последовательности" => (icons::ROWS_3, docs),
        "ЖурналыДокументов" => (icons::COLUMNS_3, docs),
        "Перечисления" => (icons::LIST, refs),
        "Отчеты" => (icons::ACTIVITY, tools),
        "Обработки" => (icons::SETTINGS_2, tools),
        "ПланыВидовХарактеристик" => (icons::TAG, refs),
        "ПланыСчетов" => (icons::GRID_3X3, refs),
        "ПланыВидовРасчета" => (icons::CALENDAR, refs),
        "РегистрыСведений" => (icons::TABLE_2, regs),
        "РегистрыНакопления" => (icons::TABLE_PROPERTIES, regs),
        "РегистрыБухгалтерии" => (icons::FILE_SPREADSHEET, regs),
        "РегистрыРасчета" => (icons::GAUGE, regs),
        "БизнесПроцессы" => (icons::MAP, docs),
        "Задачи" => (icons::CHECK, docs),
        "ВнешниеИсточникиДанных" => (icons::HARD_DRIVE, common),
        _ => (icons::FOLDER, common),
    }
}

struct TraceOnDrop(std::time::Instant, &'static str);
impl Drop for TraceOnDrop {
    fn drop(&mut self) {
        if std::env::var_os("STUDIO_FRAMES").is_some() {
            eprintln!("{}: {:.1} ms", self.1, self.0.elapsed().as_secs_f64() * 1000.0);
        }
    }
}

/// What a line of the tree opens.
enum Row {
    /// A class or a folder: it only folds.
    Node,
    /// An object: folds and shows its properties.
    Object(String, String),
    Module(usize),
    /// A form: its properties (the node itself) or the form as a window.
    Form(usize, FormMode),
    /// A region or a method of the chosen module.
    Line(usize),
    /// studio: a subsystem: a click filters the tree by it.
    Subsystem(String),
}

struct TreeRow {
    depth: u8,
    label: String,
    /// The key of a node that folds; empty for leaves.
    key: String,
    /// The node is unfolded.
    open: bool,
    icon: char,
    /// studio: the colour of the class mark (classes and objects).
    tint: Option<egui::Color32>,
    what: Row,
    /// Modules inside a node.
    count: usize,
}

/// The tree of the modules in `shown`, with only the open nodes unfolded (all of them while searching); the
/// chosen module shows its outline under it.
#[allow(clippy::too_many_arguments)] // one caller; the inputs are the tree view's own state, kept flat
fn tree_rows(
    mods: &[Module],
    shown: &[usize],
    open: &HashSet<String>,
    all: bool,
    chosen: Option<usize>,
    outline: &[(usize, String, usize, char)],
    closed: &HashSet<String>,
    folded: &HashSet<usize>,
    extra: &[(String, String)],
    subsystems: Option<&onec_1cd::sources::MetaTree>,
) -> Vec<TreeRow> {
    use std::collections::BTreeMap;
    // class → object → folder ("" for modules of the object itself) → modules
    type Objects = BTreeMap<String, BTreeMap<&'static str, Vec<(String, usize)>>>;
    let mut tree: BTreeMap<String, Objects> = BTreeMap::new();
    for &i in shown {
        let m = &mods[i];
        let (folder, name) = match folder_of(m) {
            Some(f) => (
                f,
                m.kind
                    .split_once(' ')
                    .map_or(m.kind.clone(), |x| x.1.to_string()),
            ),
            None => ("", m.kind.clone()),
        };
        tree.entry(m.class.clone())
            .or_default()
            .entry(m.object.clone())
            .or_default()
            .entry(folder)
            .or_default()
            .push((name, i));
    }
    // studio: objects without modules (roles, subsystems, common attributes…) stand in the tree too
    for (class, object) in extra {
        if subsystems.is_some() && class == "Подсистемы" {
            tree.entry(class.clone()).or_default();
            continue;
        }
        tree.entry(class.clone()).or_default().entry(object.clone()).or_default();
    }
    let mut classes: Vec<_> = tree.into_iter().collect();
    let rank = |c: &str| onec_1cd::sources::class_rank(c);
    classes.sort_by(|a, b| (rank(&a.0), &a.0).cmp(&(rank(&b.0), &b.0)));
    let is_open = |k: &str| all || open.contains(k);
    let mut rows = Vec::new();
    let module_row = |rows: &mut Vec<TreeRow>, depth: u8, label: String, icon: char, i: usize| {
        // studio: the chosen module folds and unfolds its outline (key «#m<i>»)
        let has_outline = chosen == Some(i) && !outline.is_empty();
        let key = if has_outline { format!("#m{i}") } else { String::new() };
        let unfolded = has_outline && !closed.contains(&key);
        rows.push(TreeRow {
            depth,
            label,
            key,
            open: unfolded,
            icon,
            tint: None,
            what: Row::Module(i),
            count: 0,
        });
        if unfolded {
            // regions fold: what is inside a folded region is left out
            let mut hide_below: Option<usize> = None;
            for (d, name, line, icon) in outline {
                if hide_below.is_some_and(|h| *d > h) {
                    continue;
                }
                hide_below = None;
                let region = *icon == icons::FOLDER;
                // studio: a procedure or function folds in the editor (key «!<line>»)
                let key = if region {
                    format!("#{i}/{line}")
                } else {
                    format!("!{line}")
                };
                let open = if region { !closed.contains(&key) } else { !folded.contains(line) };
                if region && !open {
                    hide_below = Some(*d);
                }
                rows.push(TreeRow {
                    depth: depth + 1 + *d as u8,
                    label: name.clone(),
                    key,
                    open,
                    icon: *icon,
                    tint: None,
                    what: Row::Line(*line),
                    count: 0,
                });
            }
        }
    };
    for (class, objects) in classes {
        let (class_icon, class_tint) = class_mark(&class);
        let count = if class == "Подсистемы" {
            subsystems.map_or(objects.len(), |m| m.subsystem_paths().len())
        } else {
            objects.values().map(|f| f.values().map(Vec::len).sum::<usize>().max(1)).sum()
        };
        rows.push(TreeRow {
            depth: 0,
            label: class.clone(),
            key: class.clone(),
            open: is_open(&class),
            icon: class_icon,
            tint: Some(class_tint),
            what: Row::Node,
            count,
        });
        if !is_open(&class) {
            continue;
        }
        if let (Some(m), "Подсистемы") = (subsystems, class.as_str()) {
            fn walk(rows: &mut Vec<TreeRow>, list: &[onec_1cd::sources::Subsystem], base: &str, depth: u8, is_open: &dyn Fn(&str) -> bool) {
                let (icon, tint) = class_mark("Подсистемы");
                for s in list {
                    let path = if base.is_empty() { s.name.clone() } else { format!("{base}/{}", s.name) };
                    let key = if s.children.is_empty() { String::new() } else { format!("Подсистемы/{path}") };
                    let open = !key.is_empty() && is_open(&key);
                    rows.push(TreeRow { depth, label: s.name.clone(), key, open, icon, tint: Some(tint), what: Row::Subsystem(path.clone()), count: s.content.len() });
                    if open {
                        walk(rows, &s.children, &path, depth + 1, is_open);
                    }
                }
            }
            walk(&mut rows, &m.subsystems, "", 1, &is_open);
            continue;
        }
        for (object, folders) in objects {
            // a common module is one module: a leaf named by the module, as in the Designer
            let single = folders.len() == 1
                && folders.get("").is_some_and(|v| v.len() == 1)
                && matches!(
                    class.as_str(),
                    "ОбщиеМодули" | "HTTPСервисы" | "WebСервисы" | "ОбщиеКоманды"
                );
            if single && !object.is_empty() {
                module_row(
                    &mut rows,
                    1,
                    object.clone(),
                    icons::BRACES,
                    folders[""][0].1,
                );
                continue;
            }
            if folders.is_empty() {
                // studio: an object without modules: a leaf that shows its properties
                rows.push(TreeRow {
                    depth: 1,
                    label: object.clone(),
                    key: String::new(),
                    open: false,
                    icon: class_icon,
                    tint: Some(class_tint),
                    what: Row::Object(class.clone(), object.clone()),
                    count: 0,
                });
                continue;
            }
            let (depth, base) = if object.is_empty() {
                (1u8, class.clone())
            } else {
                let key = format!("{class}/{object}");
                let count = folders.values().map(Vec::len).sum();
                rows.push(TreeRow {
                    depth: 1,
                    label: object.clone(),
                    key: key.clone(),
                    open: is_open(&key),
                    icon: class_icon,
                    tint: Some(class_tint),
                    what: Row::Object(class.clone(), object.clone()),
                    count,
                });
                if !is_open(&key) {
                    continue;
                }
                (2u8, key)
            };
            // as in the Designer: the object's own modules, then forms, then commands
            let mut folders: Vec<_> = folders.into_iter().collect();
            folders.sort_by_key(|(f, _)| match *f {
                "" => 0,
                "Формы" => 1,
                _ => 2,
            });
            for (folder, mut items) in folders {
                if folder.is_empty() {
                    items.sort_by_key(|(k, _)| match k.as_str() {
                        "Модуль объекта" => 0,
                        "Модуль набора записей" => 1,
                        "Модуль менеджера" => 2,
                        _ => 3,
                    });
                }
                let (d, show) = if folder.is_empty() {
                    (depth, true)
                } else {
                    let key = format!("{base}/{folder}");
                    rows.push(TreeRow {
                        depth,
                        label: folder.to_string(),
                        key: key.clone(),
                        open: is_open(&key),
                        icon: icons::FOLDER,
                        tint: None,
                        what: Row::Node,
                        count: items.len(),
                    });
                    (depth + 1, is_open(&key))
                };
                if !show {
                    continue;
                }
                for (name, i) in items {
                    if folder == "Формы" {
                        // a form: the node shows its properties; under it the form itself and its module
                        let key = format!("{base}/{folder}/{}", mods[i].kind);
                        let open = is_open(&key);
                        rows.push(TreeRow {
                            depth: d,
                            label: name,
                            key,
                            open,
                            icon: icons::LAYOUT_GRID,
                            tint: None,
                            what: Row::Form(i, FormMode::Props),
                            count: 0,
                        });
                        if open {
                            rows.push(TreeRow {
                                depth: d + 1,
                                label: tr("Форма").into(),
                                key: String::new(),
                                open: false,
                                icon: icons::MONITOR,
                                tint: None,
                                what: Row::Form(i, FormMode::Form),
                                count: 0,
                            });
                            module_row(&mut rows, d + 1, tr("Модуль").into(), icons::BRACES, i);
                        }
                        continue;
                    }
                    module_row(&mut rows, d, name, icons::BRACES, i);
                }
            }
        }
    }
    rows
}

pub(crate) const KEYWORDS: &[&str] = &[
    "процедура",
    "функция",
    "конецпроцедуры",
    "конецфункции",
    "если",
    "тогда",
    "иначе",
    "иначеесли",
    "конецесли",
    "для",
    "каждого",
    "из",
    "по",
    "цикл",
    "конеццикла",
    "пока",
    "возврат",
    "экспорт",
    "знач",
    "перем",
    "новый",
    "попытка",
    "исключение",
    "конецпопытки",
    "вызватьисключение",
    "и",
    "или",
    "не",
    "истина",
    "ложь",
    "неопределено",
    "продолжить",
    "прервать",
    "выполнить",
    "null",
    "procedure",
    "function",
    "endprocedure",
    "endfunction",
    "if",
    "then",
    "else",
    "elsif",
    "endif",
    "for",
    "each",
    "in",
    "to",
    "do",
    "enddo",
    "while",
    "return",
    "export",
    "val",
    "var",
    "new",
    "try",
    "except",
    "endtry",
    "raise",
    "and",
    "or",
    "not",
    "true",
    "false",
    "undefined",
];

/// Events of a managed form, as their handlers are usually named.
const FORM_EVENTS: &[&str] = &[
    "ПриСозданииНаСервере",
    "ПриОткрытии",
    "ПередЗакрытием",
    "ПриЗакрытии",
    "ОбработкаОповещения",
    "ОбработкаВыбора",
    "ПриЧтенииНаСервере",
    "ПередЗаписью",
    "ПередЗаписьюНаСервере",
    "ПриЗаписиНаСервере",
    "ПослеЗаписи",
    "ПослеЗаписиНаСервере",
    "ОбработкаПроверкиЗаполненияНаСервере",
    "ПриЗагрузкеДанныхИзНастроекНаСервере",
    "ПередЗагрузкойДанныхИзНастроекНаСервере",
    "ПриСохраненииДанныхВНастройкахНаСервере",
    "ВнешнееСобытие",
    "ОбработкаАктивизацииСтроки",
    "ПриИзменении",
    "OnCreateAtServer",
    "OnOpen",
    "BeforeClose",
    "OnClose",
    "NotificationProcessing",
    "ChoiceProcessing",
    "OnReadAtServer",
    "BeforeWrite",
    "BeforeWriteAtServer",
    "OnWriteAtServer",
    "AfterWrite",
    "AfterWriteAtServer",
    "FillCheckProcessingAtServer",
];

/// The kind of an element of a form in words.
fn kind_word(k: &forms::Kind) -> &'static str {
    use forms::Kind;
    match k {
        Kind::Group { .. } => tr("группа"),
        Kind::Pages => tr("страницы"),
        Kind::Page => tr("страница"),
        Kind::CommandBar => tr("командная панель"),
        Kind::Submenu => tr("подменю"),
        Kind::ButtonGroup => tr("группа кнопок"),
        Kind::Input => tr("поле ввода"),
        Kind::Label => tr("поле надписи"),
        Kind::Check => tr("флажок"),
        Kind::Radio => tr("переключатель"),
        Kind::Picture => tr("поле картинки"),
        Kind::OtherField => tr("поле"),
        Kind::Text => tr("декорация"),
        Kind::Image => tr("картинка"),
        Kind::Button => tr("кнопка"),
        Kind::Hyperlink => tr("гиперссылка"),
        Kind::Table => tr("таблица"),
        Kind::Unknown => tr("элемент"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_follow_the_modules_when_the_list_is_named() {
        let mut c = Code {
            chosen: Some(0),
            auto_checked: Some(2),
            history: vec![(1, 7), (0, 3)],
            ..Default::default()
        };
        c.edits.insert(1, Arc::new(vec!["x".into()]));
        c.uses = Some(("w".into(), vec![Use { module: 2, line: 1, text: String::new() }], false));
        c.outline_closed.insert("#m0".into());
        c.outline_closed.insert("#1/12".into());
        c.outline_closed.insert("Справочники".into());
        c.shown = Some((String::new(), Arc::new(vec![0, 1, 2])));
        // 0 -> 2, 1 -> 0, 2 -> 1
        c.moved(&[2, 0, 1]);
        assert_eq!(c.chosen, Some(2));
        assert_eq!(c.auto_checked, Some(1));
        assert_eq!(c.history, vec![(0, 7), (2, 3)]);
        assert!(c.edits.contains_key(&0) && c.edits.len() == 1);
        assert_eq!(c.uses.as_ref().unwrap().1[0].module, 1);
        let mut keys: Vec<&str> = c.outline_closed.iter().map(String::as_str).collect();
        keys.sort();
        assert_eq!(keys, ["#0/12", "#m2", "Справочники"]);
        assert!(c.shown.is_none());
    }
}
