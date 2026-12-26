//! «Bazalar»: the infobase list (`ibases.v8i`) by folders with search, the platform each base starts with,
//! 1C:Enterprise and the Designer, a new base (existing, or a new empty file base), facts about a base.

use onec_reader_ui::i18n::{tr, trf};
use crate::app::Studio;
use crate::bases::{Start};
use crate::bases::{self, EditBase, Kind, NewBase};
use crate::config::{Config, Section};
use crate::task::{Task, repainter};
use crate::widgets::{self, Pick, Row};
use eframe::egui::{self, Rect, UiBuilder, pos2, vec2};
use onec_core::diagnose::{Finding, Fix, Severity};
use onec_core::{ConfigSummary, FileFacts, Infobase, Platform};
use onec_reader_ui::theme::{GAP, T_META, T_SMALL, T_TITLE, TOP};
use onec_reader_ui::{icons, kit};
use std::collections::HashMap;
use std::sync::Arc;
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// A start being watched: if 1C ends within [`WATCH`], what it printed is read for the reason.
pub struct Run {
    pub name: String,
    child: std::process::Child,
    log: PathBuf,
    started: Instant,
    dark: bool,
}

/// How long a start is watched: 1C that runs longer has started.
const WATCH: Duration = Duration::from_secs(60);

/// A start that failed: the reasons found and what 1C printed.
#[derive(Clone, Debug)]
pub struct Failure {
    pub findings: Vec<Finding>,
    pub log: String,
    pub code: Option<i32>,
}

pub struct Bases {
    pub path: PathBuf,
    pub list: Vec<Infobase>,
    pub error: Option<String>,
    pub platforms: Vec<Platform>,
    pub query: String,
    /// The selected base (by name).
    pub selected: Option<String>,
    facts: Option<(String, FileFacts)>,
    pub info: HashMap<String, Result<ConfigSummary, String>>,
    info_task: Option<(String, Task<ConfigSummary>)>,
    create_task: Option<Task<String>>,
    pub form: Option<NewBase>,
    form_error: Option<String>,
    confirm_remove: Option<String>,
    /// studio: choosing the EDT workspace of a base: (base, folder typed).
    pub edit: Option<EditBase>,
    edit_error: Option<String>,
    pub edt_pick: Option<(String, String)>,
    /// The list file is not there yet (1C has not made it): no bases, not an error.
    pub missing: bool,
    pub runs: Vec<Run>,
    /// The last failed start of a base.
    pub failures: HashMap<String, Failure>,
    /// «Проверить запуск»: the checks of a base, made when it is selected or the button is pressed.
    pub checks: HashMap<String, Vec<Finding>>,
    /// What the rows show besides the names, for the list as read and the platforms found (see [`Bases::rows`]).
    rows: Option<(RowsKey, Arc<Vec<bases::RowFacts>>)>,
}

/// What the facts of the rows depend on besides the list: the number of platforms found and the platforms chosen
/// for bases.
type RowsKey = (usize, std::collections::BTreeMap<String, String>);

impl Bases {
    pub fn new(cfg: &Config) -> Bases {
        let mut b = Bases {
            path: cfg.ibases_path(),
            list: vec![],
            error: None,
            platforms: onec_core::find_platforms(&cfg.platform_roots()),
            query: String::new(),
            selected: None,
            facts: None,
            info: HashMap::new(),
            info_task: None,
            create_task: None,
            form: None,
            form_error: None,
            confirm_remove: None,
            edit: None,
            edit_error: None,
            edt_pick: None,
            missing: false,
            runs: vec![],
            failures: HashMap::new(),
            checks: HashMap::new(),
            rows: None,
        };
        b.reload();
        b
    }

    /// Reads the list again (it is small: no thread needed).
    pub fn reload(&mut self) {
        self.checks.clear();
        self.rows = None;
        self.missing = !self.path.exists();
        if self.missing {
            self.list.clear();
            self.error = None;
            self.selected = None;
            return;
        }
        match onec_core::parse_ibases(&self.path) {
            Ok(l) => {
                self.list = l;
                self.error = None;
            }
            Err(e) => {
                self.list.clear();
                self.error = Some(e);
            }
        }
        if self.selected.as_ref().is_some_and(|s| !self.list.iter().any(|b| &b.name == s)) {
            self.selected = None;
        }
    }

    pub fn select_name(&mut self, name: &str) {
        if self.list.iter().any(|b| b.name == name) {
            self.selected = Some(name.into());
        }
    }

    /// The checks of a base before it starts (cached until the list is read again).
    pub fn check(&mut self, cfg: &Config, name: &str) -> Vec<Finding> {
        if !self.checks.contains_key(name) {
            let Some(ib) = self.base(name).cloned() else { return vec![] };
            let p = self.platform_for(cfg, &ib);
            self.checks.insert(name.to_string(), onec_core::diagnose::check_base(&ib, &self.platforms, p.as_ref()));
        }
        self.checks[name].clone()
    }

    pub fn busy(&self) -> bool {
        self.info_task.is_some() || self.create_task.is_some()
    }

    fn base(&self, name: &str) -> Option<&Infobase> {
        self.list.iter().find(|b| b.name == name)
    }

    /// The platform `ib` starts with: the one chosen in the window, else by its mask.
    pub fn platform_for(&self, cfg: &Config, ib: &Infobase) -> Option<Platform> {
        bases::platform_for(&self.platforms, &cfg.base_platform, ib).cloned()
    }

