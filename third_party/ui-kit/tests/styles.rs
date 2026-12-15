//! Every style, in both modes, plain and after `unslop`, draws the sample screen without panics
//! and produces shapes; ids are unique; unslop removes the effects it promises to remove.

use egui::{Context, RawInput, Rect};
use ui_kit::kit::{Accent, Backdrop, Surface};
use ui_kit::{demo, fonts, styles, Skin};

fn render(kit: &ui_kit::Kit, mode: ui_kit::Mode) -> usize {
    let ctx = Context::default();
    fonts::install(&ctx);
    let input = RawInput {
        screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 480.0))),
        ..Default::default()
    };
    let mut state = demo::DemoState::default();
    let mut n = 0;
    for _ in 0..2 {
        // second pass: fonts are ready
        let out = ctx.run_ui(input.clone(), |ui| {
            let skin = Skin::new(kit, mode, 1.5);
            skin.backdrop(ui, ui.max_rect());
            demo::sample(ui, skin, &mut state);
        });
        n = out.shapes.len();
    }
    n
}

#[test]
fn every_style_renders() {
    for (kit, mode) in styles::every_variant() {
        assert!(render(&kit, mode) > 10, "{} {:?}", kit.id, mode);
        assert!(render(&kit.unslop(), mode) > 10, "{} {:?} unslop", kit.id, mode);
    }
}

#[test]
fn ids_unique_and_found() {
    let all = styles::all();
    for k in &all {
        assert_eq!(all.iter().filter(|o| o.id == k.id).count(), 1, "{}", k.id);
        assert_eq!(styles::by_id(k.id).as_ref().map(|x| x.name), Some(k.name));
        assert!(!k.about.is_empty() && !k.source.is_empty());
    }
    assert!(all.len() >= 12);
}

#[test]
fn unslop_removes_effects() {
    for k in styles::all() {
        let u = k.unslop();
        assert_eq!(u.backdrop, Backdrop::Solid, "{}", k.id);
        assert_eq!(u.accent, Accent::Solid, "{}", k.id);
        assert!(!matches!(u.surface, Surface::Glass | Surface::Neon | Surface::Holo | Surface::Chrome), "{}", k.id);
        assert!(u.radius <= 16.0);
        assert_eq!(u.dark.surface.a(), 255, "{}: surface must be opaque", k.id);
        assert_eq!(u.light.surface.a(), 255, "{}: surface must be opaque", k.id);
    }
}

#[test]
fn theme_roundtrip() {
    use ui_kit::{Mode, Theme};
    for k in styles::all() {
        for mode in [Mode::Dark, Mode::Light] {
            for (minimal, motion) in [(false, false), (true, false), (false, true)] {
                let t = Theme { id: k.id.into(), mode, minimal, motion };
                assert_eq!(Theme::parse(&t.to_string()), Some(t.clone()));
            }
        }
    }
    assert_eq!(Theme::parse("no_such_style:dark"), None);
    assert_eq!(Theme::default().kit().id, "bento_minimal");
    assert!(Theme::parse("neon_cyber:light:minimal").unwrap().kit().surface != ui_kit::kit::Surface::Neon);
}
