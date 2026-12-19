use crate::app::controller::Controller;
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, controller: &mut Controller) {
    let Some(snapshot) = controller.snapshot.as_ref() else {
        ui.weak("No repository selected");
        return;
    };
    ui.label(format!(
        "{} staged files",
        snapshot.files.iter().filter(|file| file.staged()).count()
    ));
    let key = snapshot.repo.id.0.display().to_string();
    let draft = controller.preferences.commit_drafts.entry(key).or_default();
    if ui
        .add(
            egui::TextEdit::multiline(draft)
                .hint_text("Commit message")
                .desired_rows(3)
                .desired_width(f32::INFINITY),
        )
        .changed()
    {
        controller.preferences.draft_modified_at.insert(
            snapshot.repo.id.0.display().to_string(),
            std::time::SystemTime::now(),
        );
        controller.save_preferences();
    }
    ui.horizontal(|ui| {
        if ui
            .add_enabled(controller.can_commit(), egui::Button::new("Commit"))
            .clicked()
        {
            controller.commit();
        }
        if ui
            .add_enabled(
                controller.can_commit()
                    && controller
                        .snapshot
                        .as_ref()
                        .is_some_and(|s| !s.remotes.is_empty()),
                egui::Button::new("Commit & Push"),
            )
            .clicked()
        {
            controller.begin_remote(crate::app::controller::RemoteMode::CommitAndPush);
        }
    });
}
