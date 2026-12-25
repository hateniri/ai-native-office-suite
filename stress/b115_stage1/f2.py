"""115-B F2: repeat the B-0 spreadsheet trials and stop on a failed scaling check."""
from hashlib import sha256
import json
import math
from pathlib import Path
from statistics import median
import sys
import tempfile

HERE = Path(__file__).resolve().parent
B0 = HERE.parent / "b0"
sys.path.insert(0, str(B0))
import generate
import run as b0
from summary import PHASES, read

SHEETS = ["jsheet_10", "jsheet_50"]
REQUIRED = ("open", "save", "reload", "pdf")


def sheets(inputs):
    ledger = json.loads((B0 / "inputs.json").read_text())
    entries = [item for item in ledger["cases"] if item["case"] in SHEETS]
    assert [item["case"] for item in entries] == SHEETS
    for entry in entries:
        data = generate.sheet(entry["rows"])
        assert entry["seed"] == generate.SEED and len(data) == entry["input_bytes"]
        assert sha256(data).hexdigest() == entry["sha256"]
        (inputs / (entry["case"] + ".jsheet")).write_bytes(data)
    return entries


def run_trials(out, cases, generator, selector, **options):
    command = b0.prepare(out, selector)
    b0.quiet()
    with tempfile.TemporaryDirectory(prefix="stage1-", dir=out) as tmp:
        root = Path(tmp)
        for name in ("tmp", "inputs", "audit"):
            (root / name).mkdir()
        entries = generator(root / "inputs")
        (out / "inputs.json").write_text(json.dumps(entries, indent=2) + "\n")
        for index in range(3):
            for case in (cases if index % 2 == 0 else reversed(cases)):
                attempt = 1
                while not b0.trial(out, root, case, index + 1, command, attempt, **options):
                    print(f"{case} invalidated by load", flush=True)
                    attempt += 1
        assert {p.name for p in root.iterdir()} == {"tmp", "inputs", "audit"}
        assert len(list((root / "inputs").iterdir())) == len(cases)
    assert not root.exists()
    # Preserve B-0's raw fields and also expose the starting RSS at top level.
    for name in ("measurements.jsonl", "invalid.jsonl"):
        dest = out / name
        if dest.exists():
            records = read(dest)
            for rec in records:
                rec["start_rss_bytes"] = rec["details"]["start_rss_bytes"]
            dest.write_text("".join(json.dumps(r, separators=(",", ":")) + "\n" for r in records))


def peak(row):
    return max(row["start_rss_bytes"], row["peak_rss_bytes"])


def samples(folder, cases, phases):
    data = read(folder / "measurements.jsonl")
    checks = read(folder / "checks.jsonl")
    runs = read(folder / "runs.jsonl")
    assert runs[0]["label"] == "build" and all(r["rc"] == 0 for r in runs)
    assert len(runs) == len(checks) + 1 and len({r["commit"] for r in data}) == 1
    bad = folder / "invalid.jsonl"
    invalid = read(bad) if bad.exists() else []
    inputs = {item["case"]: item["sha256"] for item in json.loads((folder / "inputs.json").read_text())}
    assert set(inputs) == set(cases)
    assert len(data) == 3 * len(cases) * len(phases)
    assert len(data) + len(invalid) == len(checks) * len(phases)
    grouped = {}
    for check, run in zip(checks, runs[1:], strict=True):
        case, series, attempt = check["case"], check["series"], check["attempt"]
        assert run["label"] == f"{case}-{series}-{attempt}"
        assert check["input_sha256"] == inputs[case]
        rows = [r for r in (data if check["valid"] else invalid)
                if (r["case"], r["details"]["series"], r["details"]["attempt"]) == (case, series, attempt)]
        assert [row["phase"] for row in rows] == list(phases)
        load = max(run["max_load1"], *(r[k] for r in rows for k in ("load1_before", "load1_after")))
        assert check["valid"] == (load < 16)
        for row in rows:
            assert row["details"]["max_load1"] == load
            assert row["start_rss_bytes"] == row["details"]["start_rss_bytes"] > 0
            assert row["peak_rss_bytes"] > 0 and row["seconds"] > 0 and row["output_bytes"] > 0
            if check["valid"]:
                by_series = grouped.setdefault((case, row["phase"]), {})
                assert series not in by_series
                by_series[series] = row
    for case in cases:
        for phase in phases:
            assert set(grouped[case, phase]) == {1, 2, 3}
    return grouped


def assess(folder):
    groups = samples(folder, SHEETS, PHASES)
    originals = {c["case"]: c for c in read(B0 / "checks.jsonl") if c["valid"]}
    for case in SHEETS:
        for series in (1, 2, 3):
            assert groups[case, "open"][series]["details"]["revision"] == originals[case]["input_sha256"]
            assert groups[case, "edit"][series]["details"]["edits"] == 10
            for phase in ("save", "reload"):
                row = groups[case, phase][series]
                assert row["details"]["revision"] == originals[case]["saved_sha256"]
                assert row["output_bytes"] == groups[case, "edit"][series]["output_bytes"]
    failed = []
    print("| 工程 | 1,000行 秒 | 5,000行 秒 | 時間倍率 | 指数 | 1,000行 MB | 5,000行 MB | F2 |")
    print("|---|---:|---:|---:|---:|---:|---:|---|")
    for phase, label in PHASES.items():
        entries = [groups[case, phase].values() for case in SHEETS]
        a, b = [median(r["seconds"] for r in rows) for rows in entries]
        small, large = [max(map(peak, rows)) / 1e6 for rows in entries]
        ratio = b / a
        exponent = math.log(ratio, 5)
        result = "対象外"
        if phase in REQUIRED:
            result = "合格" if ratio <= 7.48 and exponent <= 1.25 else "超過"
            if result == "超過":
                failed.append(phase)
        print(f"| {label} | {a:.6f} | {b:.6f} | {ratio:.4f} | {exponent:.4f} "
              f"| {small:.2f} | {large:.2f} | {result} |")
    if failed:
        sys.exit(f"F2 stop ({', '.join(failed)})")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    if len(sys.argv) == 2:
        folder = Path(sys.argv[1]).resolve()
        run_trials(folder, SHEETS, sheets, "test(/^stress::b0::jsheet_/)")
    else:
        folder = HERE / "f2"
    assess(folder)
