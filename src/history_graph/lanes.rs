use crate::domain::{history::CommitRecord, ids::ObjectId};
use std::collections::HashSet;
#[derive(Clone, Debug)]
pub struct LaneEdge {
    pub from: usize,
    pub to: usize,
    pub parent: ObjectId,
}
#[derive(Clone, Debug)]
pub struct LaneRow {
    pub oid: ObjectId,
    pub lane: usize,
    pub edges: Vec<LaneEdge>,
    pub before: Vec<Option<ObjectId>>,
    pub after: Vec<Option<ObjectId>>,
}
#[derive(Default)]
pub struct LaneBuilder {
    active: Vec<Option<ObjectId>>,
    seen: HashSet<ObjectId>,
}
impl LaneBuilder {
    fn allocate(active: &mut Vec<Option<ObjectId>>, oid: ObjectId) -> usize {
        if let Some(index) = active.iter().position(|v| v.as_ref() == Some(&oid)) {
            return index;
        }
        if let Some(index) = active.iter().position(Option::is_none) {
            active[index] = Some(oid);
            index
        } else {
            let index = active.len();
            active.push(Some(oid));
            index
        }
    }
    pub fn append(&mut self, commits: &[CommitRecord]) -> Vec<LaneRow> {
        let mut rows = Vec::new();
        for commit in commits {
            if !self.seen.insert(commit.oid.clone()) {
                continue;
            }
            let lane = Self::allocate(&mut self.active, commit.oid.clone());
            let before = self.active.clone();
            self.active[lane] = None;
            let mut edges = Vec::new();
            for parent in &commit.parents {
                if self.seen.contains(parent) {
                    continue;
                }
                let to = Self::allocate(&mut self.active, parent.clone());
                edges.push(LaneEdge {
                    from: lane,
                    to,
                    parent: parent.clone(),
                });
            }
            rows.push(LaneRow {
                oid: commit.oid.clone(),
                lane,
                edges,
                before,
                after: self.active.clone(),
            });
        }
        rows
    }
}
