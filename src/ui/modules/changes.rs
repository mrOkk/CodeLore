use crate::{
    app::controller::Controller,
    domain::diff::{Comparison, LineKind, PatchAction},
};
use eframe::egui::{self, Color32, RichText, Ui};

pub fn show(ui: &mut Ui, controller: &mut Controller) {
    let Some(path) = controller.selected_file.clone() else {
        ui.weak("Select a file to inspect its changes.");
        return;
    };
    ui.monospace(path.display().to_string());
    let mut changed = false;
    ui.horizontal(|ui| {
        changed |= ui
            .selectable_value(
                &mut controller.comparison,
                Comparison::IndexToWorktree,
                "Working tree",
            )
            .changed();
        changed |= ui
            .selectable_value(
                &mut controller.comparison,
                Comparison::HeadToIndex,
                "Staged",
            )
            .changed();
        ui.separator();
        ui.checkbox(&mut controller.split_diff, "Side by side");
    });
    if changed {
        controller.request_diff();
    }
    if controller.diff_loading {
        ui.spinner();
        return;
    }
    if let Some(error) = &controller.diff_error {
        ui.colored_label(Color32::LIGHT_RED, error);
        return;
    }
    let Some(document) = controller.diff.as_ref() else {
        ui.weak("No diff loaded.");
        return;
    };
    ui.separator();
    if let Some(reason) = &document.unsupported {
        ui.weak(reason);
    }
    if document.hunks.is_empty() {
        ui.weak("No text changes");
        return;
    }
    let mut action = None;
    let split = controller.split_diff;
    let mut offsets = Vec::new();
    let mut total = 0usize;
    for hunk in &document.hunks {
        offsets.push(total);
        total += if split {
            hunk.alignment.len() + 1
        } else {
            hunk.lines.len() + 1
        };
    }
    let enabled = document.unsupported.is_none() && !controller.loading;
    let comparison = document.key.comparison.clone();
    let split = controller.split_diff;
    egui::ScrollArea::both()
        .id_salt(("diff", path.as_path()))
        .show_rows(ui, 22.0, total, |ui, range| {
            for position in range {
                let hunk_index = offsets.partition_point(|offset| *offset <= position) - 1;
                let offset = position - offsets[hunk_index];
                let hunk = &document.hunks[hunk_index];
                if offset == 0 {
                    ui.horizontal(|ui| {
                        ui.strong(&hunk.header);
                        match comparison {
                            Comparison::IndexToWorktree => {
                                if ui
                                    .add_enabled(enabled, egui::Button::new("Stage hunk"))
                                    .clicked()
                                {
                                    action = Some((hunk.id, PatchAction::Stage));
                                }
                                if ui
                                    .add_enabled(enabled, egui::Button::new("Discard…"))
                                    .clicked()
                                {
                                    action = Some((hunk.id, PatchAction::Discard));
                                }
                            }
                            Comparison::HeadToIndex
                                if ui
                                    .add_enabled(enabled, egui::Button::new("Unstage hunk"))
                                    .clicked() =>
                            {
                                action = Some((hunk.id, PatchAction::Unstage));
                            }
                            _ => {}
                        }
                    });
                    continue;
                }
                if split {
                    let pair = &hunk.alignment[offset - 1];
                    ui.columns(2, |columns| {
                        for (column, line_index, old_side) in
                            [(0, pair.old, true), (1, pair.new, false)]
                        {
                            if let Some(index) = line_index {
                                let line = &hunk.lines[index];
                                let number = if old_side { line.old } else { line.new };
                                let number = number.map(|n| n.to_string()).unwrap_or_default();
                                let (prefix, color) = line_style(&columns[column], line.kind);
                                columns[column].label(
                                    RichText::new(format!("{number:>5} {prefix} {}", line.text))
                                        .monospace()
                                        .color(color),
                                );
                            }
                        }
                        let rect = columns[0].max_rect();
                        columns[0].painter().line_segment(
                            [rect.right_top(), rect.right_bottom()],
                            columns[0].visuals().widgets.noninteractive.fg_stroke,
                        );
                    });
                } else {
                    let line = &hunk.lines[offset - 1];
                    let (prefix, color) = line_style(ui, line.kind);
                    let old = line.old.map(|n| n.to_string()).unwrap_or_default();
                    let new = line.new.map(|n| n.to_string()).unwrap_or_default();
                    ui.label(
                        RichText::new(format!("{old:>5} {new:>5} {prefix} {}", line.text))
                            .monospace()
                            .color(color),
                    );
                }
            }
        });
    if let Some((id, action)) = action {
        controller.patch_action(id, action);
    }
}

fn line_style(ui: &Ui, kind: LineKind) -> (&'static str, Color32) {
    match kind {
        LineKind::Added => ("+", Color32::from_rgb(110, 205, 145)),
        LineKind::Removed => ("−", Color32::from_rgb(245, 133, 135)),
        LineKind::Context => (" ", ui.visuals().text_color()),
        LineKind::Marker => (" ", ui.visuals().weak_text_color()),
    }
}
