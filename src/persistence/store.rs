use crate::persistence::model::PreferencesDocument;
use directories::ProjectDirs;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Clone)]
pub struct PreferencesStore {
    path: PathBuf,
}

impl PreferencesStore {
    pub fn system() -> Option<Self> {
        std::env::var_os("CODELORE_CONFIG_DIR")
            .map(|dir| Self::new(PathBuf::from(dir).join("preferences.json")))
            .or_else(|| {
                ProjectDirs::from("", "", "CodeLore")
                    .map(|dirs| Self::new(dirs.config_local_dir().join("preferences.json")))
            })
    }

    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn load(&self) -> (PreferencesDocument, Option<String>) {
        match read_file(&self.path) {
            Ok(doc) => (doc, None),
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                (PreferencesDocument::default(), None)
            }
            Err(err) => {
                let doc = read_file(&self.path.with_extension("json.bak")).unwrap_or_default();
                (doc, Some(format!("Preferences recovered: {err}")))
            }
        }
    }

    pub fn save(&self, doc: &PreferencesDocument) -> io::Result<()> {
        let data = serde_json::to_vec_pretty(doc).map_err(io::Error::other)?;
        if let Ok(previous) = fs::read(&self.path)
            && serde_json::from_slice::<PreferencesDocument>(&previous).is_ok()
        {
            crate::platform::files::atomic_write(&self.path.with_extension("json.bak"), &previous)?;
        }
        crate::platform::files::atomic_write(&self.path, &data)
    }
}

fn read_file(path: &Path) -> io::Result<PreferencesDocument> {
    let mut doc: PreferencesDocument =
        serde_json::from_slice(&fs::read(path)?).map_err(io::Error::other)?;
    if doc.schema_version != 1 {
        return Err(io::Error::other("Unknown preference schema"));
    }
    let mut known = std::collections::HashSet::new();
    doc.repositories
        .retain(|repo| known.insert(repo.id.clone()));
    doc.main_table.validate();
    doc.log_table.validate();
    doc.window_geometry.retain(|_, geometry| {
        geometry
            .size
            .iter()
            .all(|v| v.is_finite() && (100.0..=10000.0).contains(v))
            && geometry
                .position
                .is_none_or(|pos| pos.iter().all(|v| v.is_finite()))
    });
    if doc
        .last_active_repository_id
        .as_ref()
        .is_some_and(|id| !known.contains(id))
    {
        doc.last_active_repository_id = None;
    }
    Ok(doc)
}
