//! The sample screen: a small finance-style dashboard that shows every widget of a kit.

use crate::widgets::Skin;
use egui::{vec2, Layout, Ui};

/// State of the sample controls (kept by the caller, one per sample).
#[derive(Clone, Debug)]
pub struct DemoState {
    pub notify: bool,
    pub volume: f32,
    pub period: usize,
}

impl Default for DemoState {
    fn default() -> Self {
        Self { notify: true, volume: 0.62, period: 1 }
    }
}

const SERIES: [[f32; 12]; 3] = [
    [3.0, 4.2, 3.8, 5.1, 4.7, 5.9, 5.4, 6.8, 6.1, 7.4, 7.0, 8.2],
    [2.0, 3.1, 2.7, 4.6, 4.1, 5.2, 6.3, 5.8, 7.1, 6.6, 8.0, 8.9],
    [1.0, 2.4, 3.9, 3.2, 4.8, 5.5, 5.1, 6.9, 7.8, 7.2, 8.6, 9.4],
];

/// Draw the sample into `ui` (which should already have the backdrop painted).
pub fn sample(ui: &mut Ui, skin: Skin<'_>, st: &mut DemoState) {
    let s = skin.scale;
    let pad = 20.0 * s;
    let inner = ui.max_rect().shrink(pad);
    ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
        ui.spacing_mut().item_spacing = vec2(10.0 * s, 10.0 * s);
        // header
        ui.horizontal(|ui| {
            skin.avatar(ui, "AS");
            ui.vertical(|ui| {
                ui.spacing_mut().item_spacing.y = 2.0 * s;
                skin.label(ui, "Asosiy hisob", 16.0, false);
                skin.label(ui, "Yangilandi 10:42", 12.0, true);
            });
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                skin.icon_button(ui, "menu");
            });
        });
        ui.add_space(4.0 * s);
        // main card
        skin.panel(ui, |ui| {
            ui.spacing_mut().item_spacing = vec2(8.0 * s, 8.0 * s);
            ui.horizontal(|ui| {
                skin.label(ui, "Balans", 13.0, true);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    for i in (0..3).rev() {
                        let name = ["Hafta", "Oy", "Yil"][i];
                        if skin.chip(ui, name, st.period == i).clicked() {
                            st.period = i;
                        }
                    }
                });
            });
            skin.label(ui, "12 480 000 so'm", 26.0, false);
            skin.label(ui, "+8,4% o'tgan oyga nisbatan", 12.0, true);
            let w = ui.available_width();
            skin.sparkline(ui, &SERIES[st.period], vec2(w, 56.0 * s));
            ui.horizontal(|ui| {
                skin.label(ui, "Maqsad", 12.0, true);
                ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                    skin.label(ui, "68%", 12.0, false);
                });
            });
            skin.progress(ui, 0.68, w);
        });
        ui.add_space(2.0 * s);
        // controls
        ui.horizontal(|ui| {
            skin.label(ui, "Bildirishnomalar", 14.0, false);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                skin.toggle(ui, &mut st.notify);
            });
        });
        ui.horizontal(|ui| {
            skin.label(ui, "Ovoz", 14.0, false);
            ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
                let w = ui.available_width().min(220.0 * s);
                skin.slider(ui, &mut st.volume, w);
            });
        });
        ui.add_space(2.0 * s);
        ui.horizontal(|ui| {
            skin.button(ui, "Davom etish", true);
            skin.button(ui, "Bekor qilish", false);
        });
    });
}
