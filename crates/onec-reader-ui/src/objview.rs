//! The properties of a metadata object, as in its window in the Designer: name, synonym, comment, the standard
//! attributes of its class, its own attributes, tabular sections with columns, dimensions and resources, with types;
//! and its modules and forms to open.
use crate::i18n::{tr, trf};
use crate::jobs::{self, Job};
use crate::kit;
use crate::theme::{self, alpha, S2};
use crate::{icons, App};
use eframe::egui::{self, pos2, vec2, Rect, Sense, Stroke};
use onec_1cd::objects::{self, Item};
use std::sync::Arc;

const ROW_H: f32 = 24.0;

impl App {
    pub fn object_page(&mut self, ui: &mut egui::Ui, class: &str, object: &str) {
        let ctx = ui.ctx().clone();
        let l = self.look.clone();
        let Some(db) = self.db.clone() else { return };
        let Some(mods) = self.code.modules.clone() else {
            return;
        };
        // studio: sources (no descriptions to read) and objects without modules: what is known of them
        let own: Vec<usize> = (0..mods.len()).filter(|&i| mods[i].class == class && mods[i].object == object).collect();
        if db.is_sources() || own.is_empty() {
            self.plain_object(ui, class, object, &own);
            return;
        }
        // types of attributes need the types of all objects: read once, in the background
        if let Some(r) = self.code.refs_job.as_mut().and_then(Job::poll) {
            self.code.refs_job = None;
            let v = match r {
                Ok(v) => v,
                Err(e) if jobs::cancelled(&e) => Default::default(),
                Err(_) => Default::default(),
            };
            self.code.refs = Some(Arc::new(v));
            self.code.props = None;
        }
        if self.code.refs.is_none() && self.code.refs_job.is_none() {
            if let Some(names) = self.names.clone() {
                let d = db.clone();
                let t = self.code.table;
                self.code.refs_job =
                    Some(Job::spawn(&ctx, tr("типы объектов"), move |p| {
                        objects::type_names(&d, t, &names.names, p)
                    }));
            }
        }
        let key = (class.to_string(), object.to_string());
        if self.code.props.as_ref().is_none_or(|(k, _)| *k != key) {
            let refs = self.code.refs.clone().unwrap_or_default();
            let r = match own.first() {
                Some(&i) => objects::read(&db, self.code.table, &mods[i].owner, &refs)
                    .map(Arc::new)
                    .map_err(|e| format!("{e:#}")),
                None => Err(tr("у объекта нет модулей").to_string()),
            };
            self.code.props = Some((key, r));
        }
        let o = match self.code.props.as_ref().map(|(_, r)| r.clone()) {
            Some(Ok(o)) => o,
            Some(Err(e)) => {
                ui.label(
                    egui::RichText::new(trf("Свойства не читаются: {}", &[&e]))
                        .font(kit::sans(theme::T_SMALL))
                        .color(l.text2),
                );
                return;
            }
            None => return,
        };

        // the head: class, name, synonym, comment
        ui.label(
            egui::RichText::new(class)
                .font(kit::sans(theme::T_META))
                .color(l.text3),
        );
        ui.horizontal(|ui| {
            ui.label(
                egui::RichText::new(&o.name)
                    .font(kit::medium(20.0))
                    .color(l.text),
            );
            if !o.synonym.is_empty() && o.synonym != o.name {
                ui.label(
                    egui::RichText::new(format!("«{}»", o.synonym))
                        .font(kit::sans(theme::T_BODY))
                        .color(l.text2),
                );
            }
        });
        if !o.comment.is_empty() {
            ui.label(
                egui::RichText::new(&o.comment)
                    .font(kit::sans(theme::T_SMALL))
                    .color(l.text2),
            );
        }
        if self.code.refs_job.is_some() {
            ui.label(
                egui::RichText::new(tr("Читаю типы объектов…"))
                    .font(kit::sans(theme::T_META))
                    .color(l.text3),
            );
        }
        ui.add_space(S2);
        // modules and forms of the object, to open
        let mut open = None;
        if !own.is_empty() {
            ui.horizontal_wrapped(|ui| {
                for &i in &own {
                    let m = &mods[i];
                    let form = m.kind.starts_with("Форма ");
                    let icon = if form {
                        icons::LAYOUT_GRID
                    } else {
                        icons::BRACES
                    };
                    if kit::btn(&m.kind).icon(icon).small().show(ui).clicked() {
                        open = Some(i);
                    }
                }
            });
            ui.add_space(S2);
        }

        egui::ScrollArea::vertical()
            .id_salt(("object-props", object))
            .auto_shrink(false)
            .show(ui, |ui| {
                let std = objects::standard(class);
                if !std.is_empty() {
                    let items: Vec<Item> = std
                        .iter()
                        .map(|(n, t)| Item {
                            name: n.to_string(),
                            typ: t.to_string(),
                            ..Item::default()
                        })
                        .collect();
                    section(ui, &l, tr("Стандартные реквизиты"), &items, true);
                }
                for g in &o.groups {
                    section(ui, &l, g.title, &g.items, false);
                }
                if o.groups.is_empty() && std.is_empty() {
                    ui.label(
                        egui::RichText::new(tr("У объекта нет реквизитов."))
                            .font(kit::sans(theme::T_SMALL))
                            .color(l.text2),
                    );
                }
            });
        if let Some(i) = open {
            self.code.form_mode = crate::code::FormMode::Form;
            self.code_go(i, 0, false);
        }
    }
}