    /// The facts of the rows ([`bases::row_facts`]), worked out again when the list is read again, the
    /// platforms are found again or a platform is chosen for a base.
    pub fn rows(&mut self, cfg: &Config) -> Arc<Vec<bases::RowFacts>> {
        let key = (self.platforms.len(), cfg.base_platform.clone());
        match &self.rows {
            Some((k, r)) if *k == key && r.len() == self.list.len() => r.clone(),
            _ => {
                let r = Arc::new(bases::row_facts(&self.list, &self.platforms, &cfg.base_platform));
                self.rows = Some((key, r.clone()));
                r
            }
        }
    }
}

impl Studio {
    pub fn poll_bases(&mut self, ctx: &egui::Context) {
        let mut ended = vec![];
        self.bases.runs.retain_mut(|r| match r.child.try_wait() {
            Ok(Some(st)) => {
                ended.push((r.name.clone(), st.code(), r.log.clone(), r.dark, st.success()));
                false
            }
            Ok(None) => r.started.elapsed() < WATCH,
            Err(_) => false,
        });
        if !self.bases.runs.is_empty() {
            ctx.request_repaint_after(Duration::from_millis(700));
        }
        for (name, code, log, dark, ok) in ended {
            let text = std::fs::read(&log).map(|b| String::from_utf8_lossy(&b[b.len().saturating_sub(64 * 1024)..]).into_owned()).unwrap_or_default();
            if ok {
                self.bases.failures.remove(&name);
                continue;
            }
            let findings = onec_core::diagnose::read_start(code, &text, dark);
            let first = findings.first().map(|f| tr_finding(&f.title).to_string()).unwrap_or_default();
            self.bases.failures.insert(name.clone(), Failure { findings, log: text, code });
            self.bases.selected = Some(name.clone());
            self.bases.form = None;
            self.toast_bad(ctx, tr("1С не запустилась"), format!("{name}: {first}"));
        }
        if let Some((name, t)) = self.bases.info_task.as_mut()
            && let Some(r) = t.poll() {
                let name = name.clone();
                if let Err(e) = &r {
                    self.toast_bad(ctx, tr("Сведения не прочитаны"), e.clone());
                }
                self.bases.info.insert(name, r);
                self.bases.info_task = None;
            }
        if let Some(t) = self.bases.create_task.as_mut()
            && let Some(r) = t.poll() {
                self.bases.create_task = None;
                match r {
                    Ok(name) => {
                        self.bases.reload();
                        self.bases.selected = Some(name.clone());
                        self.bases.form = None;
                        self.toast_ok(ctx, tr("База добавлена"), name);
                    }
                    Err(e) => self.bases.form_error = Some(e),
                }
            }
    }

    fn start_base(&mut self, ctx: &egui::Context, name: &str, start: Start) {
        let Some(ib) = self.bases.base(name).cloned() else { return };
        let Some(p) = self.bases.platform_for(&self.cfg, &ib) else {
            self.toast_bad(ctx, tr("Нет платформы"), bases::platform_label(&self.bases.platforms, &ib.version));
            return;
        };
        let log = onec_core::cache_dir().join("starts").join(format!("{}.log", name.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect::<String>()));
        let dark = self.cfg.launch.look != "original";
        let started = bases::start_command(&p, &ib, start, &self.cfg.launch)
            .and_then(|cmd| onec_core::spawn_logged(&cmd, &bases::look_env(&self.cfg.launch), &log));
        match started {
            Ok(child) => {
                self.bases.failures.remove(name);
                self.bases.runs.retain(|r| r.name != name);
                self.bases.runs.push(Run { name: name.to_string(), child, log, started: Instant::now(), dark });
                let what = match start {
                    Start::Designer => tr("Конфигуратор"),
                    Start::Thin => tr("Тонкий клиент"),
                    Start::Enterprise => tr("1С:Предприятие"),
                };
                self.toast_ok(ctx, &trf("{} запускается", &[&what]), format!("{name} · {}", p.version_text()));
            }
            Err(e) => self.toast_bad(ctx, tr("1С не запустилась"), e),
        }
    }

    /// studio: 1C:EDT with the workspace of the base.
    fn start_edt(&mut self, ctx: &egui::Context, name: &str, workspace: &str) {
        let Some(edt) = self.releases.edt_binary() else {
            self.toast_bad(ctx, tr("1C:EDT не найдена"), tr("Установите 1C:EDT (раздел «Загрузка») или укажите её папку в 1C_Loader"));
            return;
        };
        match bases::edt_command(&edt, workspace).and_then(|cmd| onec_core::spawn(&cmd, &[]).map(|_| ())) {
            Ok(()) => {
                self.cfg.base_workspace.insert(name.to_string(), workspace.trim().to_string());
                self.bases.edt_pick = None;
                self.toast_ok(ctx, tr("1C:EDT запускается"), workspace.trim().to_string());
            }
            Err(e) => self.toast_bad(ctx, tr("1C:EDT не запустилась"), e),
        }
    }

