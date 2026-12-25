//! ED-7: «Загрузить в базу» from the editor. The built `.cf`/`.cfe` of the current project goes into a file
//! base of the list with the platform's `ibcmd` (onec_core::load_into_file_base), after a confirmation that
//! names the base and what changes there; a copy of `1Cv8.1CD` is made first unless the user unticks it.

use crate::app::Studio;
use crate::bases;
use crate::task::Task;
use crate::widgets::{self, id};
use crate::workspace::Kind;
use eframe::egui::{self, Key};
use onec_core::{Infobase, LoadReport, Platform, Target};
use onec_reader_ui::i18n::{tr, trf};
use onec_reader_ui::theme::T_SMALL;
use onec_reader_ui::{icons, kit};
use std::path::PathBuf;

/// The dialog «Загрузить в базу».
pub struct LoadDlg {
    /// The project (its name) and the built file.
    pub name: String,
    pub file: PathBuf,
    pub target: Target,
    /// The chosen base and platform (by name, by version text).
    pub base: Option<String>,
    pub platform: Option<String>,
    pub backup: bool,
    pub task: Option<Task<LoadReport>>,
    pub error: Option<String>,
    /// Open tabs of the project had unsaved changes when the dialog opened.
    pub unsaved: bool,
}

/// The bases a file can go into from here: file bases of the list.
pub fn file_bases(list: &[Infobase]) -> Vec<&Infobase> {
    list.iter().filter(|b| b.connect.contains_key("File")).collect()
}

/// The platform for a base: its mask among the platforms with ibcmd (the newest when the mask is empty).
pub fn platform_for<'a>(platforms: &'a [Platform], ib: &Infobase) -> Option<&'a Platform> {
    let with: Vec<Platform> = platforms.iter().filter(|p| p.has_ibcmd() && onec_core::ibcmd(p).is_ok()).cloned().collect();
    let v = onec_core::pick_platform(&with, &ib.version)?.version.clone();
    platforms.iter().find(|p| p.version == v)
}

/// What the load does to the base, in words.
pub fn change_text(target: &Target, name: &str) -> String {
    match target {
        Target::Config => trf("Конфигурация базы будет заменена конфигурацией «{}», затем база данных обновится.", &[&name]),
        Target::Extension(e) => trf("Расширение «{}» в базе будет заменено (если его нет — добавлено), затем база данных обновится.", &[&e]),
    }
}

