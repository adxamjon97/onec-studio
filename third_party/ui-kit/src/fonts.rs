//! Inter (SIL OFL 1.1) as the proportional font, plus a semibold family for titles and buttons.
//! egui's own fonts stay as fallbacks (icons, emoji).

use egui::{epaint::text::FontData, Context, FontDefinitions, FontFamily, Id};
use std::sync::Arc;

const REGULAR: &[u8] = include_bytes!("../assets/fonts/Inter-Regular.ttf");
const SEMIBOLD: &[u8] = include_bytes!("../assets/fonts/Inter-SemiBold.ttf");

/// Name of the semibold family registered by [`install`].
pub const SEMIBOLD_FAMILY: &str = "ui_kit_semibold";

fn flag() -> Id {
    Id::unique("ui_kit_fonts_installed")
}

/// Register Inter; call once at startup (e.g. in the eframe creation closure).
pub fn install(ctx: &Context) {
    let mut fd = FontDefinitions::default();
    fd.font_data.insert("inter".into(), Arc::new(FontData::from_static(REGULAR)));
    fd.font_data.insert("inter_sb".into(), Arc::new(FontData::from_static(SEMIBOLD)));
    let prop = fd.families.entry(FontFamily::Proportional).or_default();
    prop.insert(0, "inter".into());
    let mut strong = vec!["inter_sb".to_owned()];
    strong.extend(prop.iter().skip(1).cloned());
    fd.families.insert(FontFamily::Name(SEMIBOLD_FAMILY.into()), strong);
    ctx.set_fonts(fd);
    ctx.data_mut(|d| d.insert_temp(flag(), true));
}

/// Family for strong text: semibold if installed, proportional otherwise.
pub fn strong_family(ctx: &Context) -> FontFamily {
    if ctx.data(|d| d.get_temp::<bool>(flag())).unwrap_or(false) {
        FontFamily::Name(SEMIBOLD_FAMILY.into())
    } else {
        FontFamily::Proportional
    }
}
