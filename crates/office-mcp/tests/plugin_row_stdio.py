"""Exercise row recovery over real stdio in a fresh, synthetic SQLite workspace."""
from concurrent.futures import ThreadPoolExecutor
from contextlib import closing
from itertools import product
from pathlib import Path
import hashlib
import json
import math
import sqlite3
import sys
import tempfile

sys.dont_write_bytecode = True
from plugin_hardening_stdio import confirm_args, empty_workspace
from plugin_registry_stdio import DB, REGISTER, REMOVE, declaration, request, stage, view
from plugin_stdio import INFO, NAME, install, manifest
from stdio import DOC, GOLDEN, TOOLS, client
from workflow_stdio import A, AGENT, OWNER, SERVICE, Harness


def change(h, sql, params=()):
    with closing(sqlite3.connect(h.root / DB)) as db, db:
        return db.execute(sql, params).lastrowid


def saved(h):
    with closing(sqlite3.connect(h.root / DB)) as db:
        # Python's default TEXT conversion also rejects invalid UTF-8.
        db.text_factory = bytes
        return {r[0]: r[1:] for r in db.execute(
            "SELECT rowid,typeof(id),id,typeof(generation),generation,typeof(source),source,"
            "typeof(manifest),manifest FROM plugins ORDER BY rowid"
        )}


def confirm_row(c, diagnostic):
    target = {"row_ref": diagnostic["row_ref"]}
    reply = request(c, REMOVE, target, "confirmation_required")
    assert reply["quarantine"] == diagnostic and reply["diff"] == {**target, "before": [], "after": []}
    assert 0 < reply["expires_in"] <= 600 and reply["summary"]
    return {**target, "confirmation_token": reply["confirmation_token"]}


def blob_id(h):
    install(h.root, manifest())
    c = h.session(OWNER)
    baseline = view(c)
    request(c, REGISTER, stage(h, declaration("Review")))
    change(h, "UPDATE plugins SET id=? WHERE id='Review'", (b"document_stats",))
    before = saved(h)
    tools, cap = view(c)
    q, = cap.pop("plugins_quarantined")
    assert (tools, cap) == baseline and set(tools) == set(TOOLS) | {NAME}
    assert q["column"] == "id" and q["reason"] == "unreadable_column" and q["message"]
    assert "plugin_id" not in q and q["row_ref"]
    path = {"path": "team/" + DOC}
    assert c.call("file_read_meta", path)["content_hash"] == "sha256:" + GOLDEN[DOC]
    assert c.call(NAME, path)["block_count"] == 26
    c.call("plugin.Review.outline", {}, "unsupported")
    token = confirm_row(c, q)
    with client(h.binary, h.root, token=h.tokens[A]) as other:
        assert view(other)[1]["plugins_quarantined"] == [q]
        request(other, REMOVE, token, "confirmation_mismatch")
    for actor in (AGENT, SERVICE):
        other = h.session(actor)
        listed, public = view(other)
        assert listed == tools and "plugins_quarantined" not in public and public["plugins"] == [INFO]
        for body in (token, {"row_ref": q["row_ref"]}):
            request(other, REMOVE, body, "permission_denied")
    malformed = {"row_ref": {"value": token["confirmation_token"]}}
    request(h.session(AGENT), REMOVE, malformed, "permission_denied")
    request(c, REMOVE, malformed, "validation_failed", "invalid_arguments")
    request(c, REMOVE, {"plugin_id": "document_stats", "confirmation_token": token["confirmation_token"]},
            "confirmation_mismatch")
    request(c, REMOVE, {**token, "plugin_id": "document_stats"}, "validation_failed", "invalid_arguments")
    change(h, "CREATE TRIGGER fail_audit BEFORE INSERT ON audit BEGIN SELECT RAISE(ABORT,'fixture'); END")
    request(c, REMOVE, token, "validation_failed")
    assert saved(h) == before
    change(h, "DROP TRIGGER fail_audit")
    assert request(c, REMOVE, token) == {"ok": True, "row_ref": q["row_ref"], "plugin_id": None,
                                         "status": "unregistered"}
    after = saved(h)
    blob = next(n for n, values in before.items() if values[0] == b"blob")
    assert after == {**before, blob: (*before[blob][:-2], b"null", None)}
    assert view(c) == baseline
    request(c, REMOVE, token, "confirmation_mismatch")
    with closing(sqlite3.connect(h.root / DB)) as db:
        events = [json.loads(r[0]) for r in db.execute("SELECT entry FROM audit ORDER BY seq")]
    actions = [e for e in events if e.get("row_ref") == q["row_ref"]]
    assert any(e["actor"]["id"] == OWNER and e["status"] == "confirmation_required" for e in actions)
    assert [e["actor"]["id"] for e in actions if e["confirmed"]] == [OWNER]
    assert {e["actor"]["id"] for e in actions if e["status"] == "permission_denied"} == {AGENT, SERVICE}
    assert token["confirmation_token"] not in json.dumps(events)


