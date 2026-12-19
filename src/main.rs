#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

fn main() -> eframe::Result {
    if let Some(code) = codelore::platform::credentials::helper_if_requested() {
        std::process::exit(code);
    }
    let options = eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("CodeLore")
            .with_inner_size([1280.0, 800.0])
            .with_min_inner_size([780.0, 520.0]),
        renderer: eframe::Renderer::Glow,
        ..Default::default()
    };
    eframe::run_native(
        "CodeLore",
        options,
        Box::new(|cc| Ok(Box::new(codelore::ui::shell::MainWindow::new(cc)))),
    )
}
