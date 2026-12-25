//! ED-6: new objects of a project and objects borrowed into an extension, from the editor's tree
//! («＋» over it, Ctrl+Shift+N). The work is the converter's (`onec_convert::api::objects`): the object
//! is written from its EDT template, in the project's own format, and registered in the configuration.

use crate::app::Studio;
use crate::widgets::{self, id, Row};
use crate::workspace::{Kind, Module, Project};
use eframe::egui::{self, Key, Modifiers};
use onec_convert::api::objects::{self as objs, Obj, KINDS};
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::theme::{T_META, T_SMALL};
use onec_reader_ui::{icons, kit};
use std::path::{Path, PathBuf};

/// The dialog «Новый объект» / «Заимствовать из конфигурации».
pub struct ObjDlg {
    pub project: PathBuf,
    pub project_name: String,
    pub ext: bool,
    /// The extension's name prefix (`Р_`), empty when none.
    pub prefix: String,
    /// 0 «Создать», 1 «Заимствовать».
    pub tab: u8,
    /// The kind: an index of `KINDS`.
    pub kind: usize,
    pub name: String,
    pub synonym: String,
    /// The synonym follows the name until it is typed in.
    pub synonym_auto: bool,
    /// The objects of the project.
    pub existing: Vec<Obj>,
    /// The configurations of the workspace to borrow from: title, root.
    pub bases: Vec<(String, PathBuf)>,
    pub base: Option<usize>,
    pub base_objs: Vec<Obj>,
    pub filter: String,
    /// The chosen object of the base (an index of `base_objs`).
    pub pick: Option<usize>,
    pub error: Option<String>,
    pub focus: bool,
}

/// The singular name of a kind, in the window's language.
pub fn kind_name(class: &str) -> &'static str {
    match class {
        "CommonModule" => tr("Общий модуль"),
        "Constant" => tr("Константа"),
        "Catalog" => tr("Справочник"),
        "Document" => tr("Документ"),
        "Enum" => tr("Перечисление"),
        "Report" => tr("Отчёт"),
        "DataProcessor" => tr("Обработка"),
        "InformationRegister" => tr("Регистр сведений"),
        "AccumulationRegister" => tr("Регистр накопления"),
        _ => tr("Объект"),
    }
}

/// What is wrong with a new name (None: it can be created), and a softer hint (the prefix).
pub fn name_problem(name: &str, class: &str, existing: &[Obj]) -> Option<&'static str> {
    let name = name.trim();
    if name.is_empty() {
        return Some(tr("Введите имя"));
    }
    if !objs::valid_name(name) {
        return Some(tr("Имя — буквы, цифры и «_», не с цифры"));
    }
    if existing.iter().any(|o| o.class == class && o.name.to_lowercase() == name.to_lowercase()) {
        return Some(tr("Объект с таким именем уже есть"));
    }
    None
}

/// The configurations an extension can borrow from: the workspace's, the one named as its base first.
pub fn bases_for(projects: &[Project], ext: &Project) -> Vec<(String, PathBuf)> {
    let mut v: Vec<(String, PathBuf)> = projects.iter().filter(|p| p.kind == Kind::Configuration).map(|p| (p.name.clone(), p.root.clone())).collect();
    if let Some(b) = &ext.base {
        if let Some(i) = v.iter().position(|(n, r)| n == b || r.file_name().is_some_and(|f| f.to_string_lossy() == *b)) {
            let x = v.remove(i);
            v.insert(0, x);
        }
    }
    v
}

/// The base's objects of the kinds that can be borrowed, filtered; with «already in the extension».
pub fn offers<'a>(base: &'a [Obj], ext: &[Obj], filter: &str) -> Vec<(usize, &'a Obj, bool)> {
    let f = filter.trim().to_lowercase();
    base.iter()
        .enumerate()
        .filter(|(_, o)| objs::kind(&o.class).is_some())
        .filter(|(_, o)| f.is_empty() || o.name.to_lowercase().contains(&f) || kind_name(&o.class).to_lowercase().contains(&f))
        .map(|(i, o)| (i, o, ext.iter().any(|e| e.class == o.class && e.name == o.name)))
        .collect()
}

