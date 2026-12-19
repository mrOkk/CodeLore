use crate::domain::ids::{ObjectId, RepoPath, RepositoryId};
#[derive(Clone, Debug)]
pub struct ConflictSource {
    pub oid: ObjectId,
    pub mode: String,
    pub bytes: Vec<u8>,
}
#[derive(Clone, Debug)]
pub struct ConflictSession {
    pub repo_id: RepositoryId,
    pub path: RepoPath,
    pub base: Option<ConflictSource>,
    pub ours: Option<ConflictSource>,
    pub theirs: Option<ConflictSource>,
    pub result: Option<Vec<u8>>,
    pub source_version: [u8; 32],
}
