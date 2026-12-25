//! The event log page (журнал регистрации, ST-39a): filters, figures, frequent errors, users, the events.
//! Read-only; the log is read in the background by `onec_1cd::eventlog`.
use crate::i18n::tr;
use crate::kit;
use crate::theme::{self, Look, S2, S3};
use eframe::egui::{self, vec2, Color32, Id, RichText};
use onec_1cd::eventlog::{self, Event, Filter, Level, Stats};
use std::path::PathBuf;
use std::sync::Arc;

pub struct LogView {
    pub path: PathBuf,
    pub events: Arc<Vec<Event>>,
    from: String,
    to: String,
    user: String,
    event: String,
    text: String,
    levels: [bool; 4],
    /// what the filters keep (indices into `events`) and its figures, rebuilt when a filter changes
    shown: Vec<usize>,
    stats: Stats,
    key: String,
    selected: Option<usize>,
    pub close: bool,
}

const LEVELS: [Level; 4] = [Level::Error, Level::Warning, Level::Info, Level::Note];

impl LogView {
    pub fn new(path: PathBuf, events: Vec<Event>) -> LogView {
        let mut v = LogView {
            path,
            events: Arc::new(events),
            from: String::new(),
            to: String::new(),
            user: String::new(),
            event: String::new(),
            text: String::new(),
            levels: [false; 4],
            shown: Vec::new(),
            stats: Stats::default(),
            key: "-".into(),
            selected: None,
            close: false,
        };
        v.refilter();
        v
    }

    fn filter(&self) -> Filter {
        Filter {
            from: eventlog::parse_date(&self.from, false),
            to: eventlog::parse_date(&self.to, true),
            levels: LEVELS.iter().zip(self.levels).filter(|(_, on)| *on).map(|(l, _)| *l).collect(),
            user: self.user.clone(),
            event: self.event.clone(),
            metadata: String::new(),
            text: self.text.clone(),
        }
    }

    fn refilter(&mut self) {
        let key = format!("{}|{}|{}|{}|{}|{:?}", self.from, self.to, self.user, self.event, self.text, self.levels);
        if key == self.key {
            return;
        }
        self.key = key;
        let f = self.filter();
        self.shown = (0..self.events.len()).filter(|&i| f.keeps(&self.events[i])).collect();
        let kept: Vec<Event> = self.shown.iter().map(|&i| self.events[i].clone()).collect();
        self.stats = eventlog::stats(&kept);
        self.selected = None;
    }

    fn level_color(l: &Look, v: Level) -> Color32 {
        match v {
            Level::Error => l.bad,
            Level::Warning => l.warn,
            _ => l.text3,
        }
    }

