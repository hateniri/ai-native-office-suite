//! Independent connections, one real registry per temporary workspace.
use super::DOC;
use crate::{actor::Actor, plugins, signing, workflow, workspace::Workspace};
use office_core::{
    load,
    snapshot::{self, Snapshot, digest},
};
use rusqlite::{Connection, params};
use serde_json::{Value, json};
use std::{fs, path::Path, sync::OnceLock};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Store {
    Plugins,
    Workflow,
    Signing,
}

const FINAL: &str = "01KBY400000000000000000201";
const FLOW: &str = "01KBY400000000000000000202";

fn manifest(i: usize) -> Value {
    let id = if i.is_multiple_of(2) {
        "Review"
    } else {
        "review"
    };
    json!({"plugin_id":id,"version":format!("1.0.{i}"),"tools":[{
        "name":format!("plugin.{id}.outline"),"description":format!("Test {i}"),
        "read_only":true,"destructive":false,
        "inputSchema":{"type":"object","properties":{},"additionalProperties":false},
        "outputSchema":{"type":"object"},
        "contract":{"errors":"mcp","audit":"host","confirmation":"none","base_revision":"none"}
    }]})
}

pub fn setup(store: Store, root: &Path, count: usize) {
    match store {
        Store::Plugins => {
            let inbox = root.join(".office-plugin-inbox");
            fs::create_dir(&inbox).unwrap();
            for i in 0..count {
                fs::write(inbox.join(format!("{i}.json")), manifest(i).to_string()).unwrap();
            }
        }
        Store::Workflow => {
            fs::write(root.join("source.jmd"), DOC).unwrap();
        }
        Store::Signing => {
            // Seed a completed local finalization. Nothing is sent or signed.
            static PDF: OnceLock<Vec<u8>> = OnceLock::new();
            let pdf = PDF.get_or_init(|| office_pdf::render(&load(DOC).unwrap()).unwrap().0);
            let hash = format!("sha256:{}", digest(pdf));
            let file = format!("{FINAL}.pdf");
            fs::write(root.join(&file), pdf).unwrap();
            let path = root.join("source.jmd");
            fs::write(&path, DOC).unwrap();
            drop(Snapshot::open(&path, true).unwrap());
            let db = Connection::open(root.join(snapshot::STATE_FILE)).unwrap();
            workflow::store::initialize(&db).unwrap();
            workflow::store::initialize_finalizations(&db).unwrap();
            let state = json!({"graph_id":"finalize","status":"completed","result":{
                "outcome":"finalized","finalized_id":FINAL,"document_id":load(DOC).unwrap().id(),
                "pdf_hash":hash,"path":file,"revision":1,"pages":1}});
            db.execute(
                "INSERT INTO workflow_checkpoints VALUES(?1,'source.jmd',?2)",
                params![FLOW, state.to_string()],
            )
            .unwrap();
            db.execute(
                "INSERT INTO finalized_pdfs VALUES(?1,?2,'seed',?3,?4,1)",
                params![FLOW, FINAL, hash, pdf],
            )
            .unwrap();
        }
    }
}

pub fn register(store: Store, root: &Path, i: usize) -> bool {
    let actor: Actor =
        serde_json::from_value(json!({"id":"user:test","document_access":"edit"})).unwrap();
    if store == Store::Plugins {
        let v = plugins::manage(
            root,
            &actor,
            plugins::REGISTER,
            json!({"manifest":format!("{i}.json")}),
        )
        .unwrap();
        if v["ok"] == true {
            assert_eq!(v["version"], manifest(i)["version"]);
            return true;
        }
        assert_eq!(v["error"]["code"], "validation_failed", "{v}");
        assert_eq!(v["error"]["details"]["reason"], "duplicate_plugin", "{v}");
        return false;
    }
    let ws = Workspace::new(root).unwrap();
    let response = match store {
        Store::Workflow => workflow::call(
            &ws,
            &actor,
            "workflow_start",
            &json!({
                "path":"source.jmd","base_revision":1,"idempotency_key":"same-key","workflow":"approval",
                "params":{"steps":[{"step_id":"first","title":format!("case-{i}"),"assignees":["user:review"]}]}
            }),
        ),
        Store::Signing => signing::prepare(
            &ws,
            &actor,
            "signing_prepare",
            &json!({
                "finalized_id":FINAL,"base_revision":1,"idempotency_key":"same-key",
                "message":format!("case-{i}"),"signers":[{"actor":"user:review","name":"Test","email":"test@example.invalid"}]
            }),
        ),
        Store::Plugins => unreachable!(),
    };
    match response {
        Ok(v) => {
            assert_eq!(v["ok"], true, "{v}");
            true
        }
        Err(e) => {
            assert_eq!(e["error"]["code"], "validation_failed", "{e}");
            assert_eq!(
                e["error"]["details"]["issues"][0]["location"], "/idempotency_key",
                "{e}"
            );
            false
        }
    }
}

pub fn check(store: Store, root: &Path, winner: usize) -> usize {
    let (file, table, field) = match store {
        Store::Plugins => (".office-plugin-registry.sqlite3", "plugins", "manifest"),
        Store::Workflow => (snapshot::STATE_FILE, "workflow_checkpoints", "state"),
        Store::Signing => (".office-signing.sqlite3", "signing_envelopes", "state"),
    };
    let db = Connection::open(root.join(file)).unwrap();
    assert_eq!(
        db.query_row("PRAGMA integrity_check", [], |r| r.get::<_, String>(0))
            .unwrap(),
        "ok"
    );
    let count = |name: &str| {
        db.query_row(&format!("SELECT COUNT(*) FROM {name}"), [], |r| {
            r.get::<_, usize>(0)
        })
        .unwrap()
    };
    assert_eq!(count(table), 1);
    let raw: String = db
        .query_row(&format!("SELECT {field} FROM {table}"), [], |r| r.get(0))
        .unwrap();
    let state: Value = serde_json::from_str(&raw).unwrap();
    if store == Store::Plugins {
        assert_eq!(state, manifest(winner));
        assert_eq!(plugins::published(root).unwrap().tools.len(), 1);
    } else {
        assert_eq!(count("receipts"), 1);
        let reply: String = db
            .query_row(
                "SELECT result FROM receipts WHERE key='same-key'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        let reply: Value = serde_json::from_str(&reply).unwrap();
        let marker = format!("case-{winner}");
        if store == Store::Workflow {
            assert_eq!(state["steps"][0]["title"], marker);
            assert_eq!(state["workflow_id"], reply["workflow_id"]);
            assert_eq!(state["steps"], reply["steps"]);
            assert!(count("workflow_events") > 0);
        } else {
            assert_eq!(state["message"], marker);
            assert_eq!(state["signing_id"], reply["signing_id"]);
            assert_eq!(state["finalized_id"], FINAL);
            assert_eq!(count("signing_events"), 1);
            // The envelope enrolls its creator and its one distinct signer.
            assert_eq!(count("signing_participants"), 2);
            let actors: String = db.query_row(
                "SELECT group_concat(actor, ',') FROM (SELECT actor FROM signing_participants ORDER BY actor)",
                [], |r| r.get(0)).unwrap();
            assert_eq!(actors, "user:review,user:test");
        }
        assert_eq!(fs::read(root.join("source.jmd")).unwrap(), DOC);
    }
    raw.len()
}
