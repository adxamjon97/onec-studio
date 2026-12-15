//! Small pieces every section uses, in the look of the Reader's kit: a card, a page header, a list row,
//! a path field with «…», a key–value row, a progress line with «Остановить».

use onec_reader_ui::i18n::tr;
use eframe::egui::{self, Color32, Id, Rect, Sense, Ui, UiBuilder, pos2, vec2};
use onec_reader_ui::fx::Fx;
use onec_reader_ui::theme::{self, Look, T_BODY, T_META, T_SMALL, T_TITLE};
use onec_reader_ui::{icons, kit};

/// Paints a panel in `rect` and gives a vertical `Ui` inside it (padding 16).
pub fn card(ui: &mut Ui, fx: &Fx, rect: Rect) -> Ui {
    kit::panel(ui.painter(), fx, rect);
    let inner = rect.shrink(16.0);
    let mut child = ui.new_child(UiBuilder::new().max_rect(inner).layout(egui::Layout::top_down(egui::Align::Min)));
    child.set_clip_rect(rect.shrink(2.0).intersect(ui.clip_rect()));
    child
}

/// The header of a section: title, a line about it, and the room on the right for its buttons.
/// Returns a right-to-left `Ui` for the buttons.
pub fn header(ui: &mut Ui, rect: Rect, title: &str, about: &str, l: &Look) -> Ui {
    let p = ui.painter().clone();
    let y = rect.center().y;
    let x = rect.left() + 4.0;
    let w = kit::line(&p, x, y - 9.0, title, kit::medium(T_TITLE), l.text, rect.width() * 0.5);
    kit::line(&p, x, y + 11.0, about, kit::sans(T_META), l.text3, (rect.width() * 0.5).max(w));
    let right = Rect::from_min_max(pos2(rect.left() + rect.width() * 0.4, rect.top()), rect.max - vec2(4.0, 0.0));
    ui.new_child(UiBuilder::new().max_rect(right).layout(egui::Layout::right_to_left(egui::Align::Center)))
}

/// A row of a list: icon, title, a quieter second line and a text on the right. Returns the click.
pub struct Row<'a> {
    pub glyph: char,
    pub title: &'a str,
    pub sub: &'a str,
    pub right: &'a str,
    pub right_color: Option<Color32>,
    pub selected: bool,
    pub dim: bool,
    pub indent: f32,
}

impl Row<'_> {
    pub fn show(self, ui: &mut Ui, id: Id) -> egui::Response {
        let l = kit::look(ui.ctx());
        let h = if self.sub.is_empty() { 32.0 } else { 44.0 };
        let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), h), Sense::click());
        if !ui.is_rect_visible(rect) {
            return r;
        }
        let p = ui.painter();
        let hover = theme::tween_bool(ui.ctx(), id.with("h"), r.hovered(), theme::FAST);
        let radius = l.r_ctrl(h).min(10.0);
        if self.selected {
            p.rect_filled(rect, radius, l.selected());
        } else if hover > 0.0 {
            p.rect_filled(rect, radius, theme::alpha(l.text, 0.06 * hover));
        }
        let color = if self.dim { l.text3 } else { l.text };
        let x = rect.left() + 10.0 + self.indent;
        kit::icon(p, pos2(x + 8.0, rect.center().y), self.glyph, 15.0, if self.selected { l.accent } else { l.text2 });
        let right_w = if self.right.is_empty() {
            0.0
        } else {
            kit::line_right(p, rect.right() - 10.0, rect.center().y, self.right, kit::sans(T_META), self.right_color.unwrap_or(l.text3))
        };
        let tw = (rect.right() - 20.0 - right_w - (x + 26.0)).max(20.0);
        if self.sub.is_empty() {
            kit::line(p, x + 26.0, rect.center().y, self.title, kit::sans(T_SMALL), color, tw);
        } else {
            kit::line(p, x + 26.0, rect.center().y - 8.0, self.title, kit::sans(T_SMALL), color, tw);
            kit::line(p, x + 26.0, rect.center().y + 10.0, self.sub, kit::sans(T_META), l.text3, tw);
        }
        r.on_hover_cursor(egui::CursorIcon::PointingHand)
    }
}

/// A folder row of a list: chevron, name, count. Returns the click (fold / unfold).
pub fn folder_row(ui: &mut Ui, title: &str, count: usize, open: bool) -> egui::Response {
    let l = kit::look(ui.ctx());
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let p = ui.painter();
    if r.hovered() {
        p.rect_filled(rect, 6.0, theme::alpha(l.text, 0.05));
    }
    let glyph = if open { icons::CHEVRON_DOWN } else { icons::CHEVRON_RIGHT };
    kit::icon(p, pos2(rect.left() + 12.0, rect.center().y), glyph, 13.0, l.text3);
    kit::icon(p, pos2(rect.left() + 30.0, rect.center().y), icons::FOLDER, 14.0, l.text2);
    let w = kit::line(p, rect.left() + 44.0, rect.center().y, title, kit::medium(T_SMALL), l.text2, rect.width() - 100.0);
    kit::line(p, rect.left() + 52.0 + w, rect.center().y, &count.to_string(), kit::sans(T_META), l.text3, 60.0);
    r.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// `key: value` with the key in a quiet column of `key_w`.
pub fn kv(ui: &mut Ui, key: &str, value: &str, key_w: f32) {
    let l = kit::look(ui.ctx());
    ui.horizontal(|ui| {
        ui.add_sized(
            [key_w, 22.0],
            egui::Label::new(egui::RichText::new(key).font(kit::sans(T_SMALL)).color(l.text3)).truncate(),
        );
        ui.add(egui::Label::new(egui::RichText::new(value).font(kit::sans(T_SMALL)).color(l.text)).wrap());
    });
}

/// What a path field picks with «…».
#[derive(Clone, Copy, PartialEq)]
pub enum Pick {
    Folder,
    /// A file with these extensions (empty: any).
    File(&'static [&'static str]),
    /// A file to write.
    Save(&'static [&'static str]),
}