    pub fn show(&mut self, ui: &mut egui::Ui, l: &Look, toasts: &mut kit::Toasts) {
        let ctx = ui.ctx().clone();
        // title
        ui.horizontal(|ui| {
            ui.set_min_height(36.0);
            ui.label(RichText::new(tr("Журнал регистрации")).font(kit::medium(theme::T_TITLE)).color(l.text));
            ui.add(egui::Label::new(RichText::new(self.path.display().to_string()).font(kit::sans(theme::T_SMALL)).color(l.text3)).truncate());
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if kit::btn(tr("Закрыть")).show(ui).clicked() {
                    self.close = true;
                }
                if kit::btn(tr("Выгрузить CSV")).show(ui).clicked() {
                    if let Some(out) = rfd::FileDialog::new().set_file_name("журнал.csv").add_filter("CSV", &["csv"]).save_file() {
                        let kept: Vec<Event> = self.shown.iter().map(|&i| self.events[i].clone()).collect();
                        match std::fs::write(&out, eventlog::to_csv(&kept)) {
                            Ok(()) => toasts.push(&ctx, kit::Tone::Ok, tr("Выгружено"), format!("{} — {}", out.display(), kept.len())),
                            Err(e) => toasts.push(&ctx, kit::Tone::Bad, tr("Не записалось"), format!("{e}")),
                        }
                    }
                }
            });
        });
        // filters
        ui.add_space(S2);
        ui.horizontal(|ui| {
            kit::search(ui, Id::NULL.with("log-from"), &mut self.from, tr("с даты: 21.12.2026 9:00"), 170.0);
            kit::search(ui, Id::NULL.with("log-to"), &mut self.to, tr("по дату"), 130.0);
            kit::search(ui, Id::NULL.with("log-user"), &mut self.user, tr("пользователь"), 150.0);
            kit::search(ui, Id::NULL.with("log-event"), &mut self.event, tr("событие"), 170.0);
            kit::search(ui, Id::NULL.with("log-text"), &mut self.text, tr("текст комментария"), 190.0);
        });
        ui.add_space(S2);
        ui.horizontal(|ui| {
            for (i, lv) in LEVELS.iter().enumerate() {
                kit::pill_toggle(ui, '●', lv.ru(), &mut self.levels[i]);
            }
        });
        self.refilter();
        ui.add_space(S3);
        // figures
        let s = &self.stats;
        let n = |lv: Level| s.by_level.get(&lv).copied().unwrap_or(0) as u64;
        ui.horizontal(|ui| {
            let tile = |ui: &mut egui::Ui, v: String, k: &str, c: Color32| {
                egui::Frame::new().fill(l.raised).corner_radius(8.0).inner_margin(egui::Margin::symmetric(12, 8)).show(ui, |ui| {
                    ui.set_min_width(150.0);
                    ui.label(RichText::new(v).font(kit::medium(20.0)).color(c));
                    ui.label(RichText::new(k).font(kit::sans(theme::T_META)).color(l.text3));
                });
            };
            tile(ui, kit::num(s.total as u64), tr("событий"), l.text);
            tile(ui, kit::num(n(Level::Error)), tr("ошибок"), if n(Level::Error) > 0 { l.bad } else { l.text });
            tile(ui, kit::num(n(Level::Warning)), tr("предупреждений"), if n(Level::Warning) > 0 { l.warn } else { l.text });
            tile(ui, kit::num(s.by_user.len() as u64), tr("пользователей"), l.text);
            if s.total > 0 {
                let w = |d| Event { date: d, ..Default::default() }.when();
                tile(ui, format!("{} — {}", &w(s.first)[..10], &w(s.last)[..10]), tr("период"), l.text);
            }
        });
        ui.add_space(S3);
        // frequent errors | users
        let mut pick: Option<(String, String)> = None;
        ui.columns(2, |c| {
            c[0].label(RichText::new(tr("Частые ошибки и предупреждения")).font(kit::sans(theme::T_META)).color(l.text3));
            if s.top_errors.is_empty() {
                c[0].label(RichText::new(tr("нет")).color(l.text3));
            }
            for (k, ev, text) in s.top_errors.iter().take(6) {
                let r = c[0].add(egui::Label::new(RichText::new(format!("{k:>5}   {ev}: {text}")).font(kit::sans(theme::T_SMALL)).color(l.text2)).truncate().sense(egui::Sense::click()));
                if r.on_hover_text(tr("Показать эти события")).clicked() {
                    pick = Some((ev.clone(), text.clone()));
                }
            }
            c[1].label(RichText::new(tr("Активность по пользователям")).font(kit::sans(theme::T_META)).color(l.text3));
            let max = s.by_user.first().map_or(1, |u| u.1.max(1)) as f32;
            for (u, k) in s.by_user.iter().take(6) {
                c[1].horizontal(|ui| {
                    ui.add_sized(vec2(130.0, 18.0), egui::Label::new(RichText::new(u).font(kit::sans(theme::T_SMALL)).color(l.text2)).truncate());
                    let (r, _) = ui.allocate_exact_size(vec2((ui.available_width() - 60.0).max(40.0), 8.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, 4.0, l.raised);
                    ui.painter().rect_filled(egui::Rect::from_min_size(r.min, vec2(r.width() * *k as f32 / max, r.height())), 4.0, l.accent);
                    ui.label(RichText::new(kit::num(*k as u64)).font(kit::sans(theme::T_SMALL)).color(l.text2));
                });
            }
        });
        if let Some((ev, text)) = pick {
            self.event = ev;
            self.text = text;
        }
        ui.add_space(S3);
        // events, newest first
        let rows: Vec<usize> = self.shown.iter().rev().copied().collect();
        let events = self.events.clone();
        let height = ui.available_height() - if self.selected.is_some() { 120.0 } else { 0.0 };
        egui_extras::TableBuilder::new(ui)
            .striped(false)
            .sense(egui::Sense::click())
            .max_scroll_height(height.max(120.0))
            .column(egui_extras::Column::exact(140.0))
            .column(egui_extras::Column::exact(110.0))
            .column(egui_extras::Column::initial(130.0).resizable(true))
            .column(egui_extras::Column::initial(240.0).resizable(true))
            .column(egui_extras::Column::initial(170.0).resizable(true))
            .column(egui_extras::Column::remainder())
            .header(24.0, |mut h| {
                for t in ["Дата", "Важность", "Пользователь", "Событие", "Метаданные", "Комментарий"] {
                    h.col(|ui| {
                        ui.label(RichText::new(tr(t)).font(kit::sans(theme::T_META)).color(l.text3));
                    });
                }
            })
            .body(|body| {
                body.rows(22.0, rows.len(), |mut row| {
                    let i = rows[row.index()];
                    let e = &events[i];
                    row.set_selected(self.selected == Some(i));
                    let small = |t: &str, c: Color32| RichText::new(t.to_string()).font(kit::sans(theme::T_SMALL)).color(c);
                    row.col(|ui| {
                        ui.label(small(&e.when(), l.text2));
                    });
                    row.col(|ui| {
                        ui.label(small(e.level().ru(), Self::level_color(l, e.level())));
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(small(&e.user, l.text)).truncate());
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(small(&e.event_ru(), l.text)).truncate());
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(small(&e.metadata, l.text2)).truncate());
                    });
                    row.col(|ui| {
                        ui.add(egui::Label::new(small(e.comment.lines().next().unwrap_or(""), l.text2)).truncate());
                    });
                    if row.response().clicked() {
                        self.selected = Some(i);
                    }
                });
            });
        // the chosen event in full
        if let Some(e) = self.selected.and_then(|i| self.events.get(i)) {
            ui.add_space(S2);
            egui::ScrollArea::vertical().id_salt("log-card").max_height(110.0).show(ui, |ui| {
                let line = |ui: &mut egui::Ui, k: &'static str, v: &str| {
                    if !v.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new(tr(k)).font(kit::sans(theme::T_META)).color(l.text3));
                            ui.label(RichText::new(v).font(kit::sans(theme::T_SMALL)).color(l.text));
                        });
                    }
                };
                line(ui, "Приложение", &e.app_ru());
                line(ui, "Компьютер", &e.computer);
                line(ui, "Сеанс", &e.session.to_string());
                line(ui, "Транзакция", e.transaction);
                line(ui, "Данные", &e.data);
                line(ui, "Комментарий", &e.comment);
            });
        }
    }
}