/// `20261219-1500` from seconds since 1970 (UTC), for the name of the copy.
pub fn stamp(secs: u64) -> String {
    let t = bases::date_text(secs); // dd.mm.yyyy hh:mm
    let b = t.as_bytes();
    if b.len() < 16 {
        return secs.to_string();
    }
    format!("{}{}{}-{}{}", &t[6..10], &t[3..5], &t[0..2], &t[11..13], &t[14..16])
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn modified(p: &std::path::Path) -> u64 {
    std::fs::metadata(p)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

impl Studio {
    /// The button «Загрузить в базу…»: the dialog for a configuration or an extension.
    pub(crate) fn load_open(&mut self, ctx: &egui::Context) {
        let Some(i) = self.editor.current_project() else { return };
        let p = &self.editor.projects[i];
        let file = p.output(&PathBuf::from(self.editor.ws.trim()));
        let target = match p.kind {
            Kind::Configuration => Target::Config,
            Kind::Extension => Target::Extension(onec_core::config_name(&p.root).unwrap_or_else(|| p.name.clone())),
            Kind::Processor | Kind::Report => {
                self.toast_info(ctx, tr("В базу не загружается"), tr("Внешняя обработка или отчёт открывается в 1С: «Файл → Открыть»"));
                return;
            }
        };
        let name = p.name.clone();
        let root = p.root.clone();
        let unsaved = self.editor.tabs.items.iter().any(|d| d.dirty() && d.path.starts_with(&root));
        let list = file_bases(&self.bases.list);
        // the base selected in «Базы», else the first file base
        let base = self
            .bases
            .selected
            .as_ref()
            .filter(|s| list.iter().any(|b| &&b.name == s))
            .cloned()
            .or_else(|| list.first().map(|b| b.name.clone()));
        let platform = base
            .as_ref()
            .and_then(|n| list.iter().find(|b| &b.name == n))
            .and_then(|b| platform_for(&self.bases.platforms, b))
            .map(Platform::version_text);
        self.editor.load = Some(crate::sec_load::LoadDlg { name, file, target, base, platform, backup: true, task: None, error: None, unsaved });
    }

    pub(crate) fn load_window(&mut self, ctx: &egui::Context) {
        if self.editor.load.is_none() {
            return;
        }
        let l = self.reader.look.clone();
        // the work, when it ends
        let done = self.editor.load.as_mut().and_then(|d| d.task.as_mut()).and_then(|t| t.poll());
        if let Some(r) = done {
            let dlg = self.editor.load.as_mut().unwrap();
            dlg.task = None;
            match r {
                Ok(rep) => {
                    let base = dlg.base.clone().unwrap_or_default();
                    let text = match &rep.backup {
                        Some(b) => trf("Копия базы до загрузки: {}", &[&b.display()]),
                        None => tr("Копия базы не делалась").to_string(),
                    };
                    self.editor.load = None;
                    self.bases.info.remove(&base); // the facts of the base are old now
                    self.toast_ok(ctx, &trf("Загружено в «{}»", &[&base]), text);
                    return;
                }
                Err(e) => dlg.error = Some(e),
            }
        }

        let bases_list: Vec<Infobase> = file_bases(&self.bases.list).into_iter().cloned().collect();
        let servers = self.bases.list.len() - bases_list.len();
        let platforms: Vec<Platform> = self.bases.platforms.iter().filter(|p| p.has_ibcmd() && onec_core::ibcmd(p).is_ok()).cloned().collect();
        let dlg = self.editor.load.as_mut().unwrap();
        let running = dlg.task.is_some();
        let mut close = false;
        let mut go = false;
        egui::Modal::new(id("load-base")).show(ctx, |ui| {
            ui.set_width(520.0);
            widgets::title(ui, tr("Загрузить в базу"));
            ui.add_space(4.0);
            let size = std::fs::metadata(&dlg.file).map_or(0, |m| m.len());
            widgets::kv(ui, tr("Файл"), &dlg.file.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(), 120.0);
            widgets::kv(ui, tr("Собран"), &format!("{} UTC · {}", bases::date_text(modified(&dlg.file)), bases::size_text(size)), 120.0);
            ui.add_space(8.0);

            // the base
            ui.horizontal(|ui| {
                ui.add_sized([120.0, 22.0], egui::Label::new(egui::RichText::new(tr("База")).font(kit::sans(T_SMALL)).color(l.text3)));
                let shown = dlg.base.clone().unwrap_or_else(|| tr("нет файловых баз").to_string());
                ui.add_enabled_ui(!running, |ui| {
                    egui::ComboBox::from_id_salt("load-base-pick").selected_text(shown).width(360.0).show_ui(ui, |ui| {
                        for b in &bases_list {
                            if ui.selectable_label(dlg.base.as_deref() == Some(b.name.as_str()), &b.name).clicked() {
                                dlg.base = Some(b.name.clone());
                                dlg.platform = platform_for(&platforms, b).map(Platform::version_text);
                                dlg.error = None;
                            }
                        }
                    });
                });
            });
            let ib = dlg.base.as_ref().and_then(|n| bases_list.iter().find(|b| &b.name == n)).cloned();
            if let Some(ib) = &ib {
                let dir = ib.connect.get("File").cloned().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.add_space(128.0);
                    ui.label(egui::RichText::new(&dir).font(kit::mono(11.0)).color(l.text3));
                });
            }
            if servers > 0 {
                ui.horizontal(|ui| {
                    ui.add_space(128.0);
                    ui.label(egui::RichText::new(tr("Серверные базы здесь не показаны: их обновляют в Конфигураторе.")).font(kit::sans(11.0)).color(l.text3));
                });
            }
            ui.add_space(4.0);
            // the platform
            ui.horizontal(|ui| {
                ui.add_sized([120.0, 22.0], egui::Label::new(egui::RichText::new(tr("Платформа")).font(kit::sans(T_SMALL)).color(l.text3)));
                let shown = dlg.platform.clone().unwrap_or_else(|| tr("нет платформы с ibcmd").to_string());
                ui.add_enabled_ui(!running, |ui| {
                    egui::ComboBox::from_id_salt("load-platform-pick").selected_text(shown).width(200.0).show_ui(ui, |ui| {
                        for p in &platforms {
                            let v = p.version_text();
                            if ui.selectable_label(dlg.platform.as_deref() == Some(v.as_str()), &v).clicked() {
                                dlg.platform = Some(v);
                            }
                        }
                    });
                });
                if ib.as_ref().is_some_and(|b| b.version.trim().is_empty()) {
                    ui.label(egui::RichText::new(tr("у базы версия не задана — выбрана новейшая")).font(kit::sans(11.0)).color(l.text3));
                }
            });
            ui.add_space(10.0);

            // what changes
            egui::Frame::new().fill(onec_reader_ui::theme::alpha(l.warn, 0.10)).corner_radius(8.0).inner_margin(10).show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(tr("Что изменится")).font(kit::medium(T_SMALL)).color(l.text));
                ui.label(egui::RichText::new(change_text(&dlg.target, &dlg.name)).font(kit::sans(T_SMALL)).color(l.text2));
                ui.label(egui::RichText::new(tr("База должна быть закрыта во всех сеансах 1С: ibcmd работает с её файлом монопольно.")).font(kit::sans(T_SMALL)).color(l.text2));
                if dlg.unsaved {
                    ui.label(egui::RichText::new(tr("В проекте есть несохранённые правки: в собранный файл они не попали — сохраните и соберите заново.")).font(kit::sans(T_SMALL)).color(l.warn));
                }
            });
            ui.add_space(8.0);
            ui.add_enabled_ui(!running, |ui| {
                let size = ib.as_ref().and_then(|b| b.connect.get("File")).and_then(|d| std::fs::metadata(PathBuf::from(d).join("1Cv8.1CD")).ok()).map_or(0, |m| m.len());
                ui.checkbox(&mut dlg.backup, trf("Сначала копия базы: 1Cv8.1CD рядом с ней ({})", &[&bases::size_text(size)]));
            });
            if let Some(e) = &dlg.error {
                ui.add_space(6.0);
                ui.label(egui::RichText::new(e).font(kit::sans(T_SMALL)).color(l.bad));
            }
            ui.add_space(12.0);
            if let Some(t) = &dlg.task {
                if widgets::progress_line(ui, id("load-progress"), &trf("Загрузка в «{}»", &[&dlg.base.clone().unwrap_or_default()]), &t.note(), None) {
                    // ibcmd is not stopped halfway: the copy of the base stays the way back
                }
            } else {
                ui.horizontal(|ui| {
                    let can = ib.is_some() && dlg.platform.is_some() && dlg.file.is_file();
                    let label = trf("Загрузить в «{}»", &[&dlg.base.clone().unwrap_or_default()]);
                    if kit::btn(&label).icon(icons::DATABASE).solid().enabled(can).show(ui).clicked() {
                        go = true;
                    }
                    if kit::btn(tr("Отмена")).ghost().show(ui).clicked() || ui.input(|i| i.key_pressed(Key::Escape)) {
                        close = true;
                    }
                });
            }
        });
        if close {
            self.editor.load = None;
            return;
        }
        if go {
            let dlg = self.editor.load.as_mut().unwrap();
            let Some(ib) = dlg.base.as_ref().and_then(|n| bases_list.iter().find(|b| &b.name == n)).cloned() else { return };
            let Some(platform) = dlg.platform.as_ref().and_then(|v| platforms.iter().find(|p| &p.version_text() == v)).cloned() else { return };
            let (file, target, backup) = (dlg.file.clone(), dlg.target.clone(), dlg.backup);
            let data = onec_core::cache_dir().join("ibcmd-load");
            dlg.error = None;
            dlg.task = Some(Task::spawn(tr("загрузка в базу"), crate::task::repainter(ctx), move |r| {
                let st = backup.then(|| stamp(now()));
                onec_core::load_into_file_base(&platform, &ib, &file, &target, st.as_deref(), &data, &|s| r.note(s))
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stamp_of_a_time() {
        // 19.12.2026 15:04 UTC
        assert_eq!(stamp(1_797_692_640), "20261219-1504");
    }

    #[test]
    fn only_file_bases_and_their_platform() {
        let list = vec![Infobase::new("Сервер", &[("Srvr", "h"), ("Ref", "b")]), Infobase::new("Файл", &[("File", "/x")])];
        let f = file_bases(&list);
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].name, "Файл");
        assert!(change_text(&Target::Extension("Доработка".into()), "Доработка").contains("Расширение «Доработка»"));
        assert!(change_text(&Target::Config, "Учёт").contains("конфигурацией «Учёт»"));
    }
}
