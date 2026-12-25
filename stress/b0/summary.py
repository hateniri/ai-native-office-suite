"""Validate the raw B-0 files and regenerate the comparison table on stdout."""
from collections import defaultdict
from datetime import datetime
import json
from math import log
from pathlib import Path
import statistics
import sys

HERE = Path(__file__).resolve().parent
NAMES = {"jsheet": "表計算", "jslide": "スライド", "jmd": "文書"}
PHASES = dict(open="開く", edit="編集", save="保存", reload="再読込", pdf="PDF")


def read(path):
    return [json.loads(line) for line in path.read_text().splitlines()]


def trend(ratio):
    exponent = log(ratio, 5)
    if exponent < 0:
        label = "低下"
    elif exponent < 0.20:
        label = "ほぼ一定"
    elif exponent < 0.75:
        label = "線形未満"
    elif exponent <= 1.25:
        label = "線形付近"
    elif exponent < 1.75:
        label = "線形超"
    elif exponent <= 2.25:
        label = "二乗付近"
    else:
        label = "二乗超"
    return label, 2 ** max(0, exponent)


def verify(folder):
    ledger = {r["case"]: r for r in json.loads((HERE / "inputs.json").read_text())["cases"]}
    records = read(folder / "measurements.jsonl")
    checks = read(folder / "checks.jsonl")
    valid = {(c["case"], c["series"]): c for c in checks if c["valid"]}
    assert len(valid) == sum(c["valid"] for c in checks) == 18
    assert len(records) == 90 and len({r["commit"] for r in records}) == 1
    samples = defaultdict(dict)
    for row in records:
        name, phase, details = row["case"], row["phase"], row["details"]
        series = details["series"]
        check = valid[name, series]
        assert series in (1, 2, 3) and details["attempt"] == check["attempt"]
        assert len(row["commit"]) == 40 and datetime.fromisoformat(row["started_at"]).tzinfo
        assert 0 <= row["load1_before"] <= details["max_load1"] < 16
        assert 0 <= row["load1_after"] <= details["max_load1"] < 16
        assert row["seconds"] > 0 and row["output_bytes"] > 0 and row["peak_rss_bytes"] > 0
        assert check["input_sha256"] == ledger[name]["sha256"]
        if phase == "open":
            assert details["revision"] == check["input_sha256"]
            assert row["output_bytes"] == ledger[name]["input_bytes"]
        if phase == "edit":
            assert details["edits"] == (10 if name.startswith("jsheet") else 1)
        if phase in ("save", "reload"):
            assert details["revision"] == check["saved_sha256"] != check["input_sha256"]
            assert row["output_bytes"] == samples[name, "edit"][series]["output_bytes"]
        if phase == "pdf":
            assert details["pages"] == check["pages"] > 0
        assert phase in PHASES and series not in samples[name, phase]
        samples[name, phase][series] = row
    for case in ledger:
        assert len({valid[case, i]["saved_sha256"] for i in range(1, 4)}) == 1
        for phase in PHASES:
            assert set(samples[case, phase]) == {1, 2, 3}
    failed_loads = [c for c in checks if not c["valid"]]
    rejected = folder / "invalid.jsonl"
    bad = read(rejected) if rejected.exists() else []
    assert len(bad) == len(failed_loads) * 5
    for c in failed_loads:
        group = [r for r in bad if r["case"] == c["case"] and
                 r["details"]["series"] == c["series"] and r["details"]["attempt"] == c["attempt"]]
        assert [r["phase"] for r in group] == list(PHASES)
        assert all(r["details"]["max_load1"] >= 16 for r in group)
    return samples


def table(folder):
    groups = verify(folder)
    print("| 形式 | 工程 | 1/10 秒 | 1/2 秒 | 時間倍率・傾向 | 全規模 秒 | 1/10 MB | 1/2 MB | RSS倍率・傾向 | 全規模 MB |")
    print("|---|---|---:|---:|---|---:|---:|---:|---|---:|")
    for ext, title in NAMES.items():
        for phase, label in PHASES.items():
            data = [groups[f"{ext}_{scale}", phase].values() for scale in (10, 50)]
            a, b = [statistics.median(r["seconds"] for r in group) for group in data]
            c, d = [max(r["peak_rss_bytes"] for r in group) / 1e6 for group in data]
            timing, tf = trend(b / a)
            memory, mf = trend(d / c)
            print(f"| {title} | {label} | {a:.6f} | {b:.6f} | {b/a:.2f}倍 {timing} | {b*tf:.4f} "
                  f"| {c:.2f} | {d:.2f} | {d/c:.2f}倍 {memory} | {d*mf:.2f} |")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    table(Path(sys.argv[1]) if len(sys.argv) > 1 else HERE)
