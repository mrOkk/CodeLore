use crate::{
    domain::{
        errors::GitError,
        ids::{OperationId, RepositoryId},
        operation::{OperationStatus, OutputEntry, OutputStream},
    },
    git::{executable::GitExecutable, redaction::redact},
};
use crossbeam_channel::Sender;
use std::{
    ffi::{OsStr, OsString},
    io::{Read, Write},
    path::Path,
    process::{Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
    time::{Duration, SystemTime},
};

static NEXT_OPERATION: AtomicU64 = AtomicU64::new(1);

#[derive(Clone, Default, Debug)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

#[derive(Clone)]
pub struct GitRunner {
    pub executable: GitExecutable,
    output: Sender<OutputEntry>,
    cancellation: CancellationToken,
    credentials: Option<crate::platform::credentials::CredentialBroker>,
}

impl GitRunner {
    pub fn new(executable: GitExecutable, output: Sender<OutputEntry>) -> Self {
        Self {
            executable,
            output,
            cancellation: CancellationToken::default(),
            credentials: None,
        }
    }

    pub fn with_cancellation(&self, cancellation: CancellationToken) -> Self {
        Self {
            executable: self.executable.clone(),
            output: self.output.clone(),
            cancellation,
            credentials: self.credentials.clone(),
        }
    }

    pub fn with_credentials(
        mut self,
        broker: crate::platform::credentials::CredentialBroker,
    ) -> Self {
        self.credentials = Some(broker);
        self
    }

    pub fn query<I, S>(
        &self,
        cwd: &Path,
        repo: Option<&RepositoryId>,
        args: I,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run(cwd, repo, args, None, true)
    }

    pub fn run<I, S>(
        &self,
        cwd: &Path,
        repo: Option<&RepositoryId>,
        args: I,
        stdin: Option<&[u8]>,
        read_only: bool,
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        self.run_accept(cwd, repo, args, stdin, read_only, &[0])
    }

    pub fn run_accept<I, S>(
        &self,
        cwd: &Path,
        repo: Option<&RepositoryId>,
        args: I,
        stdin: Option<&[u8]>,
        read_only: bool,
        accepted_codes: &[i32],
    ) -> Result<Vec<u8>, GitError>
    where
        I: IntoIterator<Item = S>,
        S: AsRef<OsStr>,
    {
        if self.cancellation.is_cancelled() {
            return Err(GitError::Cancelled);
        }
        let args: Vec<OsString> = args
            .into_iter()
            .map(|arg| arg.as_ref().to_owned())
            .collect();
        let id = OperationId(NEXT_OPERATION.fetch_add(1, Ordering::Relaxed));
        let command_text = redact(&format!(
            "git {}",
            args.iter()
                .map(|s| format!("{:?}", s))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        let event = |status, detail| OutputEntry {
            operation_id: id,
            repo_id: repo.cloned(),
            timestamp: SystemTime::now(),
            command: command_text.clone(),
            detail,
            status,
            stream: OutputStream::Status,
            completion: status != OperationStatus::Running,
        };
        let _ = self
            .output
            .try_send(event(OperationStatus::Running, String::new()));
        let mut command = Command::new(&self.executable.path);
        crate::platform::process::configure(&mut command);
        command
            .current_dir(cwd)
            .args(["--no-pager", "-c", "color.ui=false"])
            .args(if args.first().is_some_and(|arg| arg == "stash") {
                &[][..]
            } else {
                &["--literal-pathspecs"][..]
            })
            .env_remove("GIT_LITERAL_PATHSPECS")
            .env_remove("GIT_GLOB_PATHSPECS")
            .env_remove("GIT_NOGLOB_PATHSPECS")
            .env_remove("GIT_ICASE_PATHSPECS")
            .args(&args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_WORK_TREE")
            .env_remove("GIT_INDEX_FILE")
            .env_remove("GIT_COMMON_DIR")
            .env_remove("GIT_OBJECT_DIRECTORY")
            .env_remove("GIT_ALTERNATE_OBJECT_DIRECTORIES")
            .env_remove("GIT_NAMESPACE")
            .env_remove("GIT_PREFIX")
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(if stdin.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            });
        if read_only {
            command.env("GIT_OPTIONAL_LOCKS", "0");
        }
        let _askpass = if !read_only {
            self.credentials.as_ref().and_then(|broker| {
                broker
                    .configure(&mut command, self.cancellation.clone())
                    .ok()
            })
        } else {
            None
        };
        let result = (|| {
            let mut child = command.spawn()?;
            #[cfg(windows)]
            let job = crate::platform::process::ProcessJob::attach(&child);
            std::thread::scope(|scope| {
                let mut stdout = child
                    .stdout
                    .take()
                    .ok_or_else(|| std::io::Error::other("Missing Git stdout"))?;
                let mut stderr = child
                    .stderr
                    .take()
                    .ok_or_else(|| std::io::Error::other("Missing Git stderr"))?;
                let out = scope.spawn(move || read_capped(&mut stdout, 128 * 1024 * 1024));
                let err = scope.spawn(move || read_capped(&mut stderr, 4 * 1024 * 1024));
                let writer = stdin.and_then(|bytes| {
                    child
                        .stdin
                        .take()
                        .map(|mut pipe| scope.spawn(move || pipe.write_all(bytes)))
                });
                let status = loop {
                    if let Some(status) = child.try_wait()? {
                        break status;
                    }
                    if self.cancellation.is_cancelled() {
                        #[cfg(windows)]
                        if let Some(job) = job.as_ref() {
                            job.terminate();
                        }
                        let _ = child.kill();
                        break child.wait()?;
                    }
                    std::thread::sleep(Duration::from_millis(15));
                };
                #[cfg(windows)]
                drop(job);
                if let Some(writer) = writer {
                    let _ = writer.join();
                }
                let stdout = out
                    .join()
                    .map_err(|_| std::io::Error::other("Git stdout reader failed"))??;
                let stderr = err
                    .join()
                    .map_err(|_| std::io::Error::other("Git stderr reader failed"))??;
                Ok::<_, std::io::Error>(std::process::Output {
                    status,
                    stdout,
                    stderr,
                })
            })
        })();
        let output = match result {
            Ok(output) => output,
            Err(error) => {
                let message = redact(&error.to_string());
                let _ = self
                    .output
                    .try_send(event(OperationStatus::Failed, message.clone()));
                return Err(GitError::Io(message));
            }
        };
        let code = output.status.code().unwrap_or(-1);
        if self.cancellation.is_cancelled() {
            let _ = self.output.try_send(event(
                OperationStatus::Cancelled,
                "Cancelled; repository state must be refreshed".into(),
            ));
            return Err(GitError::Cancelled);
        }
        let detail = if read_only {
            redact(&String::from_utf8_lossy(&output.stderr))
        } else {
            redact(&format!(
                "{}\n{}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            ))
        };
        let summary = format!(
            "Exit {code}{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(" · {detail}")
            }
        );
        let _ = self.output.try_send(event(
            if accepted_codes.contains(&code) {
                OperationStatus::Succeeded
            } else {
                OperationStatus::Failed
            },
            summary,
        ));
        if accepted_codes.contains(&code) {
            Ok(output.stdout)
        } else if detail.contains("index.lock") {
            Err(GitError::IndexLocked)
        } else {
            Err(GitError::Failed {
                code,
                message: detail,
            })
        }
    }
}

fn read_capped(reader: &mut impl Read, cap: usize) -> std::io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    let mut buffer = [0u8; 16384];
    let mut truncated = false;
    loop {
        let count = reader.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        let available = cap.saturating_sub(bytes.len()).min(count);
        bytes.extend_from_slice(&buffer[..available]);
        truncated |= available < count;
    }
    if truncated {
        return Err(std::io::Error::other("Git output exceeds the safety limit"));
    }
    Ok(bytes)
}