/// A titled table: name, synonym, type; tabular sections list their columns under them.
fn section(ui: &mut egui::Ui, l: &theme::Look, title: &str, items: &[Item], dim: bool) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        ui.label(
            egui::RichText::new(title)
                .font(kit::medium(theme::T_BODY))
                .color(l.text),
        );
        ui.label(
            egui::RichText::new(kit::num(items.len() as u64))
                .font(kit::mono(11.0))
                .color(l.text3),
        );
    });
    ui.add_space(2.0);
    let w = ui.available_width().max(400.0);
    let (c1, c2) = (w * 0.3, w * 0.3);
    let mut rows: Vec<(u8, &Item)> = Vec::new();
    for it in items {
        rows.push((0, it));
        for c in &it.columns {
            rows.push((1, c));
        }
    }
    for (k, (depth, it)) in rows.iter().enumerate() {
        let (r, resp) = ui.allocate_exact_size(vec2(w, ROW_H), Sense::hover());
        let p = ui.painter();
        if k % 2 == 1 {
            p.rect_filled(r, 4.0, alpha(l.text, 0.03));
        }
        if resp.hovered() {
            p.rect_filled(r, 4.0, alpha(l.text, 0.06));
        }
        let x = r.left() + 8.0 + *depth as f32 * 18.0;
        let y = r.center().y;
        if *depth == 1 {
            p.line_segment(
                [pos2(x - 10.0, r.top()), pos2(x - 10.0, y)],
                Stroke::new(1.0, alpha(l.text, 0.15)),
            );
        }
        let name_color = if dim { l.text2 } else { l.text };
        let font = if it.columns.is_empty() {
            kit::mono(12.0)
        } else {
            kit::medium(theme::T_SMALL)
        };
        kit::line(
            p,
            x,
            y,
            &it.name,
            font,
            name_color,
            c1 - (x - r.left()) - 8.0,
        );
        if !it.synonym.is_empty() {
            kit::line(
                p,
                r.left() + c1,
                y,
                &it.synonym,
                kit::sans(theme::T_SMALL),
                l.text2,
                c2 - 8.0,
            );
        }
        let typ = if it.columns.is_empty() {
            it.typ.clone()
        } else {
            trf("табличная часть, колонок: {}", &[&it.columns.len()])
        };
        kit::line(
            p,
            r.left() + c1 + c2,
            y,
            &typ,
            kit::sans(theme::T_SMALL),
            l.text3,
            w - c1 - c2 - 8.0,
        );
        if !it.comment.is_empty() {
            kit::tip(resp, &it.comment);
        }
    }
    let _ = Rect::NOTHING;
}

impl App {
    /// studio: an object known by its class and name only: its modules to open and the subsystems that
    /// hold it.
    fn plain_object(&mut self, ui: &mut egui::Ui, class: &str, object: &str, own: &[usize]) {
        let l = self.look.clone();
        let Some(mods) = self.code.modules.clone() else { return };
        let (icon, tint) = crate::code::class_mark(class);
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(28.0, 28.0), egui::Sense::hover());
            ui.painter().rect_filled(r, 7.0, crate::theme::alpha(tint, 0.18));
            kit::icon(ui.painter(), r.center(), icon, 16.0, tint);
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(class).font(kit::sans(theme::T_META)).color(l.text3));
                ui.label(egui::RichText::new(object).font(kit::medium(20.0)).color(l.text));
            });
        });
        ui.add_space(S2);
        let mut open = None;
        if own.is_empty() {
            ui.label(egui::RichText::new(tr("У объекта нет модулей.")).font(kit::sans(theme::T_SMALL)).color(l.text2));
        } else {
            ui.horizontal_wrapped(|ui| {
                for &i in own {
                    let m = &mods[i];
                    let icon = if m.kind.starts_with("Форма ") { icons::LAYOUT_GRID } else { icons::BRACES };
                    if kit::btn(&m.kind).icon(icon).small().show(ui).clicked() {
                        open = Some(i);
                    }
                }
            });
        }
        if let Some(meta) = self.meta.clone() {
            let key = format!("{class}.{object}");
            let paths: Vec<String> = meta
                .subsystem_paths()
                .into_iter()
                .filter(|(p, _)| meta.find(p).is_some_and(|s| s.content.contains(&key)))
                .map(|(p, _)| p)
                .collect();
            ui.add_space(S2);
            kit::section(ui, tr("ПОДСИСТЕМЫ"));
            if paths.is_empty() {
                ui.label(egui::RichText::new(tr("Не входит ни в одну подсистему.")).font(kit::sans(theme::T_SMALL)).color(l.text2));
            }
            for p in paths {
                if ui.link(egui::RichText::new(&p).font(kit::sans(theme::T_SMALL))).on_hover_text(tr("Показать в дереве только эту подсистему")).clicked() {
                    self.code.subsystem = Some(p);
                    self.code.reset_shown();
                }
            }
        }
        if let Some(i) = open {
            self.code_go(i, 0, true);
        }
    }
}
