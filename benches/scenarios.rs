use std::{
    path::PathBuf,
    process::Command,
    thread,
    time::{Duration, Instant},
};

fn main() {
    let executable = std::env::var_os("CODELORE_BENCH_EXE")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("target/release/codelore.exe"));
    if !executable.is_file() {
        eprintln!("Build the release executable first: cargo build --release --locked");
        return;
    }
    let run_count = std::env::var("CODELORE_BENCH_RUNS")
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(20);
    let mut measurements = Vec::new();
    for index in 0..run_count {
        let profile = tempfile::tempdir().expect("temporary benchmark profile");
        let ready = profile.path().join("ready.txt");
        let started = Instant::now();
        let mut command = Command::new(&executable);
        command
            .env("CODELORE_CONFIG_DIR", profile.path())
            .env("CODELORE_STARTUP_MARKER", &ready);
        codelore::platform::process::configure(&mut command);
        let mut child = command.spawn().expect("launch CodeLore");
        while !ready.exists() && started.elapsed() < Duration::from_secs(10) {
            if child.try_wait().expect("check CodeLore").is_some() {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        let elapsed = started.elapsed().as_millis();
        if !ready.exists() {
            let _ = child.kill();
            let _ = child.wait();
            panic!("CodeLore did not render its first frame");
        }
        thread::sleep(Duration::from_millis(250));
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::System::ProcessStatus::{
                GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
            };
            let mut counters: PROCESS_MEMORY_COUNTERS_EX = unsafe { std::mem::zeroed() };
            let size = std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
            counters.cb = size;
            let ok = unsafe {
                GetProcessMemoryInfo(
                    child.as_raw_handle() as _,
                    (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX)
                        .cast::<PROCESS_MEMORY_COUNTERS>(),
                    size,
                )
            };
            if ok != 0 {
                println!(
                    "run {}: {} ms, working set {:.1} MiB, private {:.1} MiB",
                    index + 1,
                    elapsed,
                    counters.WorkingSetSize as f64 / 1048576.0,
                    counters.PrivateUsage as f64 / 1048576.0
                );
            }
        }
        let _ = child.kill();
        let _ = child.wait();
        measurements.push(elapsed);
    }
    measurements.sort_unstable();
    println!(
        "startup p95: {} ms",
        measurements[(measurements.len() * 95).div_ceil(100) - 1]
    );
    println!(
        "EXE: {:.1} MiB",
        std::fs::metadata(executable)
            .expect("executable metadata")
            .len() as f64
            / 1048576.0
    );
}
