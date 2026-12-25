use super::{
    DOC,
    measure::Sample,
    stores::{self, Store},
};
use office_core::{
    CommonEdit, FileEdit, load,
    snapshot::{self, Snapshot, digest},
    stress_hooks,
};
use office_web::{Editor, Library, SaveRequest};
use rusqlite::Connection;
use serde_json::json;
use std::{
    fs,
    path::Path,
    sync::{Arc, Barrier, Condvar, Mutex},
    thread,
    time::Duration,
};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Scenario {
    Register(Store),
    Copy,
    Rename,
    Save,
    Publish,
    Pdf,
}

impl Scenario {
    fn checked(self) -> &'static str {
        match self {
            Self::Register(Store::Plugins) => "plugin-checked",
            Self::Register(Store::Workflow) => "workflow-checked",
            Self::Register(Store::Signing) => "signing-checked",
            Self::Copy => "library-checked",
            Self::Rename => "transfer-checked",
            Self::Save => "editor-checked",
            Self::Publish | Self::Pdf => "publish-checked",
        }
    }
    fn contender(self) -> &'static str {
        match self {
            Self::Register(Store::Plugins) => "plugin-enter",
            Self::Register(Store::Signing) => "signing-enter",
            Self::Pdf => "read-snapshot",
            Self::Save => "committed",
            _ => "directory-enter",
        }
    }
}

// A contender cannot commit while the first transaction owns the lock.
// Meet at its lock attempt instead. The unprotected editor revision check
// can wait until another writer has actually committed.
#[derive(Default)]
struct Schedule {
    stage: Mutex<u8>,
    changed: Condvar,
}
impl Schedule {
    fn wait(&self, stage: u8) {
        let lock = self.stage.lock().unwrap();
        drop(self.changed.wait_while(lock, |n| *n < stage).unwrap());
    }
    fn advance(&self, stage: u8) {
        let mut lock = self.stage.lock().unwrap();
        *lock = (*lock).max(stage);
        self.changed.notify_all();
    }
    fn reach(&self, scenario: Scenario, first: bool, point: &str) {
        if first && point == scenario.checked() {
            self.advance(1);
            self.wait(2);
        } else if !first && point == scenario.contender() {
            self.advance(2);
        }
    }
}

pub fn pause(round: usize, i: usize) {
    let seed = 115u64
        .wrapping_add((round as u64) << 16)
        .wrapping_add(i as u64);
    let ms = seed.wrapping_mul(6364136223846793005).rotate_left(13) % 6;
    thread::sleep(Duration::from_millis(ms));
}

pub fn save(root: &Path, i: usize) -> bool {
    let editor = Editor::open(&root.join("source.jmd")).unwrap();
    let req = SaveRequest {
        base_revision: digest(DOC),
        edits: vec![FileEdit::Common(CommonEdit::SetTitle {
            title: format!("writer-{i}"),
        })],
    };
    match editor.save(&req) {
        Ok(v) => {
            assert_ne!(v.revision, req.base_revision);
            true
        }
        Err(err) => {
            assert_eq!(err.status, 409, "{err}");
            false
        }
    }
}

pub fn setup_document(root: &Path) {
    let path = root.join("source.jmd");
    fs::write(&path, DOC).unwrap();
    let snap = Snapshot::open(&path, true).unwrap();
    assert_eq!(snap.revision, 1);
}

pub fn check_document(root: &Path, winner: usize) -> usize {
    let path = root.join("source.jmd");
    let bytes = fs::read(&path).unwrap();
    assert_eq!(
        load(&bytes).unwrap().meta().title,
        format!("writer-{winner}")
    );
    // Check the persisted database before opening another snapshot could recover it.
    let db = Connection::open(root.join(snapshot::STATE_FILE)).unwrap();
    let (rows, rev, hash): (usize, usize, String) = db
        .query_row("SELECT count(*),rev,raw FROM snapshots", [], |r| {
            Ok((r.get(0)?, r.get(1)?, r.get(2)?))
        })
        .unwrap();
    assert_eq!((rows, rev, hash), (1, 2, digest(&bytes)));
    assert_eq!(
        db.query_row("SELECT count(*) FROM pending", [], |r| r.get::<_, usize>(0))
            .unwrap(),
        0
    );
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    assert_eq!(Snapshot::open(&path, true).unwrap().bytes, bytes);
    bytes.len()
}

fn setup(scenario: Scenario, root: &Path, threads: usize) {
    match scenario {
        Scenario::Register(store) => stores::setup(store, root, threads),
        Scenario::Copy => fs::write(root.join("source.jmd"), DOC).unwrap(),
        Scenario::Rename => {
            for i in 0..threads {
                fs::write(
                    root.join(format!("candidate-{i}.jmd")),
                    String::from_utf8(DOC.to_vec())
                        .unwrap()
                        .replace("試作記録", &format!("writer-{i}")),
                )
                .unwrap();
            }
        }
        _ => setup_document(root),
    }
}

