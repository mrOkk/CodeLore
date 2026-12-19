use crate::domain::errors::GitError;
use std::{
    path::{Path, PathBuf},
    process::Command,
};

#[derive(Clone, Debug)]
pub struct GitExecutable {
    pub path: PathBuf,
    pub version: String,
}

impl GitExecutable {
    pub fn validate(path: &Path) -> Result<Self, GitError> {
        let path = path.canonicalize().map_err(|_| GitError::MissingGit)?;
        let mut command = Command::new(&path);
        crate::platform::process::configure(&mut command);
        let output = command.arg("--version").output()?;
        if !output.status.success() {
            return Err(GitError::MissingGit);
        }
        let version = String::from_utf8_lossy(&output.stdout)
            .trim()
            .trim_start_matches("git version ")
            .to_owned();
        let mut pieces = version.split('.').filter_map(|v| v.parse::<u32>().ok());
        let major = pieces.next().unwrap_or(0);
        let minor = pieces.next().unwrap_or(0);
        if (major, minor) < (2, 43) {
            return Err(GitError::UnsupportedGitVersion(version));
        }
        Ok(Self { path, version })
    }

    pub fn discover(preferred: Option<&Path>) -> Result<Self, GitError> {
        if let Some(path) = preferred {
            return Self::validate(path);
        }
        let mut candidates = Vec::new();
        if let Some(path) = std::env::var_os("PATH") {
            candidates.extend(
                std::env::split_paths(&path)
                    .map(|dir| dir.join(if cfg!(windows) { "git.exe" } else { "git" })),
            );
        }
        for env in ["ProgramFiles", "ProgramFiles(x86)", "LOCALAPPDATA"] {
            if let Some(path) = std::env::var_os(env) {
                candidates.push(PathBuf::from(path).join("Git/cmd/git.exe"));
            }
        }
        let mut last = GitError::MissingGit;
        for path in candidates.into_iter().filter(|path| path.is_file()) {
            match Self::validate(&path) {
                Ok(git) => return Ok(git),
                Err(error) => last = error,
            }
        }
        Err(last)
    }
}
