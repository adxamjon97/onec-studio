//! ui-kit — reusable modern styles for egui 0.38.
//!
//! * [`kit::Kit`] — a style: palette for dark and light mode + shape language.
//! * [`styles`] — the catalog (`styles::all()`, `styles::liquid_glass()`, ...).
//! * [`widgets::Skin`] — themed widgets: panel, button, toggle, slider, chip, progress, sparkline.
//! * [`demo`] — the sample screen every style is shown with.
//! * [`theme`] — `Theme` + `theme::picker`: the "Mavzu" button to switch style in any app.
//! * [`paint`] — gradients, soft blobs and glows that egui lacks.

pub mod demo;
pub mod fonts;
pub mod kit;
pub mod paint;
pub mod styles;
pub mod theme;
pub mod widgets;

pub use kit::{Kit, Mode};
pub use theme::Theme;
pub use widgets::Skin;
