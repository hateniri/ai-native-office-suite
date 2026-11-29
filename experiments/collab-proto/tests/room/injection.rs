use super::*;
use collab_proto::integration::room::{
    Grant,
    delivery::Route,
    injection::{Access, InjectionSession},
};
use office_core::Sheet;
use std::{
    io::{BufRead, BufReader, Write},
    process::Stdio,
};

const TOKEN: &str = "local-trial-only-8f2adb17";
fn policy(room: &Room, writer: Grant, edit: bool, acknowledge: bool) -> Access {
    Access {
        room: room.id(),
        writer,
        token_sha256: digest(TOKEN.as_bytes()),
        edit,
        acknowledge,
    }
}
fn participants() -> [Device; 3] {
    [device(1, 1), device(2, 2), device(8, 3)]
}
fn rpc(id: u32, name: &str, args: Value) -> Vec<u8> {
    serde_json::to_vec(&json!({"jsonrpc":"2.0","id":id,"method":"tools/call",
        "params":{"name":format!("collab_trial_{name}"),"arguments":args}}))
    .unwrap()
}
fn ok(session: &mut InjectionSession, call: &[u8]) -> Value {
    let out = session.call(TOKEN, call);
    assert!(out["error"].is_null(), "{out}");
    out["result"]["structuredContent"].clone()
}
fn splice_call(operation: Id, id: Id, text: &str) -> Vec<u8> {
    rpc(
        1,
        "splice",
        json!({"operation":operation,"block":id,"at":0,"delete":0,"text":text}),
    )
}
fn merge_live(session: &mut InjectionSession, humans: &mut [Peer]) {
    // The same dedicated agent writer continues receiving human edits between
    // RPCs. Neither human gets access to the agent's credential or checkpoint.
    for h in humans.iter() {
        let route = Route::issue(h, session.peer()).unwrap();
        let request = route.request(session.peer()).unwrap();
        let response = route.response(h, &mut request.as_slice()).unwrap();
        session.deliver(&route, &mut response.as_slice()).unwrap();
    }
    for h in humans {
        let delta = session.peer().delta_for(&h.cursor().unwrap()).unwrap();
        h.receive(&delta).unwrap();
    }
}

#[test]
fn live_agent_text_and_deletion_match_human_rules_with_distinct_receipts_and_inboxes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("external");
    let (room, mut p) = Room::jmd(SEED, &participants()).unwrap();
    let (_, mut native) = copies(&room, &mut p, dir.path());
    let mut writer = p.pop().unwrap();
    let grant = writer.writer();
    writer.checkpoint(&path).unwrap();
    let mut session =
        InjectionSession::open(&room, &path, policy(&room, grant, true, true)).unwrap();
    let (a, b) = (seed_blocks()[0].id, seed_blocks()[1].id);
    let (first, second, read) = (block_id(8, 1), block_id(8, 2), block_id(8, 3));
    for humans in [&mut p, &mut native] {
        humans[0].edit_jmd(&Op::Delete { id: a }).unwrap();
        humans[1].edit_jmd(&splice(a, 0, 0, "人")).unwrap();
        humans[1].edit_jmd(&splice(b, 0, 0, "端末")).unwrap();
    }
    native[2].edit_jmd(&splice(a, 0, 0, "外部")).unwrap();
    native[2].edit_jmd(&Op::Delete { id: b }).unwrap();
    settle(&mut native);
    let add = splice_call(first, a, "外部");
    let r = ok(&mut session, &add);
    assert_eq!(r["receipt"]["writer"], json!(grant));
    assert_eq!(
        r["receipt"]["origin"],
        format!("agent:{}", grant.device.principal)
    );
    assert_eq!(r["receipt"]["edit_sequence"], 1);
    let del = rpc(2, "delete_block", json!({"operation":second,"block":b}));
    let deletion = ok(&mut session, &del);
    merge_live(&mut session, &mut p);
    let own = session.peer().inbox()[0];
    assert_eq!(own.id.block, b);
    assert_eq!(own.id.recipient, grant.slot);
    assert_eq!(deletion["receipt"]["edit_sequence"], own.id.delete_sequence);
    assert_eq!(p[0].inbox()[0].id.block, a);
    assert!(p[1].inbox().is_empty());
    assert_eq!(p[0].snapshot().unwrap(), canonical(&native));
    assert_eq!(p[0].snapshot().unwrap(), session.peer().snapshot().unwrap());
    assert_eq!(
        p[0].injection_receipt(3, first).unwrap().unwrap().writer,
        grant
    );
    assert_eq!(p[0].activity(a, 2).edits, 1);
    assert_eq!(p[0].activity(a, 3).edits, 1);
    let foreign = rpc(
        3,
        "mark_read",
        json!({"operation":read,"notice":p[0].inbox()[0].id}),
    );
    assert_eq!(session.call(TOKEN, &foreign)["error"]["code"], -32001);
    let ack = rpc(4, "mark_read", json!({"operation":read,"notice":own.id}));
    assert_eq!(
        session.call("other credential", &ack)["error"]["code"],
        -32001
    );
    assert!(!session.peer().inbox()[0].read);
    assert_eq!(ok(&mut session, &ack)["replayed"], false);
    assert_eq!(ok(&mut session, &ack)["replayed"], true);
    merge_live(&mut session, &mut p);
    assert!(session.peer().inbox()[0].read && !p[0].inbox()[0].read);
    assert_eq!(ok(&mut session, &add)["replayed"], true);
    assert!(p[0].injection_receipt(3, read).unwrap().is_some());
    println!(
        "inject jmd bytes={} sha={} authors=2,3 notice_writers=1,3 read=false,true",
        canonical(&native).len(),
        digest(&canonical(&native))
    );
}

