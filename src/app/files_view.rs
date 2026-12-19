use crate::domain::{
    files::{
        FileColumn, FileContext, FileEntry, FileGroup, FileIdentity, FileRowId, FileState,
        TablePreferences,
    },
    repository::RepositorySnapshot,
};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Debug)]
pub struct FileRow {
    pub id: FileRowId,
    pub file: FileEntry,
}
#[derive(Clone, Debug, Default)]
pub struct FileRows {
    pub rows: Vec<FileRow>,
    pub hidden_count: usize,
}

pub fn build_rows(
    snapshot: &RepositorySnapshot,
    query: &str,
    preferences: &TablePreferences,
) -> FileRows {
    let query = query.to_lowercase();
    let files: HashMap<_, _> = snapshot.files.iter().map(|f| (&f.path, f)).collect();
    let mut rows = Vec::new();
    let mut visible = HashSet::new();
    for path in &snapshot.catalog {
        let changed = files.get(path).copied();
        if query.is_empty() && changed.is_none() {
            continue;
        }
        if !query.is_empty()
            && !path
                .as_path()
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_lowercase()
                .contains(&query)
        {
            continue;
        }
        let file = changed.cloned().unwrap_or_else(|| FileEntry {
            repo_id: snapshot.repo.id.clone(),
            path: path.clone(),
            previous_path: None,
            index: FileState::Clean,
            worktree: FileState::Clean,
            conflict_stages: Vec::new(),
            modes: Vec::new(),
            object_ids: Vec::new(),
            tracked: true,
            size: None,
            changed_at: None,
            lfs_status: None,
        });
        visible.insert(path.clone());
        let groups = if preferences.grouping_enabled {
            match (file.staged(), file.unstaged()) {
                (true, true) => vec![FileGroup::Staged, FileGroup::Unstaged],
                (true, false) => vec![FileGroup::Staged],
                (false, true) => vec![FileGroup::Unstaged],
                _ => vec![FileGroup::Clean],
            }
        } else {
            vec![FileGroup::Combined]
        };
        for group in groups {
            rows.push(FileRow {
                id: FileRowId {
                    identity: FileIdentity {
                        repo_id: snapshot.repo.id.clone(),
                        path: path.clone(),
                        context: FileContext::WorkingTree,
                    },
                    group,
                },
                file: file.clone(),
            });
        }
    }
    rows.sort_by(|a, b| {
        a.id.group
            .cmp(&b.id.group)
            .then_with(|| {
                let order = if preferences.sort == FileColumn::Size {
                    a.file.size.cmp(&b.file.size)
                } else if preferences.sort == FileColumn::Changed {
                    a.file.changed_at.cmp(&b.file.changed_at)
                } else {
                    column_text(&a.file, preferences.sort)
                        .to_lowercase()
                        .cmp(&column_text(&b.file, preferences.sort).to_lowercase())
                };
                if preferences.ascending {
                    order
                } else {
                    order.reverse()
                }
            })
            .then_with(|| a.file.path.as_path().cmp(b.file.path.as_path()))
    });
    FileRows {
        rows,
        hidden_count: snapshot.catalog.len().saturating_sub(visible.len()),
    }
}

pub fn column_text(file: &FileEntry, column: FileColumn) -> String {
    let path = file.path.as_path();
    match column {
        FileColumn::Name => path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        FileColumn::Stage => file.stage_label().into(),
        FileColumn::Directory => path
            .parent()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        FileColumn::Extension => path
            .extension()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        FileColumn::Index => file.index.label().into(),
        FileColumn::Lfs => file
            .lfs_status
            .map(|v| if v { "Yes" } else { "No" })
            .unwrap_or("—")
            .into(),
        FileColumn::Changed => file
            .changed_at
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs().to_string())
            .unwrap_or_else(|| "—".into()),
        FileColumn::Path => path.display().to_string(),
        FileColumn::RenamedPath => file
            .previous_path
            .as_ref()
            .map(|p| p.display().to_string())
            .unwrap_or_default(),
        FileColumn::Size => file
            .size
            .map(|s| format!("{s} B"))
            .unwrap_or_else(|| "—".into()),
        FileColumn::WorkingTree => file.worktree.label().into(),
    }
}
