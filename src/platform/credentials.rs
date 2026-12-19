use crate::git::{redaction::redact, runner::CancellationToken};
use crossbeam_channel::{Sender, bounded};
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    process::Command,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

pub struct CredentialPrompt {
    pub prompt: String,
    pub reply: Sender<Option<String>>,
}
#[derive(Clone)]
pub struct CredentialBroker {
    tx: Sender<CredentialPrompt>,
    wake: Arc<dyn Fn() + Send + Sync>,
}
impl CredentialBroker {
    pub fn new(tx: Sender<CredentialPrompt>, wake: Arc<dyn Fn() + Send + Sync>) -> Self {
        Self { tx, wake }
    }
    pub fn configure(
        &self,
        command: &mut Command,
        cancellation: CancellationToken,
    ) -> io::Result<AskPassSession> {
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let mut random = [0u8; 32];
        getrandom::fill(&mut random).map_err(io::Error::other)?;
        let nonce = random
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let executable = std::env::current_exe()?;
        command
            .env("CODELORE_ASKPASS_PORT", address.port().to_string())
            .env("CODELORE_ASKPASS_NONCE", &nonce);
        if std::env::var_os("GIT_ASKPASS").is_none() {
            command.env("GIT_ASKPASS", &executable);
        }
        if std::env::var_os("SSH_ASKPASS").is_none() {
            command
                .env("SSH_ASKPASS", &executable)
                .env("SSH_ASKPASS_REQUIRE", "force");
        }
        let stopped = Arc::new(AtomicBool::new(false));
        let flag = stopped.clone();
        let tx = self.tx.clone();
        let wake = self.wake.clone();
        std::thread::spawn(move || {
            while !flag.load(Ordering::Acquire) && !cancellation.is_cancelled() {
                match listener.accept() {
                    Ok((mut stream, _)) => {
                        let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                        let _ = stream.set_write_timeout(Some(Duration::from_secs(3)));
                        let Ok(received) = read_field(&mut stream, 128) else {
                            continue;
                        };
                        if received != nonce.as_bytes() {
                            continue;
                        }
                        let Ok(prompt) = read_field(&mut stream, 4096) else {
                            continue;
                        };
                        let (reply, answer) = bounded(1);
                        if tx
                            .try_send(CredentialPrompt {
                                prompt: redact(&String::from_utf8_lossy(&prompt)),
                                reply,
                            })
                            .is_err()
                        {
                            let _ = stream.write_all(&u32::MAX.to_be_bytes());
                            continue;
                        }
                        wake();
                        let response = loop {
                            if flag.load(Ordering::Acquire) || cancellation.is_cancelled() {
                                break None;
                            }
                            match answer.recv_timeout(Duration::from_millis(100)) {
                                Ok(value) => break value,
                                Err(crossbeam_channel::RecvTimeoutError::Disconnected) => {
                                    break None;
                                }
                                Err(_) => {}
                            }
                        };
                        if let Some(secret) =
                            response.filter(|s| s.len() <= 4096 && !s.contains(['\n', '\r', '\0']))
                        {
                            let _ = write_field(&mut stream, secret.as_bytes());
                        } else {
                            let _ = stream.write_all(&u32::MAX.to_le_bytes());
                        }
                    }
                    Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(30))
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(AskPassSession { stopped })
    }
}
pub struct AskPassSession {
    stopped: Arc<AtomicBool>,
}
impl Drop for AskPassSession {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
    }
}
fn write_field(stream: &mut TcpStream, bytes: &[u8]) -> io::Result<()> {
    stream.write_all(&(bytes.len() as u32).to_le_bytes())?;
    stream.write_all(bytes)
}
fn read_field(stream: &mut TcpStream, limit: usize) -> io::Result<Vec<u8>> {
    let mut length = [0u8; 4];
    stream.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > limit {
        return Err(io::Error::other("Invalid credential response"));
    }
    let mut bytes = vec![0; length];
    stream.read_exact(&mut bytes)?;
    Ok(bytes)
}
pub fn helper_if_requested() -> Option<i32> {
    let port = std::env::var("CODELORE_ASKPASS_PORT").ok()?;
    let nonce = std::env::var("CODELORE_ASKPASS_NONCE").ok()?;
    let prompt = std::env::args().nth(1).unwrap_or_default();
    let result = (|| -> io::Result<()> {
        let port = port.parse::<u16>().map_err(io::Error::other)?;
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        write_field(&mut stream, nonce.as_bytes())?;
        write_field(&mut stream, prompt.as_bytes())?;
        let secret = read_field(&mut stream, 4096)?;
        let mut stdout = io::stdout().lock();
        stdout.write_all(&secret)?;
        stdout.write_all(b"\n")?;
        stdout.flush()
    })();
    Some(if result.is_ok() { 0 } else { 1 })
}
