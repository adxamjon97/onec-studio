//! «Руководство»: how to use every part of the program, in the language of the window.
//! The text is `guide/<ru|en|uz>.md` inside the program: `# <section id> | <title>` starts a topic,
//! `## ` a heading in it, `- ` a point, any other line a paragraph (lines next to each other join).

use crate::app::Studio;
use crate::config::Section;
use crate::widgets::{self, Row, id};
use eframe::egui::{self, Rect, pos2, vec2};
use onec_reader_ui::i18n::{Lang, lang, tr};
use onec_reader_ui::theme::{GAP, T_BODY, T_META, T_TITLE, TOP};
use onec_reader_ui::{icons, kit};

#[derive(Clone, Debug, PartialEq)]
pub enum Block {
    Heading(String),
    Para(String),
    Point(String),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Topic {
    /// A section of the menu (`bases`…) or a topic of its own (`start`).
    pub id: String,
    pub title: String,
    pub blocks: Vec<Block>,
}

pub fn text(l: Lang) -> &'static str {
    match l {
        Lang::Ru => include_str!("../guide/ru.md"),
        Lang::En => include_str!("../guide/en.md"),
        Lang::Uz => include_str!("../guide/uz.md"),
    }
}

pub fn parse(text: &str) -> Vec<Topic> {
    let mut out: Vec<Topic> = Vec::new();
    let mut para = String::new();
    fn flush(out: &mut [Topic], para: &mut String) {
        if !para.is_empty() {
            if let Some(t) = out.last_mut() {
                t.blocks.push(Block::Para(std::mem::take(para)));
            }
            para.clear();
        }
    }
    for line in text.lines() {
        let t = line.trim();
        if let Some(h) = t.strip_prefix("# ") {
            flush(&mut out, &mut para);
            let (id, title) = h.split_once('|').map(|(a, b)| (a.trim(), b.trim())).unwrap_or(("", h.trim()));
            out.push(Topic { id: id.to_string(), title: title.to_string(), blocks: vec![] });
        } else if let Some(h) = t.strip_prefix("## ") {
            flush(&mut out, &mut para);
            if let Some(x) = out.last_mut() {
                x.blocks.push(Block::Heading(h.to_string()));
            }
        } else if let Some(p) = t.strip_prefix("- ") {
            flush(&mut out, &mut para);
            if let Some(x) = out.last_mut() {
                x.blocks.push(Block::Point(p.to_string()));
            }
        } else if t.is_empty() {
            flush(&mut out, &mut para);
        } else {
            if !para.is_empty() {
                para.push(' ');
            }
            para.push_str(t);
        }
    }
    flush(&mut out, &mut para);
    out
}

#[derive(Default)]
pub struct Guide {
    /// The topic shown (its id).
    pub topic: String,
}

impl Studio {
    pub fn show_guide(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let l = self.reader.look.clone();
        let fx = self.reader.fx.clone();
        let topics = parse(text(lang()));
        let head = Rect::from_min_size(rect.min, vec2(rect.width(), TOP));
        widgets::header(ui, head, Section::Guide.label(), Section::Guide.about(), &l);
        let body = Rect::from_min_max(pos2(rect.left(), head.bottom()), rect.max - vec2(0.0, GAP));
        let list = Rect::from_min_size(body.min, vec2(260.0f32.min(body.width() * 0.3), body.height()));
        let page = Rect::from_min_max(pos2(list.right() + GAP, body.top()), body.max);
        if !topics.iter().any(|t| t.id == self.guide.topic) {
            self.guide.topic = topics.first().map(|t| t.id.clone()).unwrap_or_default();
        }
        let mut u = widgets::card(ui, &fx, list);
        egui::ScrollArea::vertical().id_salt("guide-list").auto_shrink([false, false]).show(&mut u, |ui| {
            for t in &topics {
                let glyph = match Section::by_id(&t.id) {
                    Some(Section::Bases) => icons::DATABASE,
                    Some(Section::Releases) => icons::DOWNLOAD,
                    Some(Section::Convert) => icons::REFRESH_CW,
                    Some(Section::Reader) => icons::BOOK_OPEN,
                    Some(Section::Check) => icons::SHIELD_CHECK,
                    Some(Section::Settings) => icons::SETTINGS_2,
                    _ => icons::INFO,
                };
                let row = Row { glyph, title: &t.title, sub: "", right: "", right_color: None, selected: t.id == self.guide.topic, dim: false, indent: 0.0 };
                if row.show(ui, id(("guide", &t.id))).clicked() {
                    self.guide.topic = t.id.clone();
                }
            }
        });
        let Some(t) = topics.iter().find(|t| t.id == self.guide.topic) else { return };
        let mut u = widgets::card(ui, &fx, page);
        egui::ScrollArea::vertical().id_salt(("guide-page", &t.id)).auto_shrink([false, false]).show(&mut u, |ui| {
            ui.set_max_width(760.0f32.min(ui.available_width()));
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(&t.title).font(kit::medium(T_TITLE)).color(l.text));
                if let Some(s) = Section::by_id(&t.id).filter(|s| *s != Section::Guide) {
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if kit::btn(tr("Открыть раздел")).small().icon(icons::ARROW_RIGHT).show(ui).clicked() {
                            self.cfg.section = s;
                        }
                    });
                }
            });
            ui.add_space(10.0);
            for b in &t.blocks {
                match b {
                    Block::Heading(h) => {
                        ui.add_space(10.0);
                        ui.label(egui::RichText::new(h).font(kit::medium(T_BODY + 1.0)).color(l.text));
                        ui.add_space(4.0);
                    }
                    Block::Para(p) => {
                        ui.add(egui::Label::new(egui::RichText::new(p).font(kit::sans(T_BODY)).color(l.text2)).wrap());
                        ui.add_space(6.0);
                    }
                    Block::Point(p) => {
                        ui.horizontal_top(|ui| {
                            ui.add_space(6.0);
                            ui.label(egui::RichText::new("•").font(kit::sans(T_BODY)).color(l.accent));
                            ui.add(egui::Label::new(egui::RichText::new(p).font(kit::sans(T_BODY)).color(l.text2)).wrap());
                        });
                        ui.add_space(2.0);
                    }
                }
            }
            ui.add_space(8.0);
            ui.label(egui::RichText::new(tr("Командная строка: 1C_Studio help")).font(kit::mono(T_META)).color(l.text3));
        });
    }
}
