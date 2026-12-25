"""Recheck the C1/C2 and D1–D5 records and the C7 fields offline."""
from datetime import datetime
from hashlib import sha256
import json
from pathlib import Path
import re
from statistics import median
import subprocess
import sys
from tempfile import TemporaryDirectory

from evidence import HERE, OUT, read

DESKTOPS = (HERE / "desktop", HERE / "desktop-ci")
C = HERE / "regression"


def check_fields(folder, count):
    rows = read(folder / "measurements.jsonl")
    assert len(rows) == count
    for row in rows:
        assert row["case"] and row["phase"] and re.fullmatch("[0-9a-f]{40}", row["commit"])
        assert datetime.fromisoformat(row["started_at"]).tzinfo
        assert row["output_bytes"] >= 0 and row["seconds"] > 0 and row["peak_rss_bytes"] > 0
        assert row["start_rss_bytes"] > 0 or (folder in DESKTOPS and row["phase"] == "open"
                                              and row["start_rss_bytes"] == 0)
        for key in ["load1_before", "load1_after"]:
            assert 0 <= row[key] < 16
            if folder != C:
                assert row[key] <= row["details"]["max_load1"] < 16
    return rows


def desktop(folder):
    ledger = json.loads((OUT / "inputs.json").read_text())
    s1, = [r for r in ledger if r["case"] == "jsheet_100"]
    rows = check_fields(folder, 9)
    checks = [v for v in read(folder / "checks.jsonl") if v["valid"]]
    assert [v["series"] for v in checks] == [1, 2, 3]
    assert len({r["commit"] for r in rows}) == len({v["saved_sha256"] for v in checks}) == 1
    for v in checks:
        group = v["processes"]
        assert v["input_sha256"] == s1["sha256"] != v["saved_sha256"]
        assert v["before"] == [86, 1692, 437680] and v["saved"] == [100, 1860, 437694]
        assert v["samples"] > 0 and v["temp_files"] == [] and v["load1_max"] < 16
        assert any(p[1] == "jk-office" for p in group)
        assert any(p[1].startswith("WebKitWeb") for p in group)
        assert sum(p[2] for p in group) == v["group_peak_bytes"]
        series = [r for r in rows if r["details"]["series"] == v["series"]]
        assert [r["phase"] for r in series] == ["open", "edit", "save_reopen"]
        for r in series:
            assert r["case"] == "desktop_s1" and r["commit"] == v["commit"]
            assert r["details"]["attempt"] == v["attempt"] and r["details"]["max_load1"] == v["load1_max"]
    times = {p: median(r["seconds"] for r in rows if r["phase"] == p) for p in ("open", "edit", "save_reopen")}
    print(folder.name, times, "RSS", max(v["group_peak_bytes"] for v in checks))
    return [f"{folder.name} {case} NG ({times[phase]} > {limit} s)"
            for case, phase, limit in [("D1", "open", 60), ("D2", "edit", 5)] if times[phase] > limit]


def regression():
    names = (C / "test-names-115b.jsonl").read_bytes()
    assert sha256(names).hexdigest() == "a484128d3b9a215ecb56835b1c98a71df3e4ef2f3f3e9e05837b9dbc961a706f"
    assert len(names.splitlines()) == 595
    for label in ["product-release", "regression", "a103"]:
        assert (C / (label + ".rc")).read_text().strip() == "0"
    commands = read(C / "commands.jsonl")
    for c in commands:
        assert c["valid"] == (max(c["load1_before"], c["max_load1"], c["load1_after"]) < 16)
        assert c["accepted"] == (c["valid"] and c["rc"] == 0)
    rows = check_fields(C, 8888)
    checks = json.loads((C / "checks.json").read_text())
    assert len(set(checks["passed"]["a103"])) == 103 and len(set(checks["passed"]["f1-f3"])) == 8
    assert len(checks["fmt_diff_bytes"]) == 3 and not any(checks["fmt_diff_bytes"].values())
    assert len(checks["clippy_warnings"]) == 6 and not any(checks["clippy_warnings"].values())
    assert sum(line.endswith("hooks=0") for line in checks["release"]) == 12
    commits = {r["commit"] for r in rows}
    assert commits == {checks["commit"]}
    commit, = commits
    run, = [c for c in commands if c["label"] == "a103" and c["accepted"]]
    for r in rows:
        assert datetime.fromisoformat(run["started_at"]) <= datetime.fromisoformat(r["started_at"]) <= datetime.fromisoformat(run["ended_at"])
    with TemporaryDirectory() as tmp:
        path = Path(tmp)
        (path / "measurements.jsonl").symlink_to(C / "measurements.jsonl")
        for command, args in (("ledger", [path / "ledger.json"]), ("verify", [path, commit])):
            subprocess.run([sys.executable, "-B", HERE.parent / "office" / (command + ".py"), *args], check=True)
    print("C1 595 matched, C2 103 passed, excluded commands", [c["label"] for c in commands if not c["accepted"]])


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    check_fields(OUT, 117)
    faults = [msg for folder in DESKTOPS for msg in desktop(folder)]
    regression()
    print("C7 117 + 18 + 8888 = 9023 measurement rows")
    if faults:
        sys.exit("\n".join(faults))