#[test]
fn injected_cell_and_row_conflicts_preserve_typed_losers_actor_and_product_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("external");
    let Document::Sheet(book) = load(INVOICE).unwrap() else {
        unreachable!()
    };
    let Sheet::Table(t) = &book.sheets[0] else {
        unreachable!()
    };
    let (row, other, qty) = (t.rows[0].id, t.rows[1].id, t.columns[1].id);
    let (mut room, mut p) = Room::jsheet(INVOICE, t.id, &participants()).unwrap();
    let (_, mut native) = copies(&room, &mut p, dir.path());
    let mut agent = p.pop().unwrap();
    let grant = agent.writer();
    agent.checkpoint(&path).unwrap();
    let mut s = InjectionSession::open(&room, &path, policy(&room, grant, true, true)).unwrap();
    for peers in [&mut p, &mut native] {
        peers[0].edit_sheet(SheetEdit::DeleteRow(row)).unwrap();
        peers[1]
            .edit_sheet(SheetEdit::Cell {
                row,
                column: qty,
                value: json!(20),
            })
            .unwrap();
        peers[1]
            .edit_sheet(SheetEdit::Cell {
                row: other,
                column: qty,
                value: json!(7),
            })
            .unwrap();
    }
    native[2]
        .edit_sheet(SheetEdit::Cell {
            row,
            column: qty,
            value: json!(32),
        })
        .unwrap();
    native[2].edit_sheet(SheetEdit::DeleteRow(other)).unwrap();
    settle(&mut native);
    let op = block_id(8, 20);
    let change = rpc(
        1,
        "set_cell",
        json!({"operation":op,"row":row,"column":qty,"value":32}),
    );
    ok(&mut s, &change);
    ok(
        &mut s,
        &rpc(
            2,
            "delete_row",
            json!({"operation":block_id(8,21),"row":other}),
        ),
    );
    merge_live(&mut s, &mut p);
    let expected = canonical(&native);
    assert_eq!(s.peer().snapshot().unwrap(), expected);
    assert_eq!(canonical(&p), expected);
    let versions = p[0].versions(row, &qty.to_string());
    assert_eq!(versions, native[0].versions(row, &qty.to_string()));
    assert!(versions.iter().any(|v| v.at.actor == 2 && v.value == "20"));
    assert!(versions.iter().any(|v| v.at.actor == 3 && v.value == "32"));
    let Document::Sheet(merged) = load(&expected).unwrap() else {
        unreachable!()
    };
    let Sheet::Table(table) = &merged.sheets[0] else {
        unreachable!()
    };
    assert_eq!(
        table.rows.iter().find(|r| r.id == row).unwrap().cells[&qty.to_string()],
        32
    );
    assert_eq!(p[0].inbox()[0].id.block, row);
    assert_eq!(s.peer().inbox()[0].id.block, other);
    drop(s);
    p.push(room.resume(grant.device, &path).unwrap());
    let old_epoch = room.epoch();
    let archive = dir.path().join("group");
    room.compact(&mut p, &archive).unwrap();
    assert!(
        Room::recover_previous(&archive, old_epoch).unwrap().peers[0]
            .injection_receipt(3, op)
            .unwrap()
            .is_some()
    );
    p[2].checkpoint(&path).unwrap();
    let mut s = InjectionSession::open(&room, &path, policy(&room, grant, true, true)).unwrap();
    let checkpoint = fs::read(&path).unwrap();
    assert_eq!(ok(&mut s, &change)["replayed"], true);
    assert_eq!(checkpoint, fs::read(&path).unwrap());
    assert_eq!(s.peer().activity(row, 3).edits, 1);
    println!(
        "inject jsheet bytes={} sha={} versions={} winner=32 notice_writers=1,3",
        expected.len(),
        digest(&expected),
        versions.len()
    );
}

