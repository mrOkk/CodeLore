use crate::{app::controller::Controller, ui::modules};
use eframe::egui::{self, Ui};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ModuleId {
    Repositories,
    Files,
    Changes,
    Journal,
    Commit,
    Output,
    CommitInfo,
    Graph,
}

impl ModuleId {
    pub fn title(self) -> &'static str {
        match self {
            Self::Repositories => "Repository & branches",
            Self::Files => "Files",
            Self::Changes => "Changes",
            Self::Journal => "Journal",
            Self::Commit => "Commit",
            Self::Output => "Output",
            Self::CommitInfo => "Commit Info",
            Self::Graph => "Graph",
        }
    }
}

pub fn default_main_layout() -> DockState<ModuleId> {
    let mut dock = DockState::new(vec![ModuleId::Files]);
    let tree = dock.main_surface_mut();
    let [upper, bottom] = tree.split_below(NodeIndex::root(), 0.72, vec![ModuleId::Commit]);
    tree.split_right(bottom, 0.62, vec![ModuleId::Output]);
    let [center, _left] = tree.split_left(upper, 0.22, vec![ModuleId::Repositories]);
    let [files, _changes] = tree.split_right(center, 0.53, vec![ModuleId::Changes]);
    tree.split_below(files, 0.64, vec![ModuleId::Journal]);
    dock
}

pub fn default_log_layout() -> DockState<ModuleId> {
    let mut dock = DockState::new(vec![ModuleId::Graph]);
    let tree = dock.main_surface_mut();
    let [_, bottom] = tree.split_below(NodeIndex::root(), 0.58, vec![ModuleId::Files]);
    let [center, _] = tree.split_left(bottom, 0.29, vec![ModuleId::CommitInfo]);
    tree.split_right(center, 0.46, vec![ModuleId::Changes]);
    dock
}

pub(crate) struct MainTabs<'a> {
    pub controller: &'a mut Controller,
    pub history: Option<&'a mut crate::ui::shell::log::LogView>,
}

impl TabViewer for MainTabs<'_> {
    type Tab = ModuleId;

    fn id(&mut self, tab: &mut Self::Tab) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Self::Tab) -> egui::WidgetText {
        tab.title().into()
    }

    fn ui(&mut self, ui: &mut Ui, tab: &mut Self::Tab) {
        match tab {
            ModuleId::Repositories => modules::rnb::show(ui, self.controller),
            ModuleId::Files => modules::files::show(ui, self.controller),
            ModuleId::Journal => modules::journal::show(ui, self.controller),
            ModuleId::Output => modules::output::show(ui, self.controller),
            ModuleId::Changes => modules::changes::show(ui, self.controller),
            ModuleId::Commit => modules::commit::show(ui, self.controller),
            ModuleId::CommitInfo | ModuleId::Graph => {
                if let Some(history) = self.history.as_mut() {
                    history.show_module(ui, tab);
                } else {
                    ui.weak("Open a repository to inspect history.");
                }
            }
        }
    }
}

pub(crate) fn show(
    ui: &mut Ui,
    layout: &mut DockState<ModuleId>,
    controller: &mut Controller,
    history: Option<&mut crate::ui::shell::log::LogView>,
) {
    DockArea::new(layout).show_inside(
        ui,
        &mut MainTabs {
            controller,
            history,
        },
    );
}

pub fn module_menu(ui: &mut Ui, layout: &mut DockState<ModuleId>, modules: &[ModuleId]) {
    ui.menu_button("Modules", |ui| {
        for module in modules {
            let path = layout.find_tab(module);
            let mut visible = path.is_some();
            if ui.checkbox(&mut visible, module.title()).changed() {
                if let Some(path) = path {
                    layout.remove_tab(path);
                } else {
                    layout.push_to_focused_leaf(*module);
                }
            }
        }
    });
}
