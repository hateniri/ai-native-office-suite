"""Check the full product run, including missing/duplicate iterations."""
import json
import sys
from collections import Counter, defaultdict
from datetime import datetime
from pathlib import Path

directory = Path(sys.argv[1])
commit = sys.argv[2]
ledger = json.loads((directory / "ledger.json").read_text())
groups = defaultdict(list)
counts = Counter()
if not __debug__:
    raise RuntimeError("Run with Python assertions enabled")

with (directory / "measurements.jsonl").open() as stream:
    for line in stream:
        row = json.loads(line)
        case, phase = row["case"], row["phase"]
        assert row["commit"] == commit and datetime.fromisoformat(row["started_at"]).tzinfo
        assert row["peak_rss_bytes"] > 0 and row["output_bytes"] >= 0 and row["seconds"] >= 0
        assert 0 <= row["load1_before"] < 16 and 0 <= row["load1_after"] < 16, row
        counts[phase] += 1
        groups[phase, case].append(row)

assert len(ledger) == 88
for case, expected in ledger.items():
    (row,) = groups.pop(("input", case))
    info = row["details"]
    assert row["seconds"] <= expected["timeout_seconds"]
    assert row["peak_rss_bytes"] <= expected["rss_limit_mib"] * 2**20
    assert info["sha256"] == expected["sha256"] and info["guard"] == expected["guard"]
    assert expected["expected"] == info["expected"] == info["observed"], case
    assert info["http_status"] == expected.get("http_status")
    if info["observed"] == "reject":
        assert info["reason"], case

def iterations(phase, case, total):
    rows = groups.pop((phase, case))
    assert [r["details"]["iteration"] for r in rows] == list(range(1, total + 1)), case
    return rows

for case in ("jmd", "jsheet", "jslide"):
    samples = [r["details"] for r in iterations("repeat", case, 100)]
    for i, sample in enumerate(samples, 1):
        assert (sample["pdf_bytes"] > 0) == (i % 10 == 0) and sample["leftovers"] == 0
    start, mid, end = (samples[i]["rss_bytes"] for i in (9, 49, 99))
    assert end * 100 <= start * 120 and end - start <= 32_000_000 and end - mid <= 8_000_000
    assert samples[-1]["fds"] <= samples[9]["fds"] + 2

stores = ["plugins", "workflow", "signing"]
files = ["editor_save", "snapshot_publish", "library_copy", "library_rename", "save_pdf_read"]
for case in stores + files + [s + "32" for s in stores]:
    threads, total = (32, 100) if case.endswith("32") else (8, 1000)
    for row in iterations("race", case, total):
        info = row["details"]
        assert info["threads"] == threads and info["hook"] and info["contender"]
        assert info["successes"] == 1 and row["seconds"] <= 10
        if case == "save_pdf_read":
            assert info["conflicts"] == 0 and info["pdf_bytes"] > 0
        else:
            assert info["conflicts"] == threads - 1

for row in iterations("process", "process_save", 200):
    info = row["details"]
    assert len(set(info["pids"])) == len(info["child_peak_rss_bytes"]) == 8
    assert info["successes"] == 1 and info["conflicts"] == 7 and row["seconds"] <= 10

assert not groups, list(groups)
print(json.dumps(dict(commit=commit, counts=counts, rows=counts.total())))
