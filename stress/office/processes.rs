//! Eight OS processes share only the directory and file-based rendezvous.
//! Keep the workers alive across rounds, but open new documents and databases.
use super::{
    measure::{Sample, memory},
    race,
};
use office_core::stress_hooks;
use serde_json::json;
use std::{
    env, fs,
    io::{self, BufRead, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    thread,
    time::{Duration, Instant},
};

const WORKERS: usize = 8;

fn wait_for(ready: impl Fn() -> bool) {
    let start = Instant::now();
    while !ready() {
        assert!(
            start.elapsed() < Duration::from_secs(10),
            "process rendezvous timeout"
        );
        thread::sleep(Duration::from_millis(1));
    }
}

fn child(i: usize) {
    for (round, line) in io::stdin().lock().lines().enumerate() {
        let path = PathBuf::from(line.unwrap());
        let root = path.clone();
        let ok = thread::spawn(move || {
            let signals = root.clone();
            stress_hooks::install(move |point| {
                if i == 0 && point == "editor-checked" {
                    fs::write(signals.join("checked"), []).unwrap();
                    wait_for(|| signals.join("committed").exists());
                }
            });
            fs::write(root.join(format!("ready-{i}")), []).unwrap();
            wait_for(|| root.join("go").exists());
            if i != 0 {
                wait_for(|| root.join("checked").exists());
            }
            race::pause(round + 1, i);
            let ok = race::save(&root, i);
            if ok {
                fs::write(root.join("committed"), []).unwrap();
            }
            ok
        })
        .join()
        .unwrap();
        let tmp = path.join(format!("result-{i}.tmp"));
        fs::write(&tmp, format!("{} {}", u8::from(ok), memory("VmHWM:"))).unwrap();
        fs::rename(tmp, path.join(format!("result-{i}"))).unwrap();
    }
}

fn all(root: &Path, prefix: &str) -> bool {
    (0..WORKERS).all(|i| root.join(format!("{prefix}-{i}")).is_file())
}

#[test]
fn eight_processes() {
    if let Ok(value) = env::var("OFFICE_STRESS_CHILD") {
        child(value.parse().unwrap());
        return;
    }
    let mut workers: Vec<_> = (0..WORKERS)
        .map(|i| {
            Command::new(env::current_exe().unwrap())
                .args([
                    "--exact",
                    "stress::processes::eight_processes",
                    "--nocapture",
                ])
                .env("OFFICE_STRESS_CHILD", i.to_string())
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .unwrap()
        })
        .collect();
    let pids: Vec<_> = workers.iter().map(|p| p.id()).collect();
    for n in 1..=200 {
        let sample = Sample::begin("process_save", "process", 10);
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        race::setup_document(root);
        for p in &mut workers {
            writeln!(p.stdin.as_mut().unwrap(), "{}", root.display()).unwrap();
        }
        wait_for(|| all(root, "ready"));
        fs::write(root.join("go"), []).unwrap();
        wait_for(|| all(root, "result"));
        let mut winners = Vec::new();
        let mut peaks = Vec::new();
        for i in 0..WORKERS {
            let result = fs::read_to_string(root.join(format!("result-{i}"))).unwrap();
            let (status, peak) = result.split_once(' ').unwrap();
            match status {
                "1" => winners.push(i),
                "0" => (),
                _ => panic!("invalid worker result"),
            }
            peaks.push(peak.parse::<u64>().unwrap());
        }
        assert_eq!(winners.len(), 1);
        let size = race::check_document(root, winners[0]);
        assert!(root.join("checked").exists());
        dir.close().unwrap();
        sample.finish(
            size,
            json!({"iteration":n,"pids":pids,"child_peak_rss_bytes":peaks,
            "successes":1,"conflicts":7,"winner":winners[0],"hook":"editor-checked"}),
        );
    }
    for mut p in workers {
        drop(p.stdin.take());
        assert!(p.wait().unwrap().success());
    }
}
