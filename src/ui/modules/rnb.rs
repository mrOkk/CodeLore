use crate::git::ref_operations::RefAction;
use crate::{
    app::{controller::Controller, messages::Query},
    domain::repository::RefKind,
};
use eframe::egui::{self, Ui};

pub fn show(ui: &mut Ui, controller: &mut Controller) {
    ui.horizontal(|ui| {
        if ui.button("+ Open").clicked()
            && let Some(path) = rfd::FileDialog::new().pick_folder()
        {
            controller.submit(Query::Open(path));
        }
        if ui.button("Refresh").clicked() {
            controller.refresh();
        }
    });
    ui.separator();
    let repositories = controller.preferences.repositories.clone();
    if repositories.is_empty() {
        ui.label("Open a Git repository to get started.");
        return;
    }
    let snapshot = controller.snapshot.clone();
    egui::ScrollArea::vertical().show(ui, |ui| {
        for repo in repositories {
            let active = controller.active.as_ref() == Some(&repo.id);
            let response = ui.selectable_label(
                active,
                format!(
                    "{}{}",
                    if active { "▾  " } else { "▸  " },
                    repo.display_name
                ),
            );
            let clicked = response.clicked();
            response
                .clone()
                .on_hover_text(repo.worktree_path.display().to_string());
            response.context_menu(|ui| {
                if active {
                    if ui.button("Create branch…").clicked() {
                        controller.begin_ref(RefAction::CreateBranch {
                            name: String::new(),
                            start: "HEAD".into(),
                        });
                        ui.close();
                    }
                    if ui.button("Create tag…").clicked() {
                        controller.begin_ref(RefAction::CreateTag {
                            name: String::new(),
                            start: "HEAD".into(),
                        });
                        ui.close();
                    }
                }
                if ui.button("Remove from list").clicked() {
                    controller.remove_repository(&repo.id);
                    ui.close();
                }
            });
            if clicked && !active {
                controller.select_repository(&repo.id);
            }
            if active
                && let Some(snapshot) = snapshot.as_ref()
                && snapshot.repo.id == repo.id
            {
                ui.indent(repo.id.0.display().to_string(), |ui| {
                    egui::CollapsingHeader::new("Local branches")
                        .default_open(true)
                        .show(ui, |ui| {
                            for git_ref in snapshot.refs.iter().filter(|r| r.kind == RefKind::Local)
                            {
                                let response = if git_ref.name == snapshot.head.label() {
                                    ui.strong(format!("● {}", git_ref.name))
                                } else {
                                    ui.label(&git_ref.name)
                                };
                                response.context_menu(|ui| {
                                    if ui.button("Switch branch…").clicked() {
                                        controller.begin_ref(RefAction::SwitchBranch {
                                            name: git_ref.name.clone(),
                                        });
                                        ui.close();
                                    }
                                    if ui.button("Create branch here…").clicked() {
                                        controller.begin_ref(RefAction::CreateBranch {
                                            name: String::new(),
                                            start: git_ref.full_name.clone(),
                                        });
                                        ui.close();
                                    }
                                    if ui.button("Delete branch…").clicked() {
                                        controller.begin_ref(RefAction::DeleteBranch {
                                            name: git_ref.name.clone(),
                                        });
                                        ui.close();
                                    }
                                });
                            }
                        });
                    for remote in &snapshot.remotes {
                        egui::CollapsingHeader::new(remote)
                            .default_open(true)
                            .show(ui, |ui| {
                                for git_ref in snapshot.refs.iter().filter(|r| {
                                    r.kind == RefKind::Remote
                                        && r.name.starts_with(&format!("{remote}/"))
                                }) {
                                    let response = ui.label(
                                        git_ref
                                            .name
                                            .strip_prefix(&format!("{remote}/"))
                                            .unwrap_or(&git_ref.name),
                                    );
                                    response.context_menu(|ui| {
                                        if ui.button("Track branch…").clicked() {
                                            controller.begin_ref(RefAction::TrackBranch {
                                                remote_ref: git_ref.full_name.clone(),
                                                name: git_ref
                                                    .name
                                                    .strip_prefix(&format!("{remote}/"))
                                                    .unwrap_or(&git_ref.name)
                                                    .into(),
                                            });
                                            ui.close();
                                        }
                                        if ui.button("Delete remote branch…").clicked() {
                                            controller.begin_ref(RefAction::DeleteRemoteRef {
                                                remote: remote.clone(),
                                                full_ref: format!(
                                                    "refs/heads/{}",
                                                    git_ref
                                                        .name
                                                        .strip_prefix(&format!("{remote}/"))
                                                        .unwrap_or(&git_ref.name)
                                                ),
                                            });
                                            ui.close();
                                        }
                                    });
                                }
                            });
                    }
                    egui::CollapsingHeader::new("Tags").show(ui, |ui| {
                        for git_ref in snapshot.refs.iter().filter(|r| r.kind == RefKind::Tag) {
                            ui.label(&git_ref.name).context_menu(|ui| {
                                if ui.button("Checkout detached…").clicked() {
                                    controller.begin_ref(RefAction::CheckoutDetached {
                                        target: git_ref.full_name.clone(),
                                    });
                                    ui.close();
                                }
                                if ui.button("Delete tag…").clicked() {
                                    controller.begin_ref(RefAction::DeleteTag {
                                        name: git_ref.name.clone(),
                                    });
                                    ui.close();
                                }
                            });
                        }
                    });
                    egui::CollapsingHeader::new("Stash").show(ui, |ui| {
                        for stash in &snapshot.stashes {
                            ui.label(format!("{} {}", stash.selector, stash.subject))
                                .context_menu(|ui| {
                                    if ui.button("Apply stash…").clicked() {
                                        controller.begin_stash(
                                            crate::git::stash::StashAction::Apply {
                                                oid: stash.oid.clone(),
                                            },
                                        );
                                        ui.close();
                                    }
                                    if ui.button("Drop stash…").clicked() {
                                        controller.begin_stash(
                                            crate::git::stash::StashAction::Drop {
                                                oid: stash.oid.clone(),
                                            },
                                        );
                                        ui.close();
                                    }
                                });
                        }
                    });
                });
            }
        }
    });
}
