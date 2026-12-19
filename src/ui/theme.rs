use eframe::egui::{self, Color32, Vec2};

pub fn configure(ctx: &egui::Context, dark: bool) {
    let theme = if dark {
        egui::Theme::Dark
    } else {
        egui::Theme::Light
    };
    let mut style = (*ctx.style_of(theme)).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 4.0);
    style.spacing.button_padding = Vec2::new(8.0, 4.0);
    style.visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    if dark {
        style.visuals.panel_fill = Color32::from_rgb(28, 32, 39);
        style.visuals.window_fill = Color32::from_rgb(34, 38, 45);
        style.visuals.selection.bg_fill = Color32::from_rgb(43, 83, 126);
    }
    ctx.set_style_of(theme, style);
    ctx.set_theme(theme);
}