impl Studio {
    /// Opens the dialog for the project of the open tab or the tree (`adopt`: on «Заимствовать»).
    pub(crate) fn objects_open(&mut self, ctx: &egui::Context, adopt: bool) {
        let Some(pi) = self.editor.current_project() else {
            self.toast_info(ctx, tr("Выберите проект"), tr("Объект добавляется в проект, выбранный в дереве"));
            return;
        };
        let p = self.editor.projects[pi].clone();
        if matches!(p.kind, Kind::Processor | Kind::Report) {
            self.toast_info(ctx, tr("Во внешнюю обработку объекты не добавляются"), tr("Новые объекты — в конфигурации или расширении"));
            return;
        }
        let existing = match objs::objects(&p.root) {
            Ok(v) => v,
            Err(e) => {
                self.toast_bad(ctx, tr("Состав проекта не прочитан"), format!("{e:#}"));
                return;
            }
        };
        let ext = p.kind == Kind::Extension;
        let prefix = if ext { objs::name_prefix(&p.root).unwrap_or_default() } else { String::new() };
        let bases = if ext { bases_for(&self.editor.projects, &p) } else { vec![] };
        let mut d = ObjDlg {
            project: p.root.clone(),
            project_name: p.name.clone(),
            ext,
            prefix: prefix.clone(),
            tab: if adopt && ext { 1 } else { 0 },
            kind: 2,
            name: prefix,
            synonym: String::new(),
            synonym_auto: true,
            existing,
            bases,
            base: None,
            base_objs: vec![],
            filter: String::new(),
            pick: None,
            error: None,
            focus: true,
        };
        if !d.bases.is_empty() {
            choose_base(&mut d, 0);
        }
        self.editor.objects = Some(d);
    }

    pub(crate) fn objects_keys(&mut self, ctx: &egui::Context) {
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::N)) && self.editor.objects.is_none() {
            self.objects_open(ctx, false);
        }
    }

    pub(crate) fn objects_window(&mut self, ctx: &egui::Context) {
        if self.editor.objects.is_none() {
            return;
        }
        let l = self.reader.look.clone();
        let d = self.editor.objects.as_mut().unwrap();
        let mut close = false;
        let mut go = false;
        egui::Modal::new(id("objects-dlg")).show(ctx, |ui| {
            ui.set_width(600.0);
            ui.horizontal(|ui| {
                widgets::title(ui, if d.tab == 0 { tr("Новый объект") } else { tr("Заимствовать из конфигурации") });
                kit::chip(ui, &d.project_name, l.text2);
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if kit::btn(tr("Создать")).ghost().small().on(d.tab == 0).show(ui).clicked() {
                    d.tab = 0;
                    d.error = None;
                }
                let adopt = kit::btn(tr("Заимствовать")).ghost().small().on(d.tab == 1).enabled(d.ext);
                let adopt = if d.ext { adopt } else { adopt.tip(tr("Заимствуют только в расширение")) };
                if adopt.show(ui).clicked() {
                    d.tab = 1;
                    d.error = None;
                }
            });
            ui.add_space(8.0);
            if d.tab == 0 {
                create_tab(ui, &l, d);
            } else {
                adopt_tab(ui, &l, d);
            }
            if let Some(e) = &d.error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
            }
            ui.add_space(12.0);
            ui.horizontal(|ui| {
                let (label, can) = if d.tab == 0 {
                    (tr("Создать"), name_problem(&d.name, KINDS[d.kind].class, &d.existing).is_none())
                } else {
                    let can = d.pick.and_then(|i| d.base_objs.get(i)).is_some_and(|o| !d.existing.iter().any(|e| e.class == o.class && e.name == o.name));
                    (tr("Заимствовать"), can)
                };
                let enter = ui.input(|i| i.key_pressed(Key::Enter));
                if kit::btn(label).icon(icons::CHECK).solid().enabled(can).show(ui).clicked() || (enter && can) {
                    go = true;
                }
                if kit::btn(tr("Отмена")).ghost().show(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                    close = true;
                }
            });
        });
        if close {
            self.editor.objects = None;
            return;
        }
        if !go {
            return;
        }
        let d = self.editor.objects.as_mut().unwrap();
        let res = if d.tab == 0 {
            let k = &KINDS[d.kind];
            objs::create(&d.project, k.class, d.name.trim(), d.synonym.trim()).map(|m| (m, k.class.to_string(), d.name.trim().to_string()))
        } else {
            let Some(o) = d.pick.and_then(|i| d.base_objs.get(i)).cloned() else { return };
            let Some(base) = d.base.and_then(|i| d.bases.get(i)).map(|b| b.1.clone()) else { return };
            objs::adopt(&d.project, &base, &o.class, &o.name).map(|m| (m, o.class.clone(), o.name.clone()))
        };
        match res {
            Err(e) => d.error = Some(format!("{e:#}")),
            Ok((made, class, name)) => {
                let root = d.project.clone();
                let adopted = d.tab == 1;
                self.editor.objects = None;
                self.objects_made(ctx, &root, &class, &name, &made.module, adopted);
            }
        }
    }

    /// After a new object: the tree read again, its branch open, its module on a tab.
    fn objects_made(&mut self, ctx: &egui::Context, root: &Path, class: &str, name: &str, module: &Path, adopted: bool) {
        self.editor.rescan();
        let title = format!("{} {name}", kind_name(class));
        let Some(pi) = self.editor.projects.iter().position(|p| p.root == root) else { return };
        let folder = objs::kind(class).map(|k| k.folder).unwrap_or("");
        self.editor.open_branch(pi, folder, name);
        self.editor.selected = Some(pi);
        if let Some(m) = Module::of(&self.editor.projects[pi], module.to_path_buf()) {
            if let Err(e) = self.editor.open_module(pi, &m) {
                self.toast_bad(ctx, tr("Модуль не открылся"), e);
            }
        }
        if self.editor.git.project.as_deref() == Some(root) {
            self.editor.git.load(root);
        }
        let head = if adopted { tr("Заимствован") } else { tr("Создан") };
        self.toast_ok(ctx, head, title);
    }
}