#[test]
fn denied_scopes_wrong_room_reused_request_ids_and_failed_publish_do_not_edit() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("checkpoint");
    let (room, mut p) = Room::jmd(SEED, &participants()).unwrap();
    let id = seed_blocks()[1].id;
    p[2].edit_jmd(&Op::Delete { id }).unwrap();
    p[0].edit_jmd(&splice(id, 0, 0, "復")).unwrap();
    settle(&mut p);
    let own = p[2].inbox()[0].id;
    let grant = p[2].writer();
    p[2].checkpoint(&path).unwrap();
    let initial = fs::read(&path).unwrap();
    let op = block_id(8, 7);
    let change = splice_call(op, id, "1");
    let ack = rpc(
        2,
        "mark_read",
        json!({"operation":block_id(8,8),"notice":own}),
    );
    let mut policy_wrong = policy(&room, grant, true, true);
    policy_wrong.room = block_id(9, 9);
    assert!(InjectionSession::open(&room, &path, policy_wrong).is_err());
    let mut wrong = policy(&room, grant, true, true);
    wrong.writer.slot = 1;
    assert!(InjectionSession::open(&room, &path, wrong).is_err());
    let mut viewer =
        InjectionSession::open(&room, &path, policy(&room, grant, false, false)).unwrap();
    assert_eq!(viewer.call(TOKEN, &change)["error"]["code"], -32001);
    assert_eq!(viewer.call(TOKEN, &ack)["error"]["code"], -32001);
    assert!(InjectionSession::open(&room, &path, policy(&room, grant, true, true)).is_err());
    drop(viewer);
    assert_eq!(initial, fs::read(&path).unwrap());
    let mut s = InjectionSession::open(&room, &path, policy(&room, grant, true, false)).unwrap();
    assert_eq!(s.call(TOKEN, &ack)["error"]["code"], -32001);
    assert_eq!(s.call("wrong", &change)["error"]["code"], -32001);
    assert_eq!(s.call("", &change)["error"]["code"], -32001);
    let mut spoof: Value = serde_json::from_slice(&change).unwrap();
    spoof["params"]["arguments"]["actor"] = json!(1);
    assert!(s.call(TOKEN, &serde_json::to_vec(&spoof).unwrap())["error"].is_object());
    assert!(
        s.call(
            TOKEN,
            &rpc(
                5,
                "set_cell",
                json!({"operation":op,"row":id,"column":id,"value":1})
            )
        )["error"]
            .is_object()
    );
    assert_eq!(fs::read(&path).unwrap(), initial);
    let before = s.peer().cursor().unwrap();
    let backup = tmp.path().join("old");
    fs::rename(&path, &backup).unwrap();
    fs::create_dir(&path).unwrap();
    assert!(s.call(TOKEN, &change)["error"].is_object());
    assert_eq!(s.peer().cursor().unwrap(), before);
    assert!(s.peer().injection_receipt(3, op).unwrap().is_none());
    fs::remove_dir(&path).unwrap();
    fs::rename(&backup, &path).unwrap();
    assert_eq!(ok(&mut s, &change)["replayed"], false);
    let committed = fs::read(&path).unwrap();
    assert!(s.call(TOKEN, &splice_call(op, id, "2"))["error"].is_object());
    assert_eq!(committed, fs::read(&path).unwrap());
}

#[test]
fn stdio_agent_retry_after_process_exit_changes_the_document_exactly_once() {
    let dir = tempfile::tempdir().unwrap();
    let (room, mut p) = Room::jmd(SEED, &participants()).unwrap();
    let (roster, path, acl) = (
        dir.path().join("roster"),
        dir.path().join("device"),
        dir.path().join("access"),
    );
    let grant = p[2].writer();
    room.checkpoint(&roster).unwrap();
    p[2].checkpoint(&path).unwrap();
    fs::write(
        &acl,
        serde_json::to_vec(&policy(&room, grant, true, true)).unwrap(),
    )
    .unwrap();
    let id = seed_blocks()[1].id;
    let mut call: Value =
        serde_json::from_slice(&splice_call(block_id(8, 9), id, "一度だけ")).unwrap();
    let mut receipts = vec![];
    for (index, token) in ["unauthorized", TOKEN, TOKEN].into_iter().enumerate() {
        let mut child = Command::new(env!("CARGO_BIN_EXE_collab-trial-inject"))
            .args([&roster, &path, &acl])
            .env("COLLAB_TRIAL_TOKEN", token)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        let mut out = BufReader::new(child.stdout.take().unwrap());
        call["id"] = json!(index + 1);
        writeln!(input, "{call}").unwrap();
        input.flush().unwrap();
        let mut line = String::new();
        out.read_line(&mut line).unwrap();
        assert!(!line.contains(token));
        let response: Value = serde_json::from_str(&line).unwrap();
        assert_eq!(response["id"], index + 1);
        if index == 0 {
            assert_eq!(response["error"]["code"], -32001);
        } else {
            let r = &response["result"]["structuredContent"];
            assert_eq!(r["replayed"], index == 2);
            receipts.push(r["receipt"].clone());
        }
        if index == 1 {
            child.kill().unwrap();
            assert!(!child.wait().unwrap().success());
        } else {
            drop(input);
            assert!(child.wait().unwrap().success());
        }
    }
    assert_eq!(receipts[0], receipts[1]);
    p[2] = room.resume(grant.device, &path).unwrap();
    settle(&mut p);
    assert_eq!(p[0].activity(id, 3).edits, 1);
    assert_eq!(
        String::from_utf8(canonical(&p))
            .unwrap()
            .matches("一度だけ")
            .count(),
        1
    );
}

