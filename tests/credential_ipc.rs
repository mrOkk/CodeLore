use codelore::{git::runner::CancellationToken, platform::credentials::CredentialBroker};
use std::{
    io::{Read, Write},
    net::TcpStream,
    process::Command,
    sync::Arc,
    time::Duration,
};
#[test]
fn credential_is_returned_only_to_authenticated_local_client() {
    let (tx, rx) = crossbeam_channel::bounded(2);
    let broker = CredentialBroker::new(tx, Arc::new(|| {}));
    let mut command = Command::new("git");
    let _session = broker
        .configure(&mut command, CancellationToken::default())
        .unwrap();
    let env = command
        .get_envs()
        .filter_map(|(k, v)| {
            v.map(|v| {
                (
                    k.to_string_lossy().into_owned(),
                    v.to_string_lossy().into_owned(),
                )
            })
        })
        .collect::<std::collections::HashMap<_, _>>();
    let port = env["CODELORE_ASKPASS_PORT"].parse::<u16>().unwrap();
    let nonce = env["CODELORE_ASKPASS_NONCE"].clone();
    let helper = std::thread::spawn(move || {
        let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
        for field in [nonce.as_bytes(), b"Password for test"] {
            stream
                .write_all(&(field.len() as u32).to_le_bytes())
                .unwrap();
            stream.write_all(field).unwrap();
        }
        let mut size = [0; 4];
        stream.read_exact(&mut size).unwrap();
        let mut secret = vec![0; u32::from_le_bytes(size) as usize];
        stream.read_exact(&mut secret).unwrap();
        secret
    });
    let prompt = rx.recv_timeout(Duration::from_secs(5)).unwrap();
    assert_eq!(prompt.prompt, "Password for test");
    prompt.reply.send(Some("fixture-secret".into())).unwrap();
    assert_eq!(helper.join().unwrap(), b"fixture-secret");
}