/// A labelled text field for a path, with «…» that opens the system's dialog. Returns true when it changed.
pub fn path_field(ui: &mut Ui, label: &str, value: &mut String, pick: Pick, hint: &str) -> bool {
    let l = kit::look(ui.ctx());
    let mut changed = false;
    ui.label(egui::RichText::new(label).font(kit::sans(T_META)).color(l.text3));
    ui.horizontal(|ui| {
        let w = ui.available_width() - 44.0;
        let r = ui.add(egui::TextEdit::singleline(value).hint_text(hint).desired_width(w).font(kit::sans(T_SMALL)));
        changed |= r.changed();
        if kit::icon_btn(icons::FOLDER_OPEN, tr("Выбрать…")).small().show(ui).clicked() {
            let start = std::path::Path::new(value.trim());
            let mut d = rfd::FileDialog::new();
            if start.is_dir() {
                d = d.set_directory(start);
            } else if let Some(parent) = start.parent().filter(|p| p.is_dir()) {
                d = d.set_directory(parent);
            }
            let chosen = match pick {
                Pick::Folder => d.pick_folder(),
                Pick::File(ext) => {
                    if !ext.is_empty() {
                        d = d.add_filter(tr("Файлы"), ext);
                    }
                    d.pick_file()
                }
                Pick::Save(ext) => {
                    if !ext.is_empty() {
                        d = d.add_filter(tr("Файлы"), ext);
                    }
                    d.save_file()
                }
            };
            if let Some(p) = chosen {
                *value = p.display().to_string();
                changed = true;
            }
        }
    });
    ui.add_space(6.0);
    changed
}

/// A progress line with its text and «Остановить»; `fraction` None: the work does not say how far it is.
pub fn progress_line(ui: &mut Ui, id: Id, title: &str, note: &str, fraction: Option<f32>) -> bool {
    let l = kit::look(ui.ctx());
    let mut stop = false;
    ui.horizontal(|ui| {
        if kit::icon_btn(icons::CIRCLE_STOP, tr("Остановить")).small().show(ui).clicked() {
            stop = true;
        }
        let text = match fraction {
            Some(f) => format!("{title} · {:.0}%", f * 100.0),
            None => format!("{title}…"),
        };
        ui.label(egui::RichText::new(text).font(kit::sans(T_SMALL)).color(l.text));
        if !note.is_empty() {
            ui.add(egui::Label::new(egui::RichText::new(note).font(kit::sans(T_META)).color(l.text3)).truncate());
        }
    });
    let (bar, _) = ui.allocate_exact_size(vec2(ui.available_width(), 4.0), Sense::hover());
    let f = fraction.unwrap_or_else(|| {
        // no measure: a slow pulse, so it is seen to be alive
        let t = ui.input(|i| i.time) as f32;
        0.15 + 0.1 * (t * 2.0).sin()
    });
    kit::progress(ui, id, bar, f);
    ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
    stop
}

/// A quiet paragraph.
pub fn note(ui: &mut Ui, text: &str) {
    let l = kit::look(ui.ctx());
    ui.add(egui::Label::new(egui::RichText::new(text).font(kit::sans(T_SMALL)).color(l.text3)).wrap());
}

/// Bold text of a card.
pub fn title(ui: &mut Ui, text: &str) {
    let l = kit::look(ui.ctx());
    ui.add(egui::Label::new(egui::RichText::new(text).font(kit::medium(T_BODY)).color(l.text)).truncate());
}

/// An empty state in the middle of `rect`: an icon, a title, a line.
pub fn empty(ui: &mut Ui, rect: Rect, glyph: char, title: &str, text: &str) {
    let l = kit::look(ui.ctx());
    let p = ui.painter();
    let c = rect.center();
    kit::icon(p, c - vec2(0.0, 34.0), glyph, 30.0, l.text3);
    p.text(c, egui::Align2::CENTER_CENTER, title, kit::medium(T_BODY), l.text2);
    p.text(c + vec2(0.0, 22.0), egui::Align2::CENTER_CENTER, text, kit::sans(T_META), l.text3);
}

/// Opens a file or folder with the system (file manager, editor).
pub fn open_path(path: &std::path::Path) {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    let _ = std::process::Command::new(opener).arg(path).spawn();
}

/// An id of a widget from anything hashable (egui's `Id::new` is deprecated).
pub fn id(x: impl std::hash::Hash + std::fmt::Debug) -> Id {
    Id::NULL.with(x)
}
