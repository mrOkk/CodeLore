use super::ids::{ObjectId, RefName, RepoPath, RepositoryId, RequestId, SnapshotVersion};

#[derive(Clone, Debug)]
pub struct CommitRecord {
    pub oid: ObjectId,
    pub parents: Vec<ObjectId>,
    pub author: String,
    pub email: String,
    pub date: String,
    pub committer_date: String,
    pub subject: String,
    pub message: String,
    pub refs: Vec<RefName>,
}

#[derive(Clone, Debug)]
pub struct HistoryQuery {
    pub repo_id: RepositoryId,
    pub selected_ref_oids: Vec<ObjectId>,
    pub file_path: Option<RepoPath>,
    pub request_id: RequestId,
    pub limit: usize,
}

#[derive(Clone, Debug)]
pub struct HistoryBatch {
    pub query_id: RequestId,
    pub commits: Vec<CommitRecord>,
    pub terminal: bool,
    pub source_generation: SnapshotVersion,
}