    pub fn show_bases(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        let mut right = widgets::header(ui, head, crate::config::Section::Bases.label(), &format!("{} · {}", self.bases.list.len(), self.bases.path.display()), &l);
        if kit::btn(tr("Новая база")).icon(icons::PLUS).solid().show(&mut right).clicked() {
            self.bases.edit = None;
            self.bases.form = Some(NewBase::default());
            self.bases.form_error = None;
        }
        if kit::icon_btn(icons::REFRESH_CW, tr("Перечитать список баз")).show(&mut right).clicked() {
            self.bases.reload();
            self.bases.platforms = onec_core::find_platforms(&self.cfg.platform_roots());
        }
        right.add_space(6.0);
        kit::search(&mut right, widgets::id("bases-search"), &mut self.bases.query, tr("Поиск: имя, группа, путь"), 260.0);

        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        let split = (body.width() * 0.52).clamp(320.0, body.width() - 360.0);
        let left = Rect::from_min_size(body.min, vec2(split, body.height()));
        let side = Rect::from_min_max(pos2(left.right() + GAP, body.top()), body.max);

        // the list
        let mut c = widgets::card(ui, &fx, left);
        if self.bases.missing {
            widgets::empty(&mut c, left, icons::DATABASE, tr("Баз пока нет"), &trf("Список 1С ({}) ещё не создан: добавьте базу кнопкой «Новая база»", &[&self.bases.path.display()]));
        } else if let Some(e) = &self.bases.error {
            widgets::empty(&mut c, left, icons::TRIANGLE_ALERT, tr("Список баз не прочитан"), e);
        } else {
            let groups = bases::groups(&self.bases.list, &self.bases.query);
            if groups.is_empty() {
                let t = if self.bases.list.is_empty() { tr("Баз пока нет") } else { tr("Ничего не найдено") };
                widgets::empty(&mut c, left, icons::DATABASE, t, tr("Добавьте базу кнопкой «Новая база»"));
            }
            let searching = !self.bases.query.trim().is_empty();
            let facts = self.bases.rows(&self.cfg);
            egui::ScrollArea::vertical().id_salt("bases-list").auto_shrink([false, false]).show(&mut c, |ui| {
                for g in &groups {
                    let mut indent = 0.0;
                    if g.folder != "/" {
                        let open = searching || !self.cfg.folded.contains(&g.folder);
                        if widgets::folder_row(ui, g.title(), g.bases.len(), open).clicked() && !searching {
                            if open {
                                self.cfg.folded.push(g.folder.clone());
                            } else {
                                self.cfg.folded.retain(|f| f != &g.folder);
                            }
                        }
                        if !open {
                            continue;
                        }
                        indent = 18.0;
                    }
                    for &i in &g.bases {
                        let b = &self.bases.list[i];
                        let glyph = match b.kind() {
                            "server" => icons::HARD_DRIVE,
                            "web" => icons::LINK,
                            _ => icons::DATABASE,
                        };
                        let Some(f) = facts.get(i) else { continue };
                        let sel = self.bases.selected.as_deref() == Some(b.name.as_str());
                        let r = Row {
                            glyph,
                            title: &b.name,
                            sub: &b.location(),
                            right: &f.platform,
                            right_color: (!f.ok).then_some(l.warn),
                            selected: sel,
                            dim: !f.exists,
                            indent,
                        }
                        .show(ui, widgets::id(("base", i)));
                        if r.clicked() {
                            self.bases.selected = Some(b.name.clone());
                            self.bases.form = None;
                            self.bases.edit = None;
                        }
                        if r.double_clicked() {
                            let n = b.name.clone();
                            self.start_base(&ctx, &n, Start::Enterprise);
                        }
                    }
                }
            });
        }

        // the side: the form of a new base, or the selected base
        let mut s = widgets::card(ui, &fx, side);
        if self.bases.form.is_some() {
            self.new_base_form(&mut s, &ctx);
        } else if self.bases.edit.is_some() {
            self.edit_base_form(&mut s, &ctx);
        } else if let Some(name) = self.bases.selected.clone() {
            self.base_details(&mut s, &ctx, &name);
        } else {
            widgets::empty(&mut s, side, icons::MOUSE_POINTER_CLICK, tr("Выберите базу"), tr("Двойной щелчок — запуск 1С:Предприятия"));
        }
    }

