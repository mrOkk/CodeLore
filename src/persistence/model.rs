use crate::ui::docking::ModuleId;
use crate::{
    app::actions::ActionId,
    domain::{files::TablePreferences, ids::RepositoryId, repository::RepositoryRecord},
};
use serde::{Deserialize, Serialize};
use std::{collections::HashMap, path::PathBuf};

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct PreferencesDocument {
    pub schema_version: u32,
    pub repositories: Vec<RepositoryRecord>,
    pub last_active_repository_id: Option<RepositoryId>,
    pub git_executable: Option<PathBuf>,
    #[serde(with = "layout_serde")]
    pub main_layout: Option<egui_dock::DockState<ModuleId>>,
    #[serde(with = "layout_serde")]
    pub log_layout: Option<egui_dock::DockState<ModuleId>>,
    pub commit_drafts: HashMap<String, String>,
    pub draft_modified_at: HashMap<String, std::time::SystemTime>,
    pub main_table: TablePreferences,
    pub log_table: TablePreferences,
    #[serde(default = "default_toolbar", deserialize_with = "deserialize_toolbar")]
    pub toolbar_layout: Vec<ToolbarItem>,
    pub window_geometry: HashMap<String, WindowGeometry>,
    pub dark_theme: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct CommitDraft {
    pub repository_id: RepositoryId,
    pub message: String,
    pub modified_at: Option<std::time::SystemTime>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub enum ToolbarItem {
    Action(ActionId),
    Separator(u64),
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct WindowGeometry {
    pub position: Option<[f32; 2]>,
    pub size: [f32; 2],
}

pub fn default_toolbar() -> Vec<ToolbarItem> {
    use ActionId::*;
    [
        Pull, Push, Commit, Stage, Unstage, Discard, SaveStash, ApplyStash,
    ]
    .into_iter()
    .map(ToolbarItem::Action)
    .chain([
        ToolbarItem::Separator(1),
        ToolbarItem::Action(Refresh),
        ToolbarItem::Action(Log),
    ])
    .collect()
}

mod layout_serde {
    use super::*;
    use serde::{Deserializer, Serializer};
    type Layout = egui_dock::DockState<ModuleId>;

    pub fn serialize<S: Serializer>(
        layout: &Option<Layout>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        // Dock geometry contains infinite sentinel coordinates until its first render.
        // RON preserves these values while JSON remains the preferences envelope.
        layout
            .as_ref()
            .map(ron::to_string)
            .transpose()
            .map_err(serde::ser::Error::custom)?
            .serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<Layout>, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let layout: Option<Layout> = if let Some(ron) = value.as_str() {
            ron::from_str(ron).ok()
        } else {
            serde_json::from_value(value).ok()
        };
        Ok(layout.filter(|layout| {
            let mut seen = std::collections::HashSet::new();
            let unique = layout
                .iter_all_tabs()
                .all(|(_, module)| seen.insert(*module));
            unique && !seen.is_empty()
        }))
    }
}

impl Default for PreferencesDocument {
    fn default() -> Self {
        Self {
            schema_version: 1,
            repositories: Vec::new(),
            last_active_repository_id: None,
            git_executable: None,
            main_layout: None,
            log_layout: None,
            commit_drafts: HashMap::new(),
            draft_modified_at: HashMap::new(),
            main_table: TablePreferences::default(),
            log_table: TablePreferences::default(),
            toolbar_layout: default_toolbar(),
            window_geometry: HashMap::new(),
            dark_theme: true,
        }
    }
}

fn deserialize_toolbar<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Vec<ToolbarItem>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    let Some(items) = value.as_array() else {
        return Ok(default_toolbar());
    };
    let mut actions = std::collections::HashSet::new();
    let mut separators = std::collections::HashSet::new();
    Ok(items
        .iter()
        .filter_map(|item| serde_json::from_value::<ToolbarItem>(item.clone()).ok())
        .filter(|item| match item {
            ToolbarItem::Action(action) => actions.insert(*action),
            ToolbarItem::Separator(id) => separators.insert(*id),
        })
        .collect())
}
