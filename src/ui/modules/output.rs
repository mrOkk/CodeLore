use crate::{
    app::{controller::Controller, output::OutputLog},
    domain::{ids::RepositoryId, operation::OperationStatus},
};
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, controller: &mut Controller) {
    ui.checkbox(&mut controller.output_active_only, "Active repository");
    let scope = controller
        .active
        .as_ref()
        .filter(|_| controller.output_active_only);
    if let Ok(mut output) = controller.output.lock() {
        show_log(ui, &mut output, scope);
    }
}

pub fn show_log(ui: &mut Ui, output: &mut OutputLog, scope: Option<&RepositoryId>) {
    let mut copy = false;
    ui.horizontal(|ui| {
        ui.label("Git commands");
        if ui.button("Clear").clicked() {
            if let Some(repo) = scope {
                output.clear_repository(repo);
            } else {
                output.clear();
            }
        }
        copy = ui.button("Copy").clicked();
    });
    let entries = output
        .entries()
        .filter(|entry| scope.is_none_or(|id| entry.repo_id.as_ref() == Some(id)))
        .collect::<Vec<_>>();
    if copy {
        ui.ctx().copy_text(
            entries
                .iter()
                .map(|entry| format!("{:?}  {}\n{}", entry.status, entry.command, entry.detail))
                .collect::<Vec<_>>()
                .join("\n"),
        );
    }
    if output.truncated {
        ui.weak("Earlier output truncated");
    }
    ui.separator();
    let mut rows = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        rows.push((index, None));
        rows.extend(entry.detail.lines().map(|line| (index, Some(line))));
    }
    egui::ScrollArea::both()
        .stick_to_bottom(true)
        .show_rows(ui, 19.0, rows.len(), |ui, range| {
            for (index, detail) in &rows[range] {
                let entry = entries[*index];
                if let Some(detail) = detail {
                    ui.label(egui::RichText::new(*detail).monospace().weak());
                    continue;
                }
                let seconds = entry
                    .timestamp
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs()
                    % 86400;
                let color = match entry.status {
                    OperationStatus::Failed | OperationStatus::Conflicted => {
                        egui::Color32::LIGHT_RED
                    }
                    OperationStatus::Cancelled => egui::Color32::YELLOW,
                    _ => ui.visuals().text_color(),
                };
                ui.label(
                    egui::RichText::new(format!(
                        "{:02}:{:02}:{:02} UTC  {:?}  {}",
                        seconds / 3600,
                        seconds / 60 % 60,
                        seconds % 60,
                        entry.status,
                        entry.command
                    ))
                    .monospace()
                    .color(color),
                );
            }
        });
}
