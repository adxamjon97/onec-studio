//! The search field takes its whole box: what follows it in a row starts after the box (after its «×»),
//! what follows it in a column starts under the box.

use eframe::egui::{self, Id, vec2};
use onec_reader_ui::{kit, theme::CTRL};

fn after_search(text: &str, horizontal: bool) -> (egui::Rect, egui::Rect) {
    let ctx = egui::Context::default();
    let mut out = (egui::Rect::NOTHING, egui::Rect::NOTHING);
    for _ in 0..2 {
        let mut frame = ctx.run_ui(Default::default(), |ui| {
            let mut t = text.to_string();
            let mut body = |ui: &mut egui::Ui| {
                let start = ui.cursor().min;
                kit::search(ui, Id::unique("q"), &mut t, "hint", 200.0);
                let (next, _) = ui.allocate_exact_size(vec2(32.0, 32.0), egui::Sense::hover());
                (egui::Rect::from_min_size(start, vec2(200.0, CTRL)), next)
            };
            out = if horizontal { ui.horizontal(&mut body).inner } else { ui.vertical(&mut body).inner };
        });
        frame.textures_delta.clear();
    }
    out
}

#[test]
fn what_follows_the_field_does_not_cover_it() {
    for text in ["", "product"] {
        let (field, next) = after_search(text, true);
        assert!(next.left() >= field.right(), "{text:?}: {field:?} then {next:?}");
        let (field, next) = after_search(text, false);
        assert!(next.top() >= field.bottom(), "{text:?}: {field:?} then {next:?}");
    }
}