def confirmation_binding(h):
    c = h.session(OWNER)
    request(c, REGISTER, stage(h, declaration("Keep")))
    baseline = view(c)
    payload = json.dumps(declaration("Test"))
    sql = "INSERT INTO plugins(id,generation,manifest) VALUES(NULL,'same',?)"
    first = change(h, sql, (payload,))
    change(h, sql, (payload,))
    a, b = view(c)[1]["plugins_quarantined"]
    assert a["row_ref"] != b["row_ref"]
    original = confirm_row(c, a)
    request(c, REMOVE, {**original, "row_ref": b["row_ref"]}, "confirmation_mismatch")
    request(c, REMOVE, {"row_ref": str(first)}, "validation_failed", "invalid_arguments")
    # A different storage class for identical bytes must invalidate the reference.
    change(h, "UPDATE plugins SET manifest=CAST(manifest AS BLOB) WHERE rowid=?", (first,))
    request(c, REMOVE, original, "confirmation_mismatch")
    request(c, REMOVE, {"row_ref": a["row_ref"]}, "not_found")
    new, same = view(c)[1]["plugins_quarantined"]
    assert new["row_ref"] != a["row_ref"] and same == b
    stale = confirm_row(c, new)
    change(h, "DELETE FROM plugins WHERE rowid=?", (first,))
    change(h, "INSERT INTO plugins(rowid,id,generation,manifest) VALUES(?,NULL,'new',?)", (first, payload))
    request(c, REMOVE, stale, "confirmation_mismatch")
    replacement, same = view(c)[1]["plugins_quarantined"]
    assert same == b and replacement["row_ref"] not in {new["row_ref"], a["row_ref"]}
    expired = confirm_row(c, replacement)
    change(h, "UPDATE confirmations SET expires=0 WHERE token=?", (expired["confirmation_token"],))
    request(c, REMOVE, expired, "confirmation_mismatch")
    request(c, REMOVE, confirm_row(c, replacement))
    sessions = [c, h.session(A)]
    tokens = [confirm_row(other, b) for other in sessions]
    with ThreadPoolExecutor(max_workers=2) as pool:
        replies = list(pool.map(lambda other, token: other.request(REMOVE, token), sessions, tokens))
    assert sorted(r["ok"] for r in replies) == [False, True]
    assert next(r for r in replies if not r["ok"])["error"]["code"] == "confirmation_mismatch"
    assert view(c) == baseline


def columns(h):
    c = h.session(OWNER)
    request(c, REGISTER, stage(h, declaration("Good")))
    baseline = view(c)
    for assignment, column in (
        ("id=CAST(X'ff' AS TEXT)", "id"),
        ("generation=X'0102'", "generation"),
        ("generation=CAST(X'ff' AS TEXT)", "generation"),
        ("source=X'fe'", "source"),
        ("source=CAST(X'fe' AS TEXT)", "source"),
    ):
        request(c, REGISTER, stage(h, declaration("Damaged")))
        change(h, "UPDATE plugins SET " + assignment + " WHERE id='Damaged'")
        before = saved(h)
        with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
            tools, cap = view(other)
            q, = cap.pop("plugins_quarantined")
            assert (tools, cap) == baseline and q["column"] == column and q["reason"] == "unreadable_column"
            assert q.get("plugin_id") == (None if column == "id" else "Damaged")
            token = confirm_row(other, q)
            assert saved(h) == before
            if column == "generation":
                # A readable ID can still be used, with its own preview.
                request(other, REMOVE, {"plugin_id": "Damaged", "confirmation_token": token["confirmation_token"]},
                        "confirmation_mismatch")
                r = request(other, REMOVE, {"plugin_id": "Damaged"}, "confirmation_required")
                token = {"plugin_id": "Damaged", "confirmation_token": r["confirmation_token"]}
            assert request(other, REMOVE, token)["row_ref"] == q["row_ref"]
        assert view(c) == baseline


def bundled_columns(h):
    install(h.root, manifest("Old"), "old.json")
    install(h.root, manifest("Expired"), "expired.json")
    c = h.session(OWNER)
    change(h, "UPDATE plugins SET id=CAST(id AS BLOB) WHERE id='Old'")
    before = saved(h)
    damaged = next(n for n, values in before.items() if values[0] == b"blob")
    (h.root / ".office-plugins/expired.json").unlink()
    install(h.root, manifest("Fresh"))
    with client(h.binary, h.root, token=h.tokens[A]) as other:
        tools, cap = view(other)
        q, = cap["plugins_quarantined"]
        assert set(tools) == set(TOOLS) | {"plugin.Fresh.count_blocks"} and q["column"] == "id"
        assert saved(h)[damaged] == before[damaged]
    (h.root / ".office-plugins/old.json").unlink()
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert view(other)[1]["plugins_quarantined"] == [q] and saved(h)[damaged] == before[damaged]
        request(other, REMOVE, confirm_row(other, q))
    install(h.root, manifest("Old"), "old.json")
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert set(view(other)[0]) == set(TOOLS) | {"plugin.Fresh.count_blocks"}
    (h.root / ".office-plugins/old.json").unlink()
    with client(h.binary, h.root, token=h.tokens[OWNER]):
        assert damaged not in saved(h)
    install(h.root, manifest("Old"), "old.json")
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert set(view(other)[0]) == set(TOOLS) | {"plugin.Old.count_blocks", "plugin.Fresh.count_blocks"}
    assert "plugins_quarantined" not in view(c)[1]


def bundled_repair(h):
    d = manifest()
    install(h.root, d)
    c = h.session(OWNER)
    baseline = view(c)
    change(h, "UPDATE plugins SET manifest='{' WHERE id='document_stats'")
    assert view(c)[1]["plugins_quarantined"][0]["reason"] == "invalid_json"
    _, token = confirm_args(c, "document_stats")
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        assert view(other) == baseline
        request(other, REMOVE, token, "confirmation_mismatch")
    d["tools"].append({**d["tools"][0], "name": "plugin.document_stats.COUNT_BLOCKS"})
    install(h.root, d)
    change(h, "UPDATE plugins SET manifest=? WHERE id='document_stats'", (json.dumps(d),))
    with client(h.binary, h.root, token=h.tokens[OWNER]) as other:
        tools, cap = view(other)
        q, = cap["plugins_quarantined"]
        assert set(tools) == set(TOOLS) and q["reason"] == "duplicate_tool" and "row_ref" not in q
        request(other, REMOVE, confirm_args(other, "document_stats")[1])