#[test]
fn two_external_writers_can_use_the_same_operation_id_without_sharing_credentials_or_receipts() {
    let dir = tempfile::tempdir().unwrap();
    let (room, mut p) = Room::jmd(SEED, &participants()).unwrap();
    let block = seed_blocks()[0].id;
    let operation = block_id(8, 30);
    let request = splice_call(operation, block, "外");
    let paths = [dir.path().join("actor-two"), dir.path().join("actor-three")];
    for (index, path) in paths.iter().enumerate() {
        let peer = &mut p[index + 1];
        peer.checkpoint(path).unwrap();
        let grant = peer.writer();
        let token = format!("distinct-local-token-{}", grant.slot);
        let mut access = policy(&room, grant, true, false);
        access.token_sha256 = digest(token.as_bytes());
        let mut session = InjectionSession::open(&room, path, access).unwrap();
        assert_eq!(session.call(TOKEN, &request)["error"]["code"], -32001);
        assert_eq!(
            session.call(&token, &request)["result"]["structuredContent"]["replayed"],
            false
        );
        assert_eq!(
            session.call(&token, &request)["result"]["structuredContent"]["replayed"],
            true
        );
        drop(session);
        *peer = room.resume(grant.device, path).unwrap();
    }
    settle(&mut p);
    for slot in [2, 3] {
        let r = p[0].injection_receipt(slot, operation).unwrap().unwrap();
        assert_eq!(r.writer, room.assignment(slot).unwrap());
        assert_eq!(p[0].activity(block, slot).edits, 1);
    }
    assert!(String::from_utf8(canonical(&p)).unwrap().contains("外外"));
}

#[test]
fn real_stdio_cell_call_is_visible_to_an_editing_terminal_before_agent_exit() {
    let dir = tempfile::tempdir().unwrap();
    let Document::Sheet(book) = load(INVOICE).unwrap() else {
        unreachable!()
    };
    let Sheet::Table(table) = &book.sheets[0] else {
        unreachable!()
    };
    let (row, column) = (table.rows[0].id, table.columns[1].id);
    let (room, mut p) = Room::jsheet(INVOICE, table.id, &participants()).unwrap();
    let (roster, path, acl) = (
        dir.path().join("room"),
        dir.path().join("agent"),
        dir.path().join("access"),
    );
    let grant = p[2].writer();
    p[2].checkpoint(&path).unwrap();
    room.checkpoint(&roster).unwrap();
    fs::write(
        &acl,
        serde_json::to_vec(&policy(&room, grant, true, false)).unwrap(),
    )
    .unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_collab-trial-inject"))
        .args([&roster, &path, &acl])
        .env("COLLAB_TRIAL_TOKEN", TOKEN)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    p[0].edit_sheet(SheetEdit::DeleteRow(row)).unwrap();
    p[1].edit_sheet(SheetEdit::Cell {
        row,
        column,
        value: json!(17),
    })
    .unwrap();
    let op = block_id(8, 71);
    let call = rpc(
        7,
        "set_cell",
        json!({"operation":op,"row":row,"column":column,"value":42}),
    );
    input.write_all(&call).unwrap();
    input.write_all(b"\n").unwrap();
    let mut line = String::new();
    out.read_line(&mut line).unwrap();
    let result: Value = serde_json::from_str(&line).unwrap();
    assert_eq!(
        result["result"]["structuredContent"]["receipt"]["writer"],
        json!(grant)
    );
    // Read the committed external state without opening another writer.
    p[2] = room.resume(grant.device, &path).unwrap();
    let delta = packet(&p, 2, 0);
    p[0].receive(&delta).unwrap();
    assert_eq!(p[0].inbox()[0].id.block, row);
    assert_eq!(p[0].injection_receipt(3, op).unwrap().unwrap().target, row);
    assert!(child.try_wait().unwrap().is_none());
    drop(input);
    assert!(child.wait().unwrap().success());
    settle(&mut p);
    canonical(&p);
    assert_eq!(p[0].versions(row, &column.to_string()).len(), 3);
    assert_eq!(p[0].activity(row, 3).edits, 1);
}