fn choose_base(d: &mut ObjDlg, i: usize) {
    d.base = Some(i);
    d.pick = None;
    d.base_objs = match objs::objects(&d.bases[i].1) {
        Ok(v) => {
            d.error = None;
            v.into_iter().filter(|o| !o.adopted).collect()
        }
        Err(e) => {
            d.error = Some(format!("{e:#}"));
            vec![]
        }
    };
}

fn create_tab(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, d: &mut ObjDlg) {
    ui.label(egui::RichText::new(tr("ВИД")).font(kit::sans(T_META)).color(l.text3));
    ui.add_space(2.0);
    egui::Grid::new("objects-kinds").num_columns(3).spacing([6.0, 6.0]).show(ui, |ui| {
        for (i, k) in KINDS.iter().enumerate() {
            let label = kind_name(k.class);
            if kit::btn(label).ghost().small().on(d.kind == i).show(ui).clicked() {
                d.kind = i;
                d.error = None;
            }
            if i % 3 == 2 {
                ui.end_row();
            }
        }
    });
    ui.add_space(10.0);
    ui.label(egui::RichText::new(tr("ИМЯ")).font(kit::sans(T_META)).color(l.text3));
    let r = ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(ui.available_width()).hint_text(tr("Например, Склады")));
    if d.focus {
        r.request_focus();
        d.focus = false;
    }
    if r.changed() {
        d.error = None;
        if d.synonym_auto {
            d.synonym = objs::synonym_of(d.name.trim());
        }
    }
    let class = KINDS[d.kind].class;
    match name_problem(&d.name, class, &d.existing) {
        Some(p) if !d.name.trim().is_empty() && d.name.trim() != d.prefix => {
            ui.label(egui::RichText::new(p).font(kit::sans(T_SMALL)).color(l.bad));
        }
        None if d.ext && !d.prefix.is_empty() && !d.name.trim().starts_with(&d.prefix) => {
            ui.label(egui::RichText::new(trf("Имена объектов расширения обычно начинаются с «{}»", &[&d.prefix])).font(kit::sans(T_SMALL)).color(l.warn));
        }
        None => {
            let where_ = if d.ext { tr("в расширение") } else { tr("в конфигурацию") };
            ui.label(egui::RichText::new(trf("{} «{}» — {}, с пустым модулем", &[&kind_name(class), &d.name.trim(), &where_])).font(kit::sans(T_SMALL)).color(l.text3));
        }
        _ => {}
    }
    ui.add_space(8.0);
    ui.label(egui::RichText::new(tr("СИНОНИМ")).font(kit::sans(T_META)).color(l.text3));
    let r = ui.add(egui::TextEdit::singleline(&mut d.synonym).desired_width(ui.available_width()).hint_text(tr("Как объект называется в интерфейсе")));
    if r.changed() {
        d.synonym_auto = d.synonym.trim().is_empty();
    }
}