    fn base_details(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, name: &str) {
        let l = self.reader.look.clone();
        let Some(ib) = self.bases.base(name).cloned() else { return };
        egui::ScrollArea::vertical().id_salt("base-details").auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new(&ib.name).font(kit::medium(T_TITLE)).color(l.text));
            ui.horizontal(|ui| {
                let kind = match ib.kind() {
                    "file" => tr("файловая"),
                    "server" => tr("серверная"),
                    "web" => tr("веб"),
                    _ => tr("другая"),
                };
                kit::chip(ui, kind, l.accent);
                if !ib.exists() {
                    kit::chip(ui, tr("нет каталога"), l.bad);
                }
                if !ib.version.is_empty() {
                    kit::chip(ui, &trf("версия {}", &[&ib.version]), l.text2);
                }
            });
            ui.add_space(10.0);
            let platform = self.bases.platform_for(&self.cfg, &ib);
            ui.horizontal_wrapped(|ui| {
                let can = platform.is_some();
                if kit::btn(tr("1С:Предприятие")).icon(icons::ROCKET).solid().enabled(can).tip(tr("Запуск (двойной щелчок по базе)")).show(ui).clicked() {
                    self.start_base(ctx, name, Start::Enterprise);
                }
                if kit::btn(tr("Тонкий клиент")).icon(icons::MONITOR).enabled(can).tip(tr("1С:Предприятие в тонком клиенте (1cv8c)")).show(ui).clicked() {
                    self.start_base(ctx, name, Start::Thin);
                }
                if kit::btn(tr("Конфигуратор")).icon(icons::BRACES).enabled(can).show(ui).clicked() {
                    self.start_base(ctx, name, Start::Designer);
                }
                let ws = self.cfg.base_workspace.get(name).cloned();
                let tip = match &ws {
                    Some(w) => trf("1C:EDT с рабочей областью {}", &[w]),
                    None => tr("1C:EDT: выбрать рабочую область для этой базы").to_string(),
                };
                if kit::btn("1C:EDT").icon(icons::LAYERS).tip(&tip).show(ui).clicked() {
                    match ws {
                        Some(w) if std::path::Path::new(&w).is_dir() => self.start_edt(ctx, name, &w),
                        _ => self.bases.edt_pick = Some((name.to_string(), String::new())),
                    }
                }
            });
            // studio: the workspace of 1C:EDT for this base, chosen once
            if self.bases.edt_pick.as_ref().is_some_and(|(n, _)| n == name) {
                ui.add_space(6.0);
                widgets::note(ui, tr("Рабочая область 1C:EDT для этой базы (запомнится; забыть — крестик у её пути):"));
                let known = self.releases.edt_workspaces();
                let mut go = None;
                if let Some((_, w)) = self.bases.edt_pick.as_mut() {
                    for k in &known {
                        if ui.selectable_label(w == k, k).clicked() {
                            *w = k.clone();
                        }
                    }
                    widgets::path_field(ui, tr("Папка рабочей области"), w, Pick::Folder, "~/edt/workspace");
                    ui.horizontal(|ui| {
                        if kit::btn(tr("Открыть в 1C:EDT")).small().solid().enabled(!w.trim().is_empty()).show(ui).clicked() {
                            go = Some(w.clone());
                        }
                        if kit::btn(tr("Отмена")).small().ghost().show(ui).clicked() {
                            go = Some(String::new());
                        }
                    });
                }
                match go {
                    Some(w) if !w.is_empty() => self.start_edt(ctx, name, &w),
                    Some(_) => self.bases.edt_pick = None,
                    None => {}
                }
            }
            if self.cfg.base_workspace.contains_key(name) {
                ui.horizontal(|ui| {
                    let w = self.cfg.base_workspace[name].clone();
                    widgets::kv(ui, tr("Рабочая область EDT"), &w, 140.0);
                    if kit::icon_btn(icons::X, tr("Забыть рабочую область")).small().show(ui).clicked() {
                        self.cfg.base_workspace.remove(name);
                    }
                });
            }
            ui.add_space(6.0);
            ui.horizontal_wrapped(|ui| {
                let file = ib.connect.get("File").map(PathBuf::from);
                let has_1cd = file.as_ref().is_some_and(|d| d.join("1Cv8.1CD").is_file());
                if kit::btn(tr("Открыть в «Чтение базы»")).icon(icons::BOOK_OPEN).ghost().enabled(has_1cd).tip(tr("Таблицы и код базы без 1С, только чтение")).show(ui).clicked()
                    && let Some(d) = &file {
                        self.read_file(ctx, d.join("1Cv8.1CD"));
                    }
                if kit::icon_btn(icons::FOLDER_OPEN, tr("Открыть каталог базы")).enabled(file.as_ref().is_some_and(|d| d.is_dir())).show(ui).clicked()
                    && let Some(d) = &file {
                        widgets::open_path(d);
                    }
                if kit::btn(tr("Изменить")).icon(icons::SLIDERS_HORIZONTAL).ghost().tip(tr("Имя, группа, расположение, версия платформы, клиент, параметры")).show(ui).clicked() {
                    self.bases.edit = Some(EditBase::of(&ib));
                    self.bases.edit_error = None;
                }
                if kit::icon_btn(icons::X, tr("Убрать из списка (файлы базы не трогаются)")).show(ui).clicked() {
                    self.bases.confirm_remove = Some(name.to_string());
                }
            });
            if self.bases.confirm_remove.as_deref() == Some(name) {
                ui.add_space(6.0);
                widgets::note(ui, tr("Убрать базу из списка? Сама база и её файлы останутся; прежний список сохранится как ibases.v8i.bak."));
                ui.horizontal(|ui| {
                    if kit::btn(tr("Убрать")).tone(l.bad).show(ui).clicked() {
                        match onec_core::remove_infobase(&self.bases.path, name) {
                            Ok(()) => {
                                self.bases.reload();
                                self.toast_ok(ctx, tr("Убрана из списка"), name.to_string());
                            }
                            Err(e) => self.toast_bad(ctx, tr("Не убрана"), e),
                        }
                        self.bases.confirm_remove = None;
                    }
                    if kit::btn(tr("Отмена")).ghost().show(ui).clicked() {
                        self.bases.confirm_remove = None;
                    }
                });
            }

            self.start_check(ui, ctx, name, &ib);

            ui.add_space(14.0);
            kit::section(ui, tr("РАСПОЛОЖЕНИЕ"));
            widgets::kv(ui, tr("Группа"), ib.folder.trim_matches('/'), 110.0);
            widgets::kv(ui, tr("Путь"), &ib.location(), 110.0);
            widgets::kv(ui, tr("Клиент"), &ib.app, 110.0);
            if !ib.params.is_empty() {
                widgets::kv(ui, tr("Параметры"), &ib.params, 110.0);
            }

            ui.add_space(12.0);
            kit::section(ui, tr("ПЛАТФОРМА"));
            let auto = onec_core::pick_platform(&self.bases.platforms, &ib.version).map(|p| p.version_text());
            let chosen = self.cfg.base_platform.get(name).cloned();
            let text = match (&chosen, &auto) {
                (Some(v), _) => v.clone(),
                (None, Some(a)) => trf("Авто: {}", &[&a]),
                (None, None) => bases::platform_label(&self.bases.platforms, &ib.version),
            };
            egui::ComboBox::from_id_salt("base-platform").selected_text(text).width(260.0).show_ui(ui, |ui| {
                if ui.selectable_label(chosen.is_none(), trf("Авто по маске «{}»", &[&if ib.version.is_empty() { tr("любая") } else { &ib.version }])).clicked() {
                    self.cfg.base_platform.remove(name);
                }
                for p in &self.bases.platforms {
                    let v = p.version_text();
                    let tag = if p.has_client() { "" } else { tr(" (без клиента)") };
                    if ui.selectable_label(chosen.as_deref() == Some(v.as_str()), format!("{v}{tag}")).clicked() {
                        self.cfg.base_platform.insert(name.to_string(), v);
                    }
                }
            });
            let launch = &self.cfg.launch;
            let look = match launch.look.as_str() {
                "light" => tr("светлый вид"),
                "original" => tr("вид 1С как есть"),
                _ => tr("тёмный вид"),
            };
            widgets::note(ui, &trf("{} · {}{} — меняется в «Настройках»", &[&if launch.kiosk { tr("Такси, киоск") } else { tr("обычное окно") }, &look, &if launch.user.is_empty() { String::new() } else { trf(" · пользователь {}", &[&launch.user]) }]));

