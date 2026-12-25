"""Collect, verify and tabulate the 115-B S/L evidence without regenerating inputs."""
from datetime import datetime, timedelta
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys
from tempfile import TemporaryDirectory

from boundary import FULL, ORDER, PHASES, check_office, l4, peak, read, run
from stage2 import HERE

CASES = ["l4_exact", *FULL, *ORDER]
FILES = ["inputs.json", "measurements.jsonl", "checks.jsonl", "runs.jsonl", "invalid.jsonl"]
OUT = HERE / "records"


def collect(root):
    OUT.mkdir()
    for name in FILES:
        entries = []
        for case in CASES:
            path = root / case / name
            if name == "invalid.jsonl" and not path.exists():
                continue
            if name == "inputs.json":
                entries.extend(json.loads(path.read_text()))
            else:
                entries.extend(dict(case=case, **r) if name == "runs.jsonl" else r for r in read(path))
        if entries:
            if name == "inputs.json":
                (OUT / name).write_text(json.dumps(entries, indent=2) + "\n")
            else:
                (OUT / name).write_text("".join(json.dumps(r, ensure_ascii=False, separators=(",", ":")) + "\n" for r in entries))
    logs = {(root / c / "gate.log").read_bytes() for c in CASES}
    assert len(logs) == 1
    (OUT / "gate.log").write_bytes(logs.pop())


def verify(root):
    for c in CASES:
        (root / c).mkdir()
    for name in FILES:
        path = OUT / name
        if name == "invalid.jsonl" and not path.exists():
            continue
        if name == "inputs.json":
            records = json.loads(path.read_text())
            assert [r["case"] for r in records] == CASES
        else:
            records = read(path)
        for record in records:
            case = record["case"]
            assert case in CASES
            with (root / case / name).open("a") as f:
                print(json.dumps([record] if name == "inputs.json" else record), file=f)
    gate = [(datetime.fromisoformat(t), float(v)) for t, v, *_ in
            (line.split() for line in (OUT / "gate.log").read_text().splitlines())]
    assert gate[-1][0] - gate[-2][0] == timedelta(seconds=300)
    assert max(gate[-1][1], gate[-2][1]) < 16
    previous = gate[-1][0]
    for c in CASES:
        path = root / c
        runs = read(path / "runs.jsonl")
        for job in runs:
            assert previous <= datetime.fromisoformat(job["started_at"]) <= datetime.fromisoformat(job["ended_at"])
            previous = datetime.fromisoformat(job["ended_at"])
            assert max(job["load1_before"], job["load1_after"]) <= job["max_load1"]
        for row in read(path / "measurements.jsonl"):
            assert set("case phase seconds peak_rss_bytes start_rss_bytes output_bytes load1_before load1_after commit started_at".split()) <= row.keys()
            assert len(row["commit"]) == 40 and 0 <= min(row["load1_before"], row["load1_after"])
            at = datetime.fromisoformat(row["started_at"])
            label = f"{c}-{row['details']['series']}-{row['details']['attempt']}"
            job, = [j for j in runs if j["label"] == label]
            assert datetime.fromisoformat(job["started_at"]) <= at
            assert at + timedelta(seconds=row["seconds"]) <= datetime.fromisoformat(job["ended_at"])
        if c == "l4_exact":
            assert l4(root, c, False)
        elif c in FULL:
            assert check_office(root, c, FULL[c])
        else:
            assert run(root, c, False)


def table():
    data = read(OUT / "measurements.jsonl")
    print("| ケース | 開く | 編集 | 保存 | 再読込 | PDF | 最大RSS (MB) | 最大1分負荷 |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|")
    for case in CASES:
        rows = [r for r in data if r["case"] == case]
        cells = []
        for ph in PHASES:
            times = [r["seconds"] for r in rows if r["phase"] == ph]
            cells.append(f"{median(times):.6f}" if times else "—")
        print(f"| `{case}` | " + " | ".join(cells) +
              f" | {max(map(peak,rows))/1e6:.2f} | {max(r['details']['max_load1'] for r in rows):.2f} |")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    if len(sys.argv) == 2:
        collect(Path(sys.argv[1]))
    with TemporaryDirectory() as tmp:
        verify(Path(tmp))
    for f in sorted(OUT.iterdir()):
        print(f.name, sha256(f.read_bytes()).hexdigest())
    table()
