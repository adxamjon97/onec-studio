//! «Настройки»: one page for all the settings of the program: the language, the look («Mavzu»), how 1C is
//! started, the paths (base list, platforms, downloads, templates), the editor of code of «Чтение базы»,
//! the sign-in to releases.1c.ru and portable mode.

use crate::app::Studio;
use crate::config::{self, Section};
use crate::widgets::{self, Pick, id};
use eframe::egui::{self, Rect, pos2, vec2};
use onec_reader_ui::theme::{GAP, T_META, TOP};
use onec_reader_ui::i18n::{self, Lang, tr, trf};
use onec_reader_ui::{icons, kit};

#[derive(Default)]
pub struct SettingsPage {
    new_root: String,
    download_dir: Option<String>,
    confirm_logout: bool,
}

impl Studio {
    pub fn show_settings(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let ctx = ui.ctx().clone();
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        widgets::header(ui, head, Section::Settings.label(), &trf("Папка настроек: {}", &[&self.dir.display()]), &l);
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        let half = (body.width() - GAP) / 2.0;
        let a = Rect::from_min_size(body.min, vec2(half, body.height()));
        let b = Rect::from_min_max(pos2(a.right() + GAP, body.top()), body.max);

        let mut u = widgets::card(ui, &fx, a);
        egui::ScrollArea::vertical().id_salt("set-a").auto_shrink([false, false]).show(&mut u, |ui| {
            kit::section(ui, tr("ЯЗЫК"));
            let mut cur = Lang::by_code(&self.cfg.lang).code();
            let opts: Vec<(&str, &str)> = Lang::ALL.iter().map(|l| (l.code(), l.name())).collect();
            if kit::segmented(ui, id("lang"), &mut cur, &opts) {
                self.cfg.lang = cur.to_string();
                i18n::set(Lang::by_code(cur));
            }
            ui.add_space(14.0);
            kit::section(ui, tr("ОФОРМЛЕНИЕ"));
            ui.horizontal(|ui| {
                ui_kit::theme::picker_labeled(ui, &mut self.theme, tr("Тема"));
                ui.label(egui::RichText::new(tr("стиль из каталога UI, тёмный или светлый, Minimal")).font(kit::sans(T_META)).color(l.text3));
            });
            kit::toggle_row(ui, tr("Движение фона"), Some(tr("Медленное движение фона у стилей, где оно есть")), &mut self.theme.motion);
            kit::toggle_row(ui, tr("Системная рамка окна"), Some(tr("Рамка и заголовок окна от системы вместо своих")), &mut self.cfg.system_frame);
            ui.add_space(14.0);

            kit::section(ui, tr("ЗАПУСК 1С"));
            ui.label(egui::RichText::new(tr("Вид 1С (libv8dark, Linux)")).font(kit::sans(T_META)).color(l.text3));
            let mut look = self.cfg.launch.look.clone();
            let mut v = match look.as_str() { "light" => 1, "original" => 2, _ => 0 };
            if kit::segmented(ui, id("look"), &mut v, &[(0, tr("Тёмный")), (1, tr("Светлый")), (2, tr("Как есть"))]) {
                look = ["dark", "light", "original"][v as usize].to_string();
                self.cfg.launch.look = look;
            }
            kit::toggle_row(ui, tr("Такси в режиме киоска"), Some(tr("/iTaxi /MainWindowMode Kiosk для 1С:Предприятия")), &mut self.cfg.launch.kiosk);
            if cfg!(target_os = "linux") {
                kit::toggle_row(ui, tr("Встроенные библиотеки для 1С"), Some(tr("libwoff2dec.so.1.0.2 и др., если их нет в системе (лицензия MIT)")), &mut self.cfg.launch.bundled_libs);
            }
            ui.label(egui::RichText::new(tr("Пользователь 1С (/N), необязательно; пароль не хранится")).font(kit::sans(T_META)).color(l.text3));
            ui.add(egui::TextEdit::singleline(&mut self.cfg.launch.user).desired_width(240.0));
            ui.add_space(14.0);

            kit::section(ui, tr("БАЗЫ И ПЛАТФОРМЫ"));
            if widgets::path_field(ui, tr("Список баз (пусто — ibases.v8i самой 1С)"), &mut self.cfg.ibases, Pick::File(&["v8i"]), &onec_core::default_ibases().display().to_string()) {
                self.bases.path = self.cfg.ibases_path();
                self.bases.reload();
            }
            ui.label(egui::RichText::new(trf("Найдено платформ: {}", &[&self.bases.platforms.len()])).font(kit::sans(T_META)).color(l.text3));
            for p in &self.bases.platforms {
                widgets::kv(ui, &p.version_text(), &p.dir().display().to_string(), 110.0);
            }
            let mut remove = None;
            for (i, r) in self.cfg.platform_roots.iter().enumerate() {
                ui.horizontal(|ui| {
                    if kit::icon_btn(icons::X, tr("Убрать папку")).small().show(ui).clicked() {
                        remove = Some(i);
                    }
                    ui.label(r);
                });
            }
            if let Some(i) = remove {
                self.cfg.platform_roots.remove(i);
                self.bases.platforms = onec_core::find_platforms(&self.cfg.platform_roots());
            }
            widgets::path_field(ui, tr("Ещё папка с платформами"), &mut self.settings.new_root, Pick::Folder, "/opt/1cv8");
            if kit::btn(tr("Добавить папку")).small().icon(icons::PLUS).enabled(!self.settings.new_root.trim().is_empty()).show(ui).clicked() {
                self.cfg.platform_roots.push(std::mem::take(&mut self.settings.new_root).trim().to_string());
                self.bases.platforms = onec_core::find_platforms(&self.cfg.platform_roots());
            }
        });

        let mut u = widgets::card(ui, &fx, b);
        egui::ScrollArea::vertical().id_salt("set-b").auto_shrink([false, false]).show(&mut u, |ui| {
            kit::section(ui, tr("РЕДАКТОР КОДА («Чтение базы»)"));
            let w = ui.available_width();
            self.reader.editor_settings_body(ui, w);
            ui.add_space(14.0);
            kit::section(ui, tr("РЕЛИЗЫ (releases.1c.ru)"));
            let login = self.releases.login_name.clone();
            if login.is_empty() {
                widgets::note(ui, tr("Вход не выполнен."));
            } else {
                widgets::kv(ui, tr("Логин"), &login, 110.0);
                widgets::kv(ui, tr("Пароль"), if self.releases.has_saved_password() { tr("сохранён") } else { tr("не сохранён") }, 110.0);
            }
            ui.horizontal(|ui| {
                if kit::btn(if login.is_empty() { tr("Войти") } else { tr("Сменить вход") }).small().icon(icons::KEY_ROUND).show(ui).clicked() {
                    self.releases.login = Some(crate::sec_releases::Login { user: login.clone(), remember: true, ..Default::default() });
                    self.cfg.section = Section::Releases;
                }
                if !login.is_empty() && kit::btn(tr("Забыть пароль")).small().ghost().show(ui).clicked() {
                    self.settings.confirm_logout = true;
                }
            });
            if self.settings.confirm_logout {
                widgets::note(ui, tr("Удалить сохранённый пароль? Для загрузок нужно будет войти снова."));
                ui.horizontal(|ui| {
                    if kit::btn(tr("Удалить")).small().tone(l.bad).show(ui).clicked() {
                        match self.releases.logout() {
                            Ok(()) => self.reader.toasts.push(&ctx, kit::Tone::Ok, tr("Пароль удалён"), login.clone()),
                            Err(e) => self.reader.toasts.push(&ctx, kit::Tone::Bad, tr("Не удалён"), e),
                        }
                        self.settings.confirm_logout = false;
                    }
                    if kit::btn(tr("Отмена")).small().ghost().show(ui).clicked() {
                        self.settings.confirm_logout = false;
                    }
                });
            }
            ui.add_space(8.0);
            let dl = self.settings.download_dir.get_or_insert_with(|| self.releases.download_dir());
            widgets::path_field(ui, tr("Папка загрузок"), dl, Pick::Folder, "");
            if kit::btn(tr("Сохранить папку загрузок")).small().show(ui).clicked() {
                let d = dl.clone();
                match self.releases.set_download_dir(&d) {
                    Ok(()) => self.reader.toasts.push(&ctx, kit::Tone::Ok, tr("Папка загрузок"), d),
                    Err(e) => self.reader.toasts.push(&ctx, kit::Tone::Bad, tr("Папка не сохранена"), e),
                }
            }
            widgets::kv(ui, tr("Шаблоны 1С"), &self.releases.templates_dir(), 110.0);
            widgets::kv(ui, tr("Данные"), &self.releases.data_dir(), 110.0);
            ui.add_space(14.0);

            kit::section(ui, tr("ПЕРЕНОСНОЙ РЕЖИМ"));
            let exe = config::exe_folder();
            let on = exe.as_deref().is_some_and(config::portable_in);
            widgets::note(ui, tr("Настройки — в папке data рядом с программой (для флешки). Включается файлом 1C_Studio.portable или папкой data."));
            let mut want = on;
            if kit::toggle_row(ui, tr("Переносной режим"), None, &mut want) {
                if let Some(d) = &exe {
                    let r = if want { config::make_portable(d, &self.cfg).map(|p| p.display().to_string()) } else { config::leave_portable(d).map(|_| tr("выключен со следующего запуска").to_string()) };
                    match r {
                        Ok(t) => self.reader.toasts.push(&ctx, kit::Tone::Ok, tr("Переносной режим"), t),
                        Err(e) => self.reader.toasts.push(&ctx, kit::Tone::Bad, tr("Не получилось"), e.to_string()),
                    }
                }
            }
            ui.add_space(14.0);
            kit::section(ui, tr("О ПРОГРАММЕ"));
            widgets::kv(ui, tr("Версия"), env!("CARGO_PKG_VERSION"), 110.0);
            widgets::kv(ui, tr("Командная строка"), tr("1C_Studio help (то же, что 1C_Studio_cli)"), 110.0);
        });
    }
}