fn library(scenario: Scenario, root: &Path, i: usize) -> bool {
    let lib = Library::open(root).unwrap();
    let result = if scenario == Scenario::Copy {
        let editor = lib.editor("source.jmd").unwrap();
        lib.copy(
            &editor,
            &serde_json::from_value(json!({"name":"taken","base_revision":digest(DOC),
            "edits":[{"op":"set_title","title":format!("writer-{i}")}]}))
            .unwrap(),
        )
        .map(|r| r.name)
    } else {
        lib.rename(
            &serde_json::from_value(
                json!({"name":format!("candidate-{i}.jmd"),"new_name":"taken"}),
            )
            .unwrap(),
        )
    };
    match result {
        Ok(name) => {
            assert_eq!(name, "taken.jmd");
            true
        }
        Err(err) => {
            assert_eq!(err.status, 409, "{err}");
            false
        }
    }
}

fn compete(scenario: Scenario, root: &Path, i: usize, schedule: &Schedule) -> (bool, usize) {
    match scenario {
        Scenario::Register(store) => (stores::register(store, root, i), 0),
        Scenario::Copy | Scenario::Rename => (library(scenario, root, i), 0),
        Scenario::Pdf if i != 0 => {
            let bytes = fs::read(root.join("source.jmd")).unwrap();
            let doc = load(&bytes).unwrap();

            if bytes != DOC {
                assert_eq!(doc.meta().title, "writer-0");
                assert_eq!(office_core::save(&doc, doc.save_mode()).unwrap(), bytes);
            }
            if i == 1 {
                // This reader has loaded a complete revision while publication
                // is paused. Let the writer proceed concurrently with render.
                schedule.reach(scenario, false, "read-snapshot");
                let (pdf, pages) = office_pdf::render(&doc).unwrap();
                assert!(
                    pdf.starts_with(b"%PDF-")
                        && pdf.trim_ascii_end().ends_with(b"%%EOF")
                        && pages > 0
                );
                (false, pdf.len())
            } else {
                (false, 0)
            }
        }
        _ => {
            let ok = save(root, i);
            if ok {
                schedule.reach(scenario, i == 0, "committed");
            }
            (ok, 0)
        }
    }
}

fn race(name: &str, scenario: Scenario, threads: usize, rounds: usize) {
    for n in 1..=rounds {
        let sample = Sample::begin(name, "race", 10);
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        setup(scenario, root, threads);
        let gate = Arc::new(Schedule::default());
        let barrier = Barrier::new(threads);
        let results = thread::scope(|scope| {
            let handles: Vec<_> = (0..threads)
                .map(|i| {
                    let schedule = gate.clone();
                    let hook = schedule.clone();
                    let start = &barrier;
                    scope.spawn(move || {
                        stress_hooks::install(move |point| hook.reach(scenario, i == 0, point));
                        start.wait();
                        if i != 0 {
                            schedule.wait(1);
                        }
                        pause(n, i);
                        compete(scenario, root, i, &schedule)
                    })
                })
                .collect();
            handles
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect::<Vec<_>>()
        });
        assert_eq!(*gate.stage.lock().unwrap(), 2);
        let winners: Vec<_> = results
            .iter()
            .enumerate()
            .filter_map(|(i, (ok, _))| ok.then_some(i))
            .collect();
        assert_eq!(winners.len(), 1);
        let winner = winners[0];
        let pdf_bytes: usize = results.iter().map(|r| r.1).sum();
        let bytes = match scenario {
            Scenario::Register(store) => stores::check(store, root, winner),
            Scenario::Copy | Scenario::Rename => {
                let data = fs::read(root.join("taken.jmd")).unwrap();
                assert_eq!(
                    load(&data).unwrap().meta().title,
                    format!("writer-{winner}")
                );
                if scenario == Scenario::Rename {
                    for i in 0..threads {
                        assert_eq!(
                            root.join(format!("candidate-{i}.jmd")).exists(),
                            i != winner
                        );
                    }
                } else {
                    assert_eq!(fs::read(root.join("source.jmd")).unwrap(), DOC);
                }
                data.len()
            }
            _ => check_document(root, winner),
        };
        dir.close().unwrap();
        sample.finish(bytes+pdf_bytes,json!({"iteration":n,"threads":threads,"hook":scenario.checked(),
            "contender":scenario.contender(),"successes":1,"conflicts":if scenario==Scenario::Pdf {0}else{threads-1},
            "winner":winner,"pdf_bytes":pdf_bytes}));
    }
}

macro_rules! scenario {
    ($test:ident,$op:expr,$threads:literal,$rounds:literal) => {
        #[test]
        fn $test() {
            race(stringify!($test), $op, $threads, $rounds);
        }
    };
}
scenario!(plugins, Scenario::Register(Store::Plugins), 8, 1000);
scenario!(workflow, Scenario::Register(Store::Workflow), 8, 1000);
scenario!(signing, Scenario::Register(Store::Signing), 8, 1000);
scenario!(plugins32, Scenario::Register(Store::Plugins), 32, 100);
scenario!(workflow32, Scenario::Register(Store::Workflow), 32, 100);
scenario!(signing32, Scenario::Register(Store::Signing), 32, 100);
scenario!(library_copy, Scenario::Copy, 8, 1000);
scenario!(library_rename, Scenario::Rename, 8, 1000);
scenario!(editor_save, Scenario::Save, 8, 1000);
scenario!(snapshot_publish, Scenario::Publish, 8, 1000);
scenario!(save_pdf_read, Scenario::Pdf, 8, 1000);