def empty_registry(h):
    empty_workspace(h)
    c = h.session(OWNER)
    baseline = view(c)
    change(h, "INSERT INTO plugins(id,generation,manifest) VALUES(X'61','g','{}')")
    q, = view(c)[1]["plugins_quarantined"]
    request(c, REMOVE, confirm_row(c, q))
    assert view(c) == baseline and len(baseline[0]) == 34
    for name, digest in GOLDEN.items():
        assert c.call("file_read_meta", {"path": "team/" + name})["content_hash"] == "sha256:" + digest


def check_audited_removal(h, c, diagnostic, expected_id):
    ref = diagnostic["row_ref"]
    rowid = int(ref.split(":")[0])
    before = saved(h)
    token = confirm_row(c, diagnostic)
    assert saved(h) == before
    result = request(c, REMOVE, token)
    assert result == {"ok": True, "status": "unregistered", "row_ref": ref, "plugin_id": expected_id}, result
    assert saved(h) == {**before, rowid: (*before[rowid][:-2], b"null", None)}
    with closing(sqlite3.connect(h.root / DB)) as db:
        events = [json.loads(row[0]) for row in db.execute(
            "SELECT entry FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.row_ref')=? ORDER BY seq",
            (ref,),
        )]
    assert [(e["status"], e["confirmed"]) for e in events] == [("confirmation_required", False), ("success", True)]
    assert all(e["plugin_id"] == expected_id and e["actor"]["id"] == OWNER and e["tool"] == REMOVE for e in events)
    assert token["confirmation_token"] not in json.dumps(events)


def audit_readable(h):
    c = h.session(OWNER)
    request(c, REGISTER, stage(h, declaration("Keep")))
    baseline = view(c)
    cases = {"Gen-A": ("generation", b"bad", None), "Src_9": ("source", "1", b"bad.json")}
    for plugin_id, (_, generation, source) in cases.items():
        change(h, "INSERT INTO plugins(id,generation,source,manifest) VALUES(?,?,?,?)",
               (plugin_id, generation, source, json.dumps(declaration("Other"))))
    tools, cap = view(c)
    rows = cap.pop("plugins_quarantined")
    assert (tools, cap) == baseline
    assert {q["plugin_id"]: q["column"] for q in rows} == {key: case[0] for key, case in cases.items()}
    for q in rows:
        check_audited_removal(h, c, q, q["plugin_id"])
    assert view(c) == baseline


def audit_unreadable(h):
    c = h.session(OWNER)
    args = stage(h, declaration("Twin"))
    request(c, REGISTER, args)
    baseline = view(c)
    change(h, "UPDATE plugins SET id=CAST(id AS BLOB) WHERE id='Twin'")
    request(c, REGISTER, args)
    change(h, "INSERT INTO plugins(id,generation,manifest) VALUES(CAST(X'ff' AS TEXT),'g','{}'),(NULL,'g','{}')")
    tools, cap = view(c)
    rows = cap.pop("plugins_quarantined")
    assert (tools, cap) == baseline and len({q["row_ref"] for q in rows}) == len(rows) == 3
    for q in rows:
        assert q["column"] == "id" and "plugin_id" not in q
        check_audited_removal(h, c, q, None)
    assert view(c) == baseline


def audit_denied_selectors(h):
    owner = h.session(OWNER)
    request(owner, REGISTER, stage(h, declaration("Keep")))
    change(h, "INSERT INTO plugins(id,generation,manifest) VALUES('Gen-A',X'01','{}')")
    q, = view(owner)[1]["plugins_quarantined"]
    assert q["plugin_id"] == "Gen-A"
    ref = q["row_ref"]
    malformed = "1:not-a-fingerprint"
    before = saved(h)
    token = confirm_row(owner, q)
    expected = [(OWNER, "confirmation_required", "Gen-A", ref)]
    selectors = (
        ({"plugin_id": "Gen-A"}, "Gen-A", None),
        ({"plugin_id": "NeverRegistered"}, "NeverRegistered", None),
        ({"row_ref": ref}, None, ref),
        ({"row_ref": malformed}, None, None),
    )
    confirmations = ({}, {"confirmation_token": token["confirmation_token"]})
    for actor in (AGENT, SERVICE):
        c = h.session(actor)
        for args, audited_id, audited_ref in selectors:
            for confirmation in confirmations:
                request(c, REMOVE, {**args, **confirmation}, "permission_denied")
                expected.append((actor, "permission_denied", audited_id, audited_ref))
    for confirmation in confirmations:
        request(owner, REMOVE, {"row_ref": malformed, **confirmation}, "validation_failed", "invalid_arguments")
        expected.append((OWNER, "validation_failed", None, None))
    request(h.session(A), REMOVE, token, "confirmation_mismatch")
    expected.append((A, "confirmation_mismatch", "Gen-A", ref))
    assert saved(h) == before
    assert request(owner, REMOVE, token)["plugin_id"] == "Gen-A"
    expected.append((OWNER, "success", "Gen-A", ref))
    request(owner, REMOVE, {"row_ref": ref}, "not_found")
    request(owner, REMOVE, token, "confirmation_mismatch")
    expected.extend([(OWNER, "not_found", None, ref), (OWNER, "confirmation_mismatch", None, ref)])

    with closing(sqlite3.connect(h.root / DB)) as db:
        events = [json.loads(row[0]) for row in db.execute(
            "SELECT entry FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=? ORDER BY seq",
            (REMOVE,),
        )]
    assert len(events) == len(expected), events
    for e, (actor, status, plugin_id, row_ref) in zip(events, expected):
        assert (e["actor"]["id"], e["status"], e["plugin_id"]) == (actor, status, plugin_id), e
        assert ("row_ref" in e) == (row_ref is not None) and e.get("row_ref") == row_ref, e
        assert e["confirmed"] is (status == "success") and set(e["arguments"]) == {"sha256"}, e
    assert malformed not in json.dumps(events) and token["confirmation_token"] not in json.dumps(events)