            if let Some(dir) = ib.connect.get("File").cloned() {
                ui.add_space(12.0);
                kit::section(ui, tr("ФАЙЛ БАЗЫ"));
                if self.bases.facts.as_ref().is_none_or(|(n, _)| n != name) {
                    self.bases.facts = Some((name.to_string(), onec_core::file_facts(std::path::Path::new(&dir))));
                }
                let f = self.bases.facts.as_ref().map(|(_, f)| f.clone()).unwrap_or_default();
                if f.exists {
                    widgets::kv(ui, tr("Размер"), &bases::size_text(f.size), 110.0);
                    widgets::kv(ui, tr("Изменена"), &bases::date_text(f.modified), 110.0);
                    widgets::kv(ui, tr("Формат"), &f.format, 110.0);
                } else {
                    widgets::note(ui, tr("Файла 1Cv8.1CD нет в каталоге базы."));
                }

                ui.add_space(12.0);
                kit::section(ui, tr("КОНФИГУРАЦИЯ"));
                let running = self.bases.info_task.as_ref().is_some_and(|(n, _)| n == name);
                if running {
                    let (fr, stop) = {
                        let t = &self.bases.info_task.as_ref().unwrap().1;
                        (t.fraction(), false)
                    };
                    let _ = fr;
                    if widgets::progress_line(ui, widgets::id("info-progress"), tr("Выгрузка конфигурации (ibcmd)"), "", None) || stop {
                        self.bases.info_task = None;
                    }
                } else {
                    match self.bases.info.get(name) {
                        Some(Ok(s)) => {
                            widgets::kv(ui, tr("Имя"), &s.name, 110.0);
                            widgets::kv(ui, tr("Синоним"), &s.synonym, 110.0);
                            widgets::kv(ui, tr("Версия"), &s.version, 110.0);
                            widgets::kv(ui, tr("Поставщик"), &s.vendor, 110.0);
                            widgets::kv(ui, tr("Совместимость"), &s.compatibility, 110.0);
                            let objects: usize = s.counts.values().sum();
                            widgets::kv(ui, tr("Объектов"), &objects.to_string(), 110.0);
                            if !s.extensions.is_empty() {
                                widgets::kv(ui, tr("Расширения"), &s.extensions.join(", "), 110.0);
                            }
                        }
                        Some(Err(e)) => widgets::note(ui, e),
                        None => widgets::note(ui, tr("Имя, версия и состав конфигурации: выгрузка через ibcmd (база только читается; результат кэшируется).")),
                    }
                    let can = f.exists && platform.as_ref().is_some_and(|p| p.has_ibcmd());
                    if kit::btn(tr("Прочитать сведения")).icon(icons::INFO).ghost().enabled(can && !self.bases.busy()).show(ui).clicked()
                        && let Some(p) = platform.clone() {
                            let ib2 = ib.clone();
                            let t = Task::spawn(tr("сведения о конфигурации"), repainter(ctx), move |_| {
                                onec_core::inspect_file_base(&p, &ib2, &onec_core::cache_dir())
                            });
                            self.bases.info_task = Some((name.to_string(), t));
                        }
                }
            }
        });
        let _ = Section::Bases;
    }

    fn new_base_form(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let l = self.reader.look.clone();
        let names: Vec<String> = self.bases.list.iter().map(|b| b.name.clone()).collect();
        let platform = onec_core::pick_platform(&self.bases.platforms, "").cloned();
        let busy = self.bases.create_task.is_some();
        let mut close = false;
        let mut submit = false;
        let form = self.bases.form.as_mut().unwrap();
        egui::ScrollArea::vertical().id_salt("new-base").auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new(tr("Новая база")).font(kit::medium(T_TITLE)).color(l.text));
            widgets::note(ui, tr("База добавляется в список 1С (ibases.v8i); прежний список сохраняется как ibases.v8i.bak."));
            ui.add_space(10.0);
            kit::segmented(ui, widgets::id("new-kind"), &mut form.kind, &[(Kind::File, tr("Файловая")), (Kind::Server, tr("Серверная")), (Kind::Web, tr("Веб"))]);
            ui.add_space(10.0);
            ui.label(egui::RichText::new(tr("Имя в списке")).font(kit::sans(T_META)).color(l.text3));
            ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(f32::INFINITY).font(kit::sans(T_SMALL)));
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tr("Группа (необязательно)")).font(kit::sans(T_META)).color(l.text3));
            ui.add(egui::TextEdit::singleline(&mut form.folder).hint_text(tr("например, Склад")).desired_width(f32::INFINITY).font(kit::sans(T_SMALL)));
            ui.add_space(6.0);
            match form.kind {
                Kind::File => {
                    widgets::path_field(ui, tr("Каталог базы"), &mut form.path, Pick::Folder, "/home/…/bases/new");
                    kit::toggle_row(ui, tr("Создать пустую базу в этом каталоге"), Some(tr("1cv8 CREATEINFOBASE: новая база без конфигурации")), &mut form.create);
                }
                Kind::Server => {
                    ui.label(egui::RichText::new(tr("Сервер")).font(kit::sans(T_META)).color(l.text3));
                    ui.add(egui::TextEdit::singleline(&mut form.server).hint_text("srv01:1541").desired_width(f32::INFINITY));
                    ui.label(egui::RichText::new(tr("Имя базы на сервере")).font(kit::sans(T_META)).color(l.text3));
                    ui.add(egui::TextEdit::singleline(&mut form.reference).desired_width(f32::INFINITY));
                }
                Kind::Web => {
                    ui.label(egui::RichText::new(tr("Адрес")).font(kit::sans(T_META)).color(l.text3));
                    ui.add(egui::TextEdit::singleline(&mut form.url).hint_text("https://server/base").desired_width(f32::INFINITY));
                }
            }
            ui.add_space(6.0);
            ui.label(egui::RichText::new(tr("Версия платформы (маска, необязательно)")).font(kit::sans(T_META)).color(l.text3));
            ui.add(egui::TextEdit::singleline(&mut form.version).hint_text("8.3").desired_width(160.0));
            ui.add_space(12.0);
            if let Some(e) = &self.bases.form_error {
                ui.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
                ui.add_space(6.0);
            }
            if busy {
                widgets::progress_line(ui, widgets::id("create-progress"), tr("Создание базы"), "", None);
            } else {
                ui.horizontal(|ui| {
                    if kit::btn(if form.create { tr("Создать и добавить") } else { tr("Добавить") }).icon(icons::PLUS).solid().show(ui).clicked() {
                        submit = true;
                    }
                    if kit::btn(tr("Отмена")).ghost().show(ui).clicked() {
                        close = true;
                    }
                });
            }
        });
        if close {
            self.bases.form = None;
            return;
        }
        if !submit {
            return;
        }
        let form = self.bases.form.clone().unwrap();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        let connect = match form.connect(&refs) {
            Ok(c) => c,
            Err(e) => {
                self.bases.form_error = Some(e);
                return;
            }
        };
        self.bases.form_error = None;
        let path = self.bases.path.clone();
        let create = form.kind == Kind::File && form.create;
        if create && platform.is_none() {
            self.bases.form_error = Some(tr("нет платформы 1С, чтобы создать базу").into());
            return;
        }
        self.bases.create_task = Some(Task::spawn(tr("новая база"), repainter(ctx), move |_| {
            if create {
                std::fs::create_dir_all(form.path.trim()).map_err(|e| format!("{}: {e}", form.path.trim()))?;
                onec_core::create_file_infobase(platform.as_ref().unwrap(), form.path.trim())?;
            }
            onec_core::add_infobase(&path, form.name.trim(), &connect, &form.folder_value())?;
            if !form.version.trim().is_empty() {
                onec_core::save_infobase(&path, form.name.trim(), &[("Version", form.version.trim())], false)?;
            }
            Ok(form.name.trim().to_string())
        }));
        let _ = UiBuilder::new();
    }

    /// «Проверка запуска»: the reasons of the last failed start, the checks of the base, a fix button
    /// for each one the launcher can make, the log of the start.
    fn start_check(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, name: &str, ib: &Infobase) {
        let l = self.reader.look.clone();
        let failure = self.bases.failures.get(name).cloned();
        let checks = self.bases.check(&self.cfg, name);
        if failure.is_none() && checks.is_empty() {
            return;
        }
        ui.add_space(12.0);
        kit::section(ui, tr("ПРОВЕРКА ЗАПУСКА"));
        let mut all: Vec<Finding> = failure.as_ref().map(|f| f.findings.clone()).unwrap_or_default();
        let more: Vec<Finding> = checks.into_iter().filter(|c| !all.iter().any(|a| a.code == c.code)).collect();
        all.extend(more);
        let mut apply = None;
        for (i, f) in all.iter().enumerate() {
            let color = if f.severity == Severity::Error { l.bad } else { l.warn };
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(icons::TRIANGLE_ALERT.to_string()).font(kit::sans(T_SMALL)).color(color));
                ui.label(egui::RichText::new(tr_finding(&f.title)).font(kit::medium(T_SMALL)).color(l.text));
            });
            widgets::note(ui, &f.detail);
            ui.horizontal_wrapped(|ui| {
                let shown = f.fixes.iter().filter(|fix| !matches!(fix, Fix::InstallPackages(p) if onec_core::diagnose::install_command(p).is_none()));
                for (n, fix) in shown.enumerate() {
                    let label = fix_label(fix);
                    let b = kit::btn(&label).icon(if n == 0 { icons::WAND_SPARKLES } else { icons::CHEVRON_RIGHT }).small();
                    if (if n == 0 { b.solid() } else { b.ghost() }).show(ui).clicked() {
                        apply = Some(fix.clone());
                    }
                }
            });
            let _ = i;
            ui.add_space(4.0);
        }
        ui.horizontal_wrapped(|ui| {
            if kit::btn(tr("Проверить снова")).icon(icons::ACTIVITY).small().ghost().show(ui).clicked() {
                self.bases.checks.remove(name);
                self.bases.platforms = onec_core::find_platforms(&self.cfg.platform_roots());
            }
            if let Some(f) = &failure {
                if kit::btn(tr("Копировать журнал")).icon(icons::COPY).small().ghost().tip(tr("Что 1С вывела при запуске: для поддержки или поиска")).show(ui).clicked() {
                    let code = f.code.map(|c| c.to_string()).unwrap_or_else(|| tr("сигнал").into());
                    ctx.copy_text(format!("{name} · {}: {code}\n{}", tr("код завершения"), f.log));
                    self.toast_ok(ctx, tr("Журнал скопирован"), name.to_string());
                }
                if kit::btn(tr("Скрыть")).small().ghost().show(ui).clicked() {
                    self.bases.failures.remove(name);
                }
            }
        });
        if let Some(f) = &failure
            && !f.log.trim().is_empty() {
                egui::CollapsingHeader::new(tr("Журнал запуска")).id_salt(("start-log", name)).show(ui, |ui| {
                    let tail: String = f.log.lines().rev().take(40).collect::<Vec<_>>().into_iter().rev().collect::<Vec<_>>().join("\n");
                    ui.label(egui::RichText::new(tail).font(egui::FontId::monospace(11.0)).color(l.text2));
                });
            }
        if let Some(fix) = apply {
            self.apply_fix(ctx, name, ib, fix);
        }
    }

    fn apply_fix(&mut self, ctx: &egui::Context, name: &str, ib: &Infobase, fix: Fix) {
        match fix {
            Fix::UsePlatform(v) => {
                self.cfg.base_platform.insert(name.to_string(), v.clone());
                self.toast_ok(ctx, tr("Платформа выбрана"), format!("{name} · {v}"));
            }
            Fix::ClearVersionMask => {
                let mut e = EditBase::of(ib);
                e.version.clear();
                let names: Vec<String> = self.bases.list.iter().map(|b| b.name.clone()).collect();
                let refs: Vec<&str> = names.iter().map(String::as_str).collect();
                match e.edit(&refs).and_then(|x| onec_core::edit_infobase(&self.bases.path, name, &x)) {
                    Ok(()) => {
                        self.bases.reload();
                        self.toast_ok(ctx, tr("Маска версии убрана"), name.to_string());
                    }
                    Err(e) => self.toast_bad(ctx, tr("Не сохранено"), e),
                }
            }
            Fix::EditBase => {
                self.bases.edit = Some(EditBase::of(ib));
                self.bases.edit_error = None;
            }
            Fix::LookOriginal => {
                self.cfg.launch.look = "original".into();
                self.toast_ok(ctx, tr("Тёмный вид 1С выключен"), tr("Вернуть — в «Настройках»").to_string());
            }
            Fix::InstallPlatform(mask) => {
                let want = onec_core::diagnose::platform_product(&mask);
                let major: String = mask.split('.').take(2).collect::<Vec<_>>().join(".");
                let nick = self
                    .releases
                    .products
                    .iter()
                    .find(|p| p.nick == want)
                    .or_else(|| self.releases.products.iter().find(|p| p.nick.starts_with("Platform8") && (major.is_empty() || p.name.contains(&major))))
                    .map(|p| p.nick.clone())
                    .unwrap_or_else(|| want.to_string());
                self.cfg.section = crate::config::Section::Releases;
                let path = crate::sec_releases::tree_path(&self.releases.products, &nick);
                self.releases.tree_open.extend(path);
                self.open_product(ctx, &nick, false);
                if mask.split('.').count() == 4 {
                    self.open_version(ctx, &mask, false);
                }
                self.toast_ok(ctx, tr("Выберите версию и нажмите «Скачать и установить»"), if mask.is_empty() { nick } else { format!("{nick} · {mask}") });
            }
            Fix::InstallPackages(pkgs) => {
                if let Some(cmd) = onec_core::diagnose::install_command(&pkgs) {
                    match onec_core::command(&cmd).and_then(|mut c| c.spawn().map_err(|e| e.to_string())) {
                        Ok(_) => self.toast_ok(ctx, tr("Установка библиотек: система спросит пароль в своём окне"), pkgs.join(" ")),
                        Err(e) => self.toast_bad(ctx, tr("Установка не запустилась"), e),
                    }
                }
            }
            Fix::UseBundledLibs => {
                self.cfg.launch.bundled_libs = true;
                self.toast_ok(ctx, tr("Встроенные библиотеки включены"), tr("Запустите базу ещё раз").to_string());
            }
            Fix::CopyCommand(c) => {
                ctx.copy_text(c.clone());
                self.toast_ok(ctx, tr("Команда скопирована"), c);
            }
            Fix::OpenFolder(d) => widgets::open_path(&d),
        }
        self.bases.checks.remove(name);
        self.bases.failures.remove(name);
    }

    fn edit_base_form(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        let l = self.reader.look.clone();
        let names: Vec<String> = self.bases.list.iter().map(|b| b.name.clone()).collect();
        let mut close = false;
        let mut submit = false;
        let form = self.bases.edit.as_mut().unwrap();
        egui::ScrollArea::vertical().id_salt("edit-base").auto_shrink([false, false]).show(ui, |ui| {
            ui.label(egui::RichText::new(tr("Свойства базы")).font(kit::medium(T_TITLE)).color(l.text));
            widgets::note(ui, tr("Меняется только список 1С (ibases.v8i; прежний сохраняется как ibases.v8i.bak). Сама база и пароль в строке соединения не трогаются."));
            ui.add_space(10.0);
            let label = |ui: &mut egui::Ui, t: &str| {
                ui.label(egui::RichText::new(t).font(kit::sans(T_META)).color(l.text3));
            };
            label(ui, tr("Имя в списке"));
            ui.add(egui::TextEdit::singleline(&mut form.name).desired_width(f32::INFINITY).font(kit::sans(T_SMALL)));
            ui.add_space(6.0);
            label(ui, tr("Группа (необязательно)"));
            ui.add(egui::TextEdit::singleline(&mut form.folder).hint_text(tr("например, Склад")).desired_width(f32::INFINITY).font(kit::sans(T_SMALL)));
            ui.add_space(6.0);
            kit::segmented(ui, widgets::id("edit-kind"), &mut form.kind, &[(Kind::File, tr("Файловая")), (Kind::Server, tr("Серверная")), (Kind::Web, tr("Веб"))]);
            ui.add_space(6.0);
            match form.kind {
                Kind::File => {
                    widgets::path_field(ui, tr("Каталог базы"), &mut form.path, Pick::Folder, "/home/…/bases/base");
                }
                Kind::Server => {
                    label(ui, tr("Сервер"));
                    ui.add(egui::TextEdit::singleline(&mut form.server).hint_text("srv01:1541").desired_width(f32::INFINITY));
                    label(ui, tr("Имя базы на сервере"));
                    ui.add(egui::TextEdit::singleline(&mut form.reference).desired_width(f32::INFINITY));
                }
                Kind::Web => {
                    label(ui, tr("Адрес"));
                    ui.add(egui::TextEdit::singleline(&mut form.url).hint_text("https://server/base").desired_width(f32::INFINITY));
                }
            };
            ui.add_space(6.0);
            label(ui, tr("Версия платформы (маска, необязательно)"));
            ui.add(egui::TextEdit::singleline(&mut form.version).hint_text("8.3").desired_width(160.0));
            ui.add_space(6.0);
            label(ui, tr("Клиент"));
            let shown = bases::APPS.iter().find(|(k, _)| *k == form.app).map(|(_, v)| tr_app(v)).unwrap_or(form.app.as_str()).to_string();
            egui::ComboBox::from_id_salt("edit-app").selected_text(shown).width(200.0).show_ui(ui, |ui| {
                for (k, v) in bases::APPS {
                    if ui.selectable_label(form.app == k, tr_app(v)).clicked() {
                        form.app = k.into();
                    }
                }
            });
            ui.add_space(6.0);
            label(ui, tr("Параметры запуска (необязательно)"));
            ui.add(egui::TextEdit::singleline(&mut form.params).hint_text("/L ru /DisableStartupMessages").desired_width(f32::INFINITY).font(kit::sans(T_SMALL)));
            ui.add_space(12.0);
            if let Some(e) = &self.bases.edit_error {
                ui.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
                ui.add_space(6.0);
            }
            ui.horizontal(|ui| {
                if kit::btn(tr("Сохранить")).icon(icons::SAVE).solid().show(ui).clicked() {
                    submit = true;
                }
                if kit::btn(tr("Отмена")).ghost().show(ui).clicked() {
                    close = true;
                }
            });
        });
        if close {
            self.bases.edit = None;
            return;
        }
        if !submit {
            return;
        }
        let form = self.bases.edit.clone().unwrap();
        let refs: Vec<&str> = names.iter().map(String::as_str).collect();
        match form.edit(&refs).and_then(|e| onec_core::edit_infobase(&self.bases.path, &form.original, &e).map(|_| e)) {
            Ok(e) => {
                if e.name != form.original {
                    for m in [&mut self.cfg.base_platform, &mut self.cfg.base_workspace] {
                        if let Some(v) = m.remove(&form.original) {
                            m.insert(e.name.clone(), v);
                        }
                    }
                    if let Some(f) = self.bases.failures.remove(&form.original) {
                        self.bases.failures.insert(e.name.clone(), f);
                    }
                }
                self.bases.edit = None;
                self.bases.reload();
                self.bases.selected = Some(e.name.clone());
                self.toast_ok(ctx, tr("Свойства сохранены"), e.name);
            }
            Err(e) => self.bases.edit_error = Some(e),
        }
    }
}

