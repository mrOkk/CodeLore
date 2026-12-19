use crate::domain::{
    errors::GitError,
    files::{FileEntry, FileState},
    ids::{ObjectId, RepoPath, RepositoryId},
    repository::Head,
};
use std::path::PathBuf;

pub fn text(bytes: &[u8]) -> Result<&str, GitError> {
    std::str::from_utf8(bytes).map_err(|e| GitError::Parse(e.to_string()))
}
pub fn path(bytes: &[u8]) -> Result<RepoPath, GitError> {
    RepoPath::new(PathBuf::from(text(bytes)?)).map_err(GitError::Parse)
}
pub fn oid(bytes: &[u8]) -> Result<ObjectId, GitError> {
    ObjectId::new(text(bytes)?.into()).map_err(GitError::Parse)
}

#[derive(Debug)]
pub struct Status {
    pub head: Head,
    pub upstream: Option<String>,
    pub ahead_behind: Option<(u32, u32)>,
    pub files: Vec<FileEntry>,
}

pub fn parse_status(bytes: &[u8], repo_id: &RepositoryId) -> Result<Status, GitError> {
    let mut branch = None;
    let mut head_oid = None;
    let mut upstream = None;
    let mut ahead_behind = None;
    let mut files = Vec::new();
    let mut records = bytes.split(|&byte| byte == 0);
    while let Some(record) = records.next() {
        if record.is_empty() {
            continue;
        }
        if let Some(value) = record.strip_prefix(b"# branch.oid ") {
            if value != b"(initial)" {
                head_oid = Some(oid(value)?);
            }
        } else if let Some(value) = record.strip_prefix(b"# branch.head ") {
            branch = Some(text(value)?.to_owned());
        } else if let Some(value) = record.strip_prefix(b"# branch.upstream ") {
            upstream = Some(text(value)?.to_owned());
        } else if let Some(value) = record.strip_prefix(b"# branch.ab ") {
            let mut numbers = text(value)?.split_whitespace();
            ahead_behind = numbers
                .next()
                .and_then(|n| n.trim_start_matches('+').parse().ok())
                .zip(
                    numbers
                        .next()
                        .and_then(|n| n.trim_start_matches('-').parse().ok()),
                );
        } else if record.starts_with(b"? ") {
            files.push(FileEntry {
                repo_id: repo_id.clone(),
                path: path(&record[2..])?,
                previous_path: None,
                index: FileState::Clean,
                worktree: FileState::Untracked,
                conflict_stages: vec![],
                modes: vec![],
                object_ids: vec![],
                tracked: false,
                size: None,
                changed_at: None,
                lfs_status: None,
            });
        } else if matches!(record[0], b'1' | b'2' | b'u') {
            let field_count = match record[0] {
                b'1' => 9,
                b'2' => 10,
                _ => 11,
            };
            let fields: Vec<_> = record.splitn(field_count, |&b| b == b' ').collect();
            if fields.len() != field_count || fields[1].len() != 2 {
                return Err(GitError::Parse("Malformed porcelain status record".into()));
            }
            let conflict = record[0] == b'u';
            let previous_path = if record[0] == b'2' {
                Some(path(records.next().ok_or_else(|| {
                    GitError::Parse("Missing rename source".into())
                })?)?)
            } else {
                None
            };
            let conflict_stages = if conflict {
                fields[7..10]
                    .iter()
                    .map(|v| {
                        if v.iter().all(|b| *b == b'0') {
                            Ok(None)
                        } else {
                            oid(v).map(Some)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?
            } else {
                vec![]
            };
            files.push(FileEntry {
                repo_id: repo_id.clone(),
                path: path(fields[field_count - 1])?,
                previous_path,
                index: if conflict {
                    FileState::Conflict
                } else {
                    FileState::from_status(fields[1][0])
                },
                worktree: if conflict {
                    FileState::Conflict
                } else {
                    FileState::from_status(fields[1][1])
                },
                conflict_stages,
                modes: fields[3..if conflict { 7 } else { 6 }]
                    .iter()
                    .map(|v| text(v).map(str::to_owned))
                    .collect::<Result<Vec<_>, _>>()?,
                object_ids: fields[if conflict { 7 } else { 6 }..if conflict { 10 } else { 8 }]
                    .iter()
                    .map(|v| {
                        if v.iter().all(|b| *b == b'0') {
                            Ok(None)
                        } else {
                            oid(v).map(Some)
                        }
                    })
                    .collect::<Result<Vec<_>, _>>()?,
                tracked: true,
                size: None,
                changed_at: None,
                lfs_status: None,
            });
        }
    }
    let branch = branch.ok_or_else(|| GitError::Parse("Missing branch header".into()))?;
    let head = match head_oid {
        None => Head::Unborn(branch),
        Some(oid) if branch == "(detached)" => Head::Detached(oid),
        Some(oid) => Head::Branch { name: branch, oid },
    };
    Ok(Status {
        head,
        upstream,
        ahead_behind,
        files,
    })
}