def audit_edge_target(h):
    owner = h.session(OWNER)
    request(owner, REGISTER, stage(h, declaration("Keep")))
    change(h, "INSERT INTO plugins(id,generation,manifest) VALUES('Saved-A',X'01','{}')")
    diagnostic, = view(owner)[1]["plugins_quarantined"]
    assert diagnostic["plugin_id"] == "Saved-A"
    return confirm_row(owner, diagnostic)


def check_rejected_audit(db, last_seq, actor, status, token, args_json, *, audit_id, audit_ref=None):
    (file, raw), = db.execute("SELECT file, entry FROM audit WHERE seq>?", (last_seq,)).fetchall()
    event = json.loads(raw)
    assert file == "plugin_registry" and event["tool"] == REMOVE and event["actor"]["id"] == actor, event
    assert event["status"] == status and event["ok"] is False and event["confirmed"] is False, event
    # JSON distinguishes true, 1, 1.0 and the sign of zero, including inside arrays and objects.
    assert json.dumps(event["plugin_id"], sort_keys=True) == json.dumps(audit_id, sort_keys=True), event
    assert ("row_ref" in event) == (audit_ref is not None) and event.get("row_ref") == audit_ref, event
    assert event["arguments"] == {"sha256": hashlib.sha256(args_json.encode()).hexdigest()}, event
    assert token not in raw
    return raw


def check_edge_selector(h, selector, token, *, audit_id, audit_ref=None,
                        human_preview, human_confirm, human_details):
    before = saved(h)
    with closing(sqlite3.connect(h.root / DB)) as db:
        for actor in (AGENT, SERVICE, OWNER):
            c = h.session(actor)
            for args, human_status in ((selector, human_preview),
                                       ({**selector, "confirmation_token": token}, human_confirm)):
                last_seq, = db.execute("SELECT MAX(seq) FROM audit").fetchone()
                status = human_status if actor == OWNER else "permission_denied"
                reply = request(c, REMOVE, args, status)
                assert reply["error"]["details"] == (human_details if actor == OWNER else {}), reply
                args_json = json.dumps(args, sort_keys=True, separators=(",", ":"))
                raw = check_rejected_audit(db, last_seq, actor, reply["error"]["code"], token, args_json,
                                           audit_id=audit_id, audit_ref=audit_ref)
                if "row_ref" in selector and audit_ref is None:
                    assert selector["row_ref"] not in raw
                assert saved(h) == before


def audit_numeric_ids(h):
    token = audit_edge_target(h)["confirmation_token"]
    check_edge_selector(h, {"plugin_id": 42}, token, audit_id=42,
                        human_preview="validation_failed", human_confirm="validation_failed",
                        human_details={"reason": "invalid_arguments"})
    check_edge_selector(h, {"plugin_id": "42"}, token, audit_id="42",
                        human_preview="not_found", human_confirm="not_found", human_details={"plugin_id": "42"})
    with closing(sqlite3.connect(h.root / DB)) as db:
        counts = set(db.execute(
            "SELECT json_type(entry,'$.plugin_id'), json_extract(entry,'$.plugin_id'), "
            "json_extract(entry,'$.status'), COUNT(*) FROM audit "
            "WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=? "
            "AND json_extract(entry,'$.plugin_id') IN (42,'42') GROUP BY 1,2,3", (REMOVE,)
        ))
    assert counts == {("integer", 42, "permission_denied", 4), ("integer", 42, "validation_failed", 2),
                      ("text", "42", "permission_denied", 4), ("text", "42", "not_found", 2)}, counts


def check_invalid_ids(h, token, values):
    for value in values:
        check_edge_selector(h, {"plugin_id": value}, token, audit_id=value,
                            human_preview="validation_failed", human_confirm="validation_failed",
                            human_details={"reason": "invalid_arguments"})


def audit_non_string_ids(h):
    target = audit_edge_target(h)
    token = target["confirmation_token"]
    array_note, object_note = "array-note-28", "object-note-28"
    values = (42.0, True, [42, array_note], {"note": object_note, "values": [True, 1, 1.0]}, 42)
    invalid = {"reason": "invalid_arguments"}
    check_invalid_ids(h, token, values)
    check_edge_selector(h, {"plugin_id": "42"}, token, audit_id="42",
                        human_preview="not_found", human_confirm="not_found", human_details={"plugin_id": "42"})
    malformed = "28:invalid-audit-reference"
    check_edge_selector(h, {"row_ref": malformed}, token, audit_id=None,
                        human_preview="validation_failed", human_confirm="validation_failed", human_details=invalid)
    assert request(h.session(OWNER), REMOVE, target)["plugin_id"] == "Saved-A"

    with closing(sqlite3.connect(h.root / DB)) as db:
        removals = " FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=?"
        groups = dict(db.execute(
            "SELECT json_type(entry,'$.plugin_id'), COUNT(*)" + removals +
            " AND json_extract(entry,'$.plugin_id') IN (42,'42') GROUP BY 1", (REMOVE,)
        ))
        assert groups == {"integer": 6, "real": 6, "text": 6}, groups
        integers, = db.execute(
            "SELECT COUNT(*)" + removals + " AND json_type(entry,'$.plugin_id')='integer'"
            " AND json_extract(entry,'$.plugin_id')=42", (REMOVE,)
        ).fetchone()
        assert integers == 6, integers
        for literal, expected_count in ((array_note, 6), (object_note, 6), (malformed, 0), (token, 0)):
            count, = db.execute("SELECT COUNT(*) FROM audit WHERE instr(entry,?)>0", (literal,)).fetchone()
            assert count == expected_count, count