/// The title of a finding in the window's language (the core gives the Russian one).
fn tr_finding(t: &str) -> &'static str {
    const T: [&str; 17] = [
        "Платформа 1С не найдена", "Нет платформы для этой базы", "Маска версии в списке баз", "В платформе нет клиента", "Нет тонкого клиента",
        "Нет каталога базы", "В каталоге нет файла базы", "Файл базы только для чтения", "Непонятно, где база", "Не хватает библиотеки",
        "Нет графического экрана", "Нет лицензии 1С", "База занята", "База новее платформы", "Нет прав", "1С упала", "1С завершилась сразу",
    ];
    match T.iter().find(|x| **x == t) {
        Some(x) => tr(x),
        None => "?",
    }
}

fn tr_app(v: &str) -> &'static str {
    match v {
        "Авто" => tr("Авто"),
        "Тонкий клиент" => tr("Тонкий клиент"),
        "Толстый клиент" => tr("Толстый клиент"),
        "Веб-клиент" => tr("Веб-клиент"),
        _ => "?",
    }
}

fn fix_label(f: &Fix) -> String {
    match f {
        Fix::UsePlatform(v) => trf("Запускать платформой {}", &[v]),
        Fix::ClearVersionMask => tr("Убрать маску версии").into(),
        Fix::EditBase => tr("Изменить свойства базы").into(),
        Fix::LookOriginal => tr("Запускать без тёмного вида").into(),
        Fix::CopyCommand(_) => tr("Копировать команду установки").into(),
        Fix::InstallPlatform(m) if m.is_empty() => tr("Установить платформу").into(),
        Fix::InstallPlatform(m) => trf("Установить платформу {}", &[m]),
        Fix::InstallPackages(_) => tr("Установить библиотеки").into(),
        Fix::UseBundledLibs => tr("Использовать встроенные библиотеки").into(),
        Fix::OpenFolder(_) => tr("Открыть каталог").into(),
    }
}
