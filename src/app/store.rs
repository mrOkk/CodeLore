use crate::domain::{ids::RepositoryId, repository::RepositorySnapshot};
use std::{collections::HashMap, sync::Arc};

#[derive(Default)]
pub struct RepositoryStore {
    snapshots: HashMap<RepositoryId, Arc<RepositorySnapshot>>,
}

impl RepositoryStore {
    pub fn insert(&mut self, snapshot: RepositorySnapshot) -> Arc<RepositorySnapshot> {
        let id = snapshot.repo.id.clone();
        if let Some(current) = self.snapshots.get(&id)
            && current.version > snapshot.version
        {
            return current.clone();
        }
        let snapshot = Arc::new(snapshot);
        self.snapshots.insert(id, snapshot.clone());
        snapshot
    }
    pub fn get(&self, id: &RepositoryId) -> Option<Arc<RepositorySnapshot>> {
        self.snapshots.get(id).cloned()
    }
    pub fn remove(&mut self, id: &RepositoryId) {
        self.snapshots.remove(id);
    }
}