def check_id_counts(db, predicate, expected_groups, expected_integers):
    matching = (" FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=?"
                " AND json_extract(entry,'$.plugin_id') " + predicate)
    groups = set(db.execute(
        "SELECT json_type(entry,'$.plugin_id'), json_extract(entry,'$.plugin_id'), COUNT(*)"
        + matching + " GROUP BY 1,2", (REMOVE,)
    ))
    assert groups == expected_groups, (predicate, groups)
    integers = dict(db.execute(
        "SELECT json_extract(entry,'$.plugin_id'), COUNT(*)"
        + matching + " AND json_type(entry,'$.plugin_id')='integer' GROUP BY 1", (REMOVE,)
    ))
    assert integers == expected_integers, (predicate, integers)


def audit_bool_int_ids(h):
    target = audit_edge_target(h)
    check_invalid_ids(h, target["confirmation_token"], (True, False, 1, 0, 42, 42.0))
    assert request(h.session(OWNER), REMOVE, target)["plugin_id"] == "Saved-A"

    with closing(sqlite3.connect(h.root / DB)) as db:
        check_id_counts(db, "IN (1,0)", {("true", 1, 6), ("false", 0, 6),
                                         ("integer", 1, 6), ("integer", 0, 6)}, {1: 6, 0: 6})
        check_id_counts(db, "=42", {("integer", 42, 6), ("real", 42.0, 6)}, {42: 6})


def audit_float_string_ids(h):
    target = audit_edge_target(h)
    token = target["confirmation_token"]
    check_invalid_ids(h, token, (True, False, 1, 0, 42, 42.0, 1.0, 0.0, -1, [True]))
    for value in ("1", "0"):
        check_edge_selector(h, {"plugin_id": value}, token, audit_id=value,
                            human_preview="not_found", human_confirm="not_found", human_details={"plugin_id": value})
    assert request(h.session(OWNER), REMOVE, target)["plugin_id"] == "Saved-A"

    with closing(sqlite3.connect(h.root / DB)) as db:
        check_id_counts(db, "IN (1,0)", {("true", 1, 6), ("false", 0, 6),
                                         ("integer", 1, 6), ("integer", 0, 6),
                                         ("real", 1.0, 6), ("real", 0.0, 6)}, {1: 6, 0: 6})
        check_id_counts(db, "IN ('1','0')", {("text", "1", 6), ("text", "0", 6)}, {})
        check_id_counts(db, "=42", {("integer", 42, 6), ("real", 42.0, 6)}, {42: 6})
        check_id_counts(db, "= -1", {("integer", -1, 6)}, {-1: 6})
        hits, = db.execute("SELECT COUNT(*) FROM audit WHERE instr(entry,?)>0", (token,)).fetchone()
        assert hits == 0, hits


def number_args(spelling, confirmation):
    prefix = '"confirmation_token":' + json.dumps(confirmation) + ',' if confirmation is not None else ''
    return '{' + prefix + '"plugin_id":' + spelling + '}'


def spaced_number_args(spelling, confirmation):
    suffix = ',\t"confirmation_token" : ' + json.dumps(confirmation) if confirmation is not None else ''
    return '{ "plugin_id" : ' + spelling + suffix + ' }'


def check_spelling_counts(db, expected):
    groups = set(db.execute(
        "SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type, COUNT(*) "
        "FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=? "
        "AND json_extract(entry,'$.status') IN ('permission_denied','validation_failed') "
        "GROUP BY spelling, id_type", (REMOVE,)
    ))
    assert groups == expected, groups


def check_number_requests(h, cases, wire_formats=(number_args,)):
    target = audit_edge_target(h)
    token = target["confirmation_token"]
    before = saved(h)
    with closing(sqlite3.connect(h.root / DB)) as db:
        for sent, stored in cases:
            value = json.loads(sent)
            # Python floats can overflow even when the original token is a valid JSON number.
            normalized = json.dumps(value, allow_nan=False) if math.isfinite(value) else None
            for actor in (AGENT, SERVICE, OWNER):
                c = h.session(actor)
                code = "validation_failed" if actor == OWNER else "permission_denied"
                details = {"reason": "invalid_arguments"} if actor == OWNER else {}
                for confirmation, encode in product((None, token), wire_formats):
                    last_seq, = db.execute("SELECT MAX(seq) FROM audit").fetchone()
                    reply = c.request_json(REMOVE, encode(sent, confirmation))
                    assert reply["ok"] is False and reply["error"]["code"] == code, reply
                    assert reply["error"]["details"] == details, reply
                    raw = check_rejected_audit(db, last_seq, actor, code, token, number_args(stored, confirmation),
                                               audit_id=value)
                    # The JSON decoder passes the original numeric token to these hooks.
                    entry = json.loads(raw, parse_float=str, parse_int=str)
                    assert entry["plugin_id"] == stored, (sent, entry["plugin_id"])
                    if normalized is not None and stored != normalized:
                        other_args = number_args(normalized, confirmation)
                        assert entry["arguments"]["sha256"] != hashlib.sha256(other_args.encode()).hexdigest(), sent
                    assert saved(h) == before

        assert request(h.session(OWNER), REMOVE, target)["plugin_id"] == "Saved-A"
        hits, = db.execute("SELECT COUNT(*) FROM audit WHERE instr(entry,?)>0", (token,)).fetchone()
        assert hits == 0, hits


