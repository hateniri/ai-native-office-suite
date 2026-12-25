use serde_json::{Value, json};
use std::{
    env, fs,
    io::Write,
    process,
    sync::mpsc::{self, RecvTimeoutError},
    thread,
    time::{Duration, Instant},
};

fn load() -> f64 {
    fs::read_to_string("/proc/loadavg")
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .parse()
        .unwrap()
}

pub fn memory(field: &str) -> u64 {
    let status = fs::read_to_string("/proc/self/status").unwrap();
    let value = status
        .lines()
        .find_map(|line| line.strip_prefix(field))
        .unwrap();
    value
        .split_whitespace()
        .next()
        .unwrap()
        .parse::<u64>()
        .unwrap()
        * 1024
}

pub struct Sample {
    id: String,
    phase: &'static str,
    started: chrono::DateTime<chrono::Utc>,
    timer: Instant,
    before: f64,
    start_rss_bytes: u64,
    cancel: Option<mpsc::Sender<()>>,
}

impl Sample {
    pub fn begin(id: &str, phase: &'static str, timeout: u64) -> Self {
        // Waiting for a quiet machine is outside the individual watchdog.
        let before = loop {
            let value = load();
            if value < 16.0 {
                break value;
            }
            thread::sleep(Duration::from_secs(5));
        };
        let start_rss_bytes = memory("VmRSS:");
        let started = chrono::Utc::now();
        let timer = Instant::now();
        let cancel = (timeout > 0).then(|| {
            let (tx, rx) = mpsc::channel();
            let name = id.to_owned();
            thread::spawn(move || {
                if let Err(RecvTimeoutError::Timeout) =
                    rx.recv_timeout(Duration::from_secs(timeout))
                {
                    eprintln!("{name}: watchdog expired after {timeout}s");
                    process::exit(124);
                }
            });
            tx
        });
        Self {
            id: id.into(),
            phase,
            started,
            timer,
            before,
            start_rss_bytes,
            cancel,
        }
    }
    pub fn finish(self, bytes: usize, details: Value) -> (f64, u64) {
        let seconds = self.timer.elapsed().as_secs_f64();
        drop(self.cancel);
        let peak = memory("VmHWM:");
        let row = json!({
            "case": self.id, "phase": self.phase, "seconds": seconds,
            "start_rss_bytes": self.start_rss_bytes,
            "peak_rss_bytes": peak, "output_bytes": bytes, "load1_before": self.before,
            "load1_after": load(), "commit": env::var("OFFICE_STRESS_COMMIT").unwrap(),
            "started_at": self.started, "details": details
        });
        let mut file = fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(env::var_os("OFFICE_STRESS_LOG").unwrap())
            .unwrap();
        writeln!(file, "{row}").unwrap();
        (seconds, peak)
    }
}