fn adopt_tab(ui: &mut egui::Ui, l: &onec_reader_ui::theme::Look, d: &mut ObjDlg) {
    if d.bases.is_empty() {
        widgets::note(ui, tr("В рабочей области нет конфигурации: положите рядом её выгрузку XML или проект EDT"));
        return;
    }
    ui.horizontal(|ui| {
        ui.label(egui::RichText::new(tr("Конфигурация")).font(kit::sans(T_SMALL)).color(l.text3));
        let shown = d.base.and_then(|i| d.bases.get(i)).map(|b| b.0.clone()).unwrap_or_default();
        let mut chosen = None;
        egui::ComboBox::from_id_salt("objects-base").selected_text(shown).width(320.0).show_ui(ui, |ui| {
            for (i, b) in d.bases.iter().enumerate() {
                if ui.selectable_label(d.base == Some(i), &b.0).clicked() {
                    chosen = Some(i);
                }
            }
        });
        if let Some(i) = chosen {
            choose_base(d, i);
        }
    });
    ui.add_space(6.0);
    let w = ui.available_width();
    kit::search(ui, id("objects-filter"), &mut d.filter, tr("Имя объекта или вид"), w);
    ui.add_space(6.0);
    let list = offers(&d.base_objs, &d.existing, &d.filter);
    let mut pick = None;
    // a list of one height: the dialog does not jump while the filter is typed
    egui::ScrollArea::vertical().id_salt("objects-list").min_scrolled_height(260.0).max_height(260.0).auto_shrink([false, false]).show(ui, |ui| {
        if list.is_empty() {
            widgets::note(ui, tr("Ничего не найдено"));
        }
        for (i, o, already) in &list {
            let r = Row {
                glyph: icons::LAYERS,
                title: &o.name,
                sub: "",
                right: if *already { tr("уже заимствован") } else { kind_name(&o.class) },
                right_color: Some(if *already { l.text3 } else { l.text2 }),
                selected: d.pick == Some(*i),
                dim: *already,
                indent: 0.0,
            }
            .show(ui, id(("objects-o", *i)));
            if r.clicked() && !*already {
                pick = Some(*i);
            }
        }
    });
    if pick.is_some() {
        d.pick = pick;
        d.error = None;
    }
    ui.add_space(4.0);
    ui.label(egui::RichText::new(tr("В расширение попадут: объект с его UUID в конфигурации, контролируемые свойства и пустой модуль")).font(kit::sans(T_SMALL)).color(l.text3));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::Format;

    fn obj(class: &str, name: &str, adopted: bool) -> Obj {
        Obj { class: class.into(), name: name.into(), adopted }
    }

    #[test]
    fn names_and_offers() {
        let have = vec![obj("Catalog", "Склады", false)];
        assert_eq!(name_problem(" ", "Catalog", &have), Some(tr("Введите имя")));
        assert_eq!(name_problem("1Склад", "Catalog", &have), Some(tr("Имя — буквы, цифры и «_», не с цифры")));
        assert_eq!(name_problem("склады", "Catalog", &have), Some(tr("Объект с таким именем уже есть")));
        assert_eq!(name_problem("Склады", "Document", &have), None);
        let base = vec![obj("Catalog", "Склады", false), obj("Catalog", "Кассы", false), obj("Role", "Админ", false)];
        let o = offers(&base, &have, "");
        assert_eq!(o.len(), 2, "roles are not offered");
        assert!(o[0].2 && !o[1].2, "Склады is already in the extension");
        assert_eq!(offers(&base, &have, "кас").len(), 1);
    }

    #[test]
    fn the_named_base_first() {
        let p = |name: &str, kind: Kind, base: Option<&str>| Project { name: name.into(), root: PathBuf::from(format!("/w/{name}")), kind, format: Format::Xml, base: base.map(Into::into), platform: None };
        let all = vec![p("Учёт", Kind::Configuration, None), p("Торговля", Kind::Configuration, None), p("Доработка", Kind::Extension, Some("Торговля"))];
        let b = bases_for(&all, &all[2]);
        assert_eq!(b.iter().map(|x| x.0.as_str()).collect::<Vec<_>>(), ["Торговля", "Учёт"]);
    }
}