def audit_number_spellings(h):
    check_number_requests(h, (("1e0", "1e+0"), ("0.10e1", "0.10e+1"), ("1.0", "1.0"),
                              ("-0.0", "-0.0"), ("0.0", "0.0"), ("-1", "-1"), ("-1.0", "-1.0")))
    with closing(sqlite3.connect(h.root / DB)) as db:
        check_id_counts(db, "= -1", {("integer", -1, 6), ("real", -1.0, 6)}, {-1: 6})
        check_spelling_counts(db, {("1e+0", "real", 6), ("0.10e+1", "real", 6), ("1.0", "real", 6),
                                   ("-0.0", "real", 6), ("0.0", "real", 6),
                                   ("-1", "integer", 6), ("-1.0", "real", 6)})


def audit_serialized_numbers(h):
    check_number_requests(h, (("1E0", "1e+0"), ("1e0", "1e+0"), ("1.0", "1.0"), ("-0", "-0"),
                              ("-0.0", "-0.0"), ("0.0", "0.0"), ("1e400", "1e+400")),
                          wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        check_spelling_counts(db, {("1e+0", "real", 24), ("1.0", "real", 12), ("-0", "integer", 12),
                                   ("-0.0", "real", 12), ("0.0", "real", 12), ("1e+400", "real", 12)})
        check_id_counts(db, "IN (1,0)", {("integer", 0, 12), ("real", 0.0, 24), ("real", 1.0, 36)}, {0: 12})
        values = set(db.execute(
            "SELECT entry -> '$.plugin_id', json_extract(entry,'$.plugin_id') FROM audit "
            "WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=? "
            "AND (entry -> '$.plugin_id') IN ('-0','1e+400')", (REMOVE,)
        ))
        assert values == {("-0", 0), ("1e+400", math.inf)}, values


def check_extracted_number_groups(db, expected):
    groups = set(db.execute("""
        WITH ids AS (
            SELECT entry -> '$.plugin_id' AS spelling, json_type(entry,'$.plugin_id') AS id_type,
                   json_extract(entry,'$.plugin_id') AS value
            FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=?
              AND json_extract(entry,'$.status') IN ('permission_denied','validation_failed')
        )
        SELECT spelling, id_type, typeof(value), value, COUNT(*) FROM ids GROUP BY 1,2,3,4
    """, (REMOVE,)))
    assert groups == expected, groups


def audit_number_limits(h):
    i64_min = "-9223372036854775808"
    above_i64 = "9223372036854775808"
    next_integer = "9223372036854775809"
    decimal = above_i64 + ".0"
    spellings = (i64_min, above_i64, next_integer, decimal, "1e-400", "0.0", "0")
    check_number_requests(h, ((spelling, spelling) for spelling in spellings),
                          wire_formats=(number_args, spaced_number_args))

    with closing(sqlite3.connect(h.root / DB)) as db:
        as_real = float(2**63)
        check_extracted_number_groups(db, {
            (i64_min, "integer", "integer", -(2**63), 12),
            (above_i64, "integer", "real", as_real, 12),
            (next_integer, "integer", "real", as_real, 12),
            (decimal, "real", "real", as_real, 12),
            ("1e-400", "real", "real", 0.0, 12),
            ("0.0", "real", "real", 0.0, 12),
            ("0", "integer", "integer", 0, 12),
        })
        # The JSON integer filter keeps both integer spellings that round to the same SQL REAL.
        check_id_counts(db, "= 9223372036854775808",
                        {("integer", as_real, 24), ("real", as_real, 12)}, {as_real: 24})
        check_id_counts(db, "IN (1,0)", {("real", 0.0, 24), ("integer", 0, 12)}, {0: 12})


def audit_wide_integers(h):
    below_i64 = "-9223372036854775809"
    u64_max = "18446744073709551615"
    above_u64 = "18446744073709551616"
    check_number_requests(h, ((s, s) for s in (below_i64, u64_max, above_u64)),
                          wire_formats=(number_args, spaced_number_args))

    with closing(sqlite3.connect(h.root / DB)) as db:
        rounded = float(2**64)
        check_extracted_number_groups(db, {
            (below_i64, "integer", "real", -float(2**63), 12),
            (u64_max, "integer", "real", rounded, 12),
            (above_u64, "integer", "real", rounded, 12),
        })
        counts = db.execute("""
            SELECT COUNT(*), COUNT(*) FILTER (WHERE (entry -> '$.plugin_id')=?),
                   COUNT(*) FILTER (WHERE (entry -> '$.plugin_id')=?)
            FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=?
              AND json_type(entry,'$.plugin_id')='integer'
              AND json_extract(entry,'$.plugin_id')=18446744073709551616
        """, (u64_max, above_u64, REMOVE)).fetchone()
        assert counts == (24, 12, 12), counts


def check_exact_number_lookups(db, expected):
    for spelling, json_kind, sql_kind, value, count in expected:
        rows = db.execute("""
            SELECT json_type(entry,'$.plugin_id'), typeof(json_extract(entry,'$.plugin_id')),
                   json_extract(entry,'$.plugin_id'), COUNT(*)
            FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=?
              AND (entry -> '$.plugin_id')=?
            GROUP BY 1,2,3
        """, (REMOVE, spelling)).fetchall()
        assert rows == [(json_kind, sql_kind, value, count)], (spelling, rows)


def audit_i64_min_search(h):
    minimum = "-9223372036854775808"
    one_below = "-9223372036854775809"
    two_below = "-9223372036854775810"
    check_number_requests(h, ((spelling, spelling) for spelling in (minimum, one_below, two_below)),
                          wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        boundary = -(2**63)
        check_id_counts(db, "= -9223372036854775808", {("integer", boundary, 36)}, {boundary: 36})
        check_exact_number_lookups(db, (
            (minimum, "integer", "integer", boundary, 12),
            (one_below, "integer", "real", float(boundary), 12),
            (two_below, "integer", "real", float(boundary), 12),
        ))


def audit_u64_real_search(h):
    u64_max = "18446744073709551615"
    above_u64 = "18446744073709551616"
    decimal = u64_max + ".0"
    exponent = u64_max + "e+0"
    scientific = "1.8446744073709552e+19"
    check_number_requests(h, ((u64_max, u64_max), (above_u64, above_u64), (decimal, decimal),
                              (u64_max + "e0", exponent), ("1.8446744073709552e19", scientific)),
                          wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        rounded = float(2**64)
        check_id_counts(db, "= 18446744073709551616",
                        {("integer", rounded, 24), ("real", rounded, 36)}, {rounded: 24})
        check_exact_number_lookups(db, (
            (u64_max, "integer", "real", rounded, 12),
            (above_u64, "integer", "real", rounded, 12),
            (decimal, "real", "real", rounded, 12),
            (exponent, "real", "real", rounded, 12),
            (scientific, "real", "real", rounded, 12),
        ))


def audit_i64_max_search(h):
    maximum = "9223372036854775807"
    one_above = "9223372036854775808"
    two_above = "9223372036854775809"
    decimal = one_above + ".0"
    check_number_requests(h, ((spelling, spelling) for spelling in (maximum, one_above, two_above, decimal)),
                          wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        max_value = 2**63 - 1
        rounded = float(2**63)
        check_id_counts(db, "= 9223372036854775808",
                        {("integer", rounded, 24), ("real", rounded, 12)}, {rounded: 24})
        check_id_counts(db, "= 9223372036854775807", {("integer", max_value, 12)}, {max_value: 12})
        check_exact_number_lookups(db, (
            (maximum, "integer", "integer", max_value, 12),
            (one_above, "integer", "real", rounded, 12),
            (two_above, "integer", "real", rounded, 12),
            (decimal, "real", "real", rounded, 12),
        ))


def audit_negative_two_to_64_search(h):
    boundary = "-18446744073709551616"
    neighbor = "-18446744073709551615"
    decimal = boundary + ".0"
    scientific = "-1.8446744073709552e+19"
    check_number_requests(h, ((boundary, boundary), (neighbor, neighbor), (decimal, decimal),
                              ("-1.8446744073709552e19", scientific)),
                          wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        rounded = -float(2**64)
        check_id_counts(db, "= -18446744073709551616",
                        {("integer", rounded, 24), ("real", rounded, 24)}, {rounded: 24})
        check_exact_number_lookups(db, (
            (boundary, "integer", "real", rounded, 12),
            (neighbor, "integer", "real", rounded, 12),
            (decimal, "real", "real", rounded, 12),
            (scientific, "real", "real", rounded, 12),
        ))


def audit_i64_max_real_search(h):
    maximum = "9223372036854775807"
    one_above = "9223372036854775808"
    decimal = maximum + ".0"
    scientific = "9.223372036854775807e+18"
    spellings = (maximum, one_above, decimal, scientific)
    check_number_requests(h, ((s, s) for s in spellings), wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        max_value = 2**63 - 1
        rounded = float(2**63)
        check_id_counts(db, "= 9223372036854775807", {("integer", max_value, 12)}, {max_value: 12})
        check_id_counts(db, "= 9223372036854775808",
                        {("integer", rounded, 12), ("real", rounded, 24)}, {rounded: 12})
        check_exact_number_lookups(db, (
            (maximum, "integer", "integer", max_value, 12),
            (one_above, "integer", "real", rounded, 12),
            (decimal, "real", "real", rounded, 12),
            (scientific, "real", "real", rounded, 12),
        ))


def audit_i64_min_real_search(h):
    minimum = "-9223372036854775808"
    one_below = "-9223372036854775809"
    two_below = "-9223372036854775810"
    decimal = minimum + ".0"
    scientific = "-9.223372036854775808e+18"
    spellings = (minimum, one_below, two_below, decimal, scientific)
    check_number_requests(h, ((s, s) for s in spellings), wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        min_value = -(2**63)
        rounded = float(min_value)
        check_id_counts(db, "= -9223372036854775808",
                        {("integer", min_value, 36), ("real", rounded, 24)}, {min_value: 36})
        check_exact_number_lookups(db, (
            (minimum, "integer", "integer", min_value, 12),
            (one_below, "integer", "real", rounded, 12),
            (two_below, "integer", "real", rounded, 12),
            (decimal, "real", "real", rounded, 12),
            (scientific, "real", "real", rounded, 12),
        ))


def audit_near_i64_real_search(h):
    upper = 2**63
    lower = -upper
    previous_real = float(upper - 1024)
    expected = (
        ("9223372036854775807", "integer", "integer", upper - 1, 12),
        ("9223372036854775807.0", "real", "real", float(upper), 12),
        ("9223372036854775806.0", "real", "real", float(upper), 12),
        ("9223372036854774784.0", "real", "real", previous_real, 12),
        ("-9223372036854775808", "integer", "integer", lower, 12),
        ("-9223372036854775808.0", "real", "real", float(lower), 12),
        ("-9223372036854775807.0", "real", "real", float(lower), 12),
    )
    check_number_requests(h, ((spelling, spelling) for spelling, *_ in expected),
                          wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        check_id_counts(db, "= 9223372036854775808", {("real", float(upper), 24)}, {})
        check_id_counts(db, "= 9223372036854775807", {("integer", upper - 1, 12)}, {upper - 1: 12})
        check_id_counts(db, "= 9223372036854774784", {("real", previous_real, 12)}, {})
        check_id_counts(db, "= -9223372036854775808",
                        {("integer", lower, 12), ("real", float(lower), 24)}, {lower: 12})
        check_exact_number_lookups(db, expected)


def audit_i64_exponent_normalization(h):
    upper = float(2**63)
    forms = (
        ("9.223372036854775807E18", "9.223372036854775807e+18", upper),
        ("9223372036854775807e0", "9223372036854775807e+0", upper),
        ("-9.223372036854775808E+18", "-9.223372036854775808e+18", -upper),
        ("-9223372036854775808e0", "-9223372036854775808e+0", -upper),
    )
    # Send both wire spellings to check that their audit records form a single group.
    cases = ((spelling, stored) for sent, stored, _ in forms for spelling in (sent, stored))
    check_number_requests(h, cases, wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        check_id_counts(db, "= 9223372036854775808", {("real", upper, 48)}, {})
        check_id_counts(db, "= -9223372036854775808", {("real", -upper, 48)}, {})
        check_exact_number_lookups(db, ((stored, "real", "real", value, 24) for _, stored, value in forms))
        for sent, _, _ in forms:
            hits, = db.execute("""
                SELECT COUNT(*) FROM audit WHERE file='plugin_registry' AND json_extract(entry,'$.tool')=?
                  AND (entry -> '$.plugin_id')=?
            """, (REMOVE, sent)).fetchone()
            assert hits == 0, (sent, hits)


def audit_exponent_leading_zero(h):
    boundary = float(2**63)
    mantissas = (("9.223372036854775806", boundary), ("-9.223372036854775807", -boundary))
    exponents = (("e+018", "e+018"), ("E+018", "e+018"), ("E018", "e+018"), ("e+18", "e+18"))
    cases = ((mantissa + sent, mantissa + stored)
             for mantissa, _ in mantissas for sent, stored in exponents)
    check_number_requests(h, cases, wire_formats=(number_args, spaced_number_args))
    with closing(sqlite3.connect(h.root / DB)) as db:
        check_id_counts(db, "= 9223372036854775808", {("real", boundary, 48)}, {})
        check_id_counts(db, "= -9223372036854775808", {("real", -boundary, 48)}, {})
        for mantissa, value in mantissas:
            check_exact_number_lookups(db, (
                (mantissa + "e+018", "real", "real", value, 36),
                (mantissa + "e+18", "real", "real", value, 12),
            ))


def audit_combined_selectors(h):
    target = audit_edge_target(h)
    ref = target["row_ref"]
    check_edge_selector(h, {"plugin_id": "Keep", "row_ref": ref}, target["confirmation_token"],
                        audit_id="Keep", audit_ref=ref, human_preview="validation_failed",
                        human_confirm="validation_failed", human_details={"reason": "invalid_arguments"})
    assert request(h.session(OWNER), REMOVE, target) == {
        "ok": True, "row_ref": ref, "plugin_id": "Saved-A", "status": "unregistered",
    }


def audit_negative_row_ref(h):
    token = audit_edge_target(h)["confirmation_token"]
    assert -5 not in saved(h)
    ref = "-5:" + "a" * 64
    check_edge_selector(h, {"row_ref": ref}, token, audit_id=None, audit_ref=ref,
                        human_preview="not_found", human_confirm="confirmation_mismatch", human_details={"row_ref": ref})
    malformed = "-05:" + "a" * 64
    check_edge_selector(h, {"row_ref": malformed}, token, audit_id=None,
                        human_preview="validation_failed", human_confirm="validation_failed",
                        human_details={"reason": "invalid_arguments"})


def audit_empty(h):
    empty_workspace(h)  # Fresh registry bytes, discovery and all three document hashes.
    c = h.session(OWNER)
    baseline = view(c)
    change(h, "INSERT INTO plugins(id,generation,manifest) VALUES('AuditOnly',X'01','{}')")
    q, = view(c)[1]["plugins_quarantined"]
    check_audited_removal(h, c, q, "AuditOnly")
    with client(h.binary, h.root, token=h.tokens[OWNER]) as restarted:
        assert view(restarted) == baseline and len(baseline[0]) == 34
        for name, digest in GOLDEN.items():
            assert restarted.call("file_read_meta", {"path": "team/" + name})["content_hash"] == "sha256:" + digest


if __name__ == "__main__":
    case, binary = sys.argv[1:]
    with tempfile.TemporaryDirectory() as root:
        h = Harness(binary, Path(root))
        with h.stack:
            globals()[case](h)
