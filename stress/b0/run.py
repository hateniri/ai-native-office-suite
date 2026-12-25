#!/usr/bin/env python3
"""Run the B-0 matrix serially, keeping invalid load observations separate."""
from datetime import datetime, timezone
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time

from generate import generate

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[1]
PHASES = ["open", "edit", "save", "reload", "pdf"]


def now():
    return datetime.now(timezone.utc).isoformat()


def load1():
    return float(Path("/proc/loadavg").read_text().split()[0])


def quiet():
    while load1() >= 16:
        time.sleep(5)


def write(path, obj):
    with path.open("a") as f:
        print(json.dumps(obj, ensure_ascii=False, separators=(",", ":")), file=f)


def gate(out):
    # An externally recorded gate can be reused for the same batch.
    if path := os.getenv("B0_GATE"):
        samples = Path(path).read_text().splitlines()
        (start, a, *_), (end, b, *_) = [s.split() for s in samples[-2:]]
        interval = (datetime.fromisoformat(end) - datetime.fromisoformat(start)).total_seconds()
        assert 300 <= interval <= 302 and max(float(a), float(b)) < 16
        (out / "gate.log").write_text("\n".join(samples) + "\n")
        return
    count = 0
    while count < 2:
        value = load1()
        count = count + 1 if value < 16 else 0
        with (out / "gate.log").open("a") as f:
            print(now(), value, "consecutive", count, file=f)
        if count != 2:
            time.sleep(300)


def invoke(out, label, argv, env, observe=None):
    quiet()
    path = out / label
    readings = [load1()]
    started = now()
    with path.with_suffix(".log").open("w") as f:
        proc = subprocess.Popen(argv, env=env, stdout=f, stderr=subprocess.STDOUT)
        while proc.poll() is None:
            readings.append(load1())
            if observe is not None:
                observe(label, env)
            time.sleep(0.25)
    readings.append(load1())
    # Save the process exit status before inspecting any result.
    path.with_suffix(".rc").write_text(f"{proc.returncode}\n")
    record = dict(label=label, started_at=started, ended_at=now(), rc=proc.returncode,
                  load1_before=readings[0], load1_after=readings[-1], max_load1=max(readings))
    write(out / "runs.jsonl", record)
    print(record, flush=True)
    if proc.returncode:
        sys.exit(path.with_suffix(".log").read_text()[-2400:])
    return record


def trial(out, scratch, case, series, command, attempt, *, suite="b0", phases=PHASES, observe=None):
    label = f"{case}-{series}-{attempt}"
    log = out / f"{label}.jsonl"
    audit = scratch / "audit"
    temp = scratch / "tmp"
    assert not any(temp.iterdir()) and not any(audit.iterdir())
    env = dict(os.environ, TMPDIR=str(temp), B0_INPUTS=str(scratch / "inputs"),
               B0_AUDIT=str(audit), OFFICE_STRESS_LOG=str(log))
    result = invoke(out, label, command + ["-E", f"test(=stress::{suite}::{case})"], env, observe)
    rows = list(map(json.loads, log.read_text().splitlines()))
    assert [row["phase"] for row in rows] == phases
    check_path = audit / f"{case}.json"
    check = json.loads(check_path.read_text())
    check_path.unlink()
    assert not any(temp.iterdir()) and not any(audit.iterdir())
    assert all(row["case"] == case and row["commit"] == env["OFFICE_STRESS_COMMIT"] for row in rows)
    peak = max(result["max_load1"], *(row[key] for row in rows
                                     for key in ("load1_before", "load1_after")))
    valid = peak < 16
    for row in rows:
        row["details"].update(series=series, attempt=attempt, max_load1=peak)
        write(out / ("measurements.jsonl" if valid else "invalid.jsonl"), row)
    write(out / "checks.jsonl", dict(check, series=series, attempt=attempt, valid=valid))
    return valid


def prepare(out, selector):
    if not __debug__:
        sys.exit("Python assertions required")
    os.chdir(ROOT)
    os.environ["PATH"] = f"{ROOT}/target/batch115a/tools/bin:" + os.environ["PATH"]
    version = subprocess.check_output(["cargo", "nextest", "--version"], text=True).split()[1]
    if version != "0.9.131":
        sys.exit(f"cargo-nextest 0.9.131 required, found {version}")
    jobs = int(os.getenv("CARGO_BUILD_JOBS", "2"))
    assert 1 <= jobs <= 4
    os.environ.update(CARGO_BUILD_JOBS=str(jobs), RUST_TEST_THREADS="1", RAYON_NUM_THREADS="2",
                      CARGO_PROFILE_TEST_OPT_LEVEL="1", CARGO_PROFILE_TEST_DEBUG="0",
                      CARGO_PROFILE_DEV_DEBUG="0",
                      OFFICE_STRESS_COMMIT=subprocess.check_output(["git", "rev-parse", "HEAD"],
                                                                   text=True).strip())
    out.mkdir(parents=True, exist_ok=False)
    gate(out)
    common = ["--locked", "--config-file", "stress/.config/nextest.toml", "--profile", "stress",
              "-p", "office-mcp", "--bin", "office-mcp", "--features", "stress-hooks"]
    if metadata := os.getenv("OFFICE_STRESS_METADATA"):
        common += ["--cargo-metadata", metadata]
    # Finish building before measuring. A fresh process runs each case.
    invoke(out, "build", ["cargo", "nextest", "list", *common, "-E", selector],
           os.environ)
    command = ["cargo", "nextest", "run", *common, "--retries=0", "--flaky-result", "fail",
               "--test-threads=1", "--stress-count", "1", "--no-fail-fast"]
    return command


def main():
    out = Path(sys.argv[1]).resolve()
    command = prepare(out, "test(/^stress::b0::/)")
    quiet()
    with tempfile.TemporaryDirectory(prefix="b0-", dir=out) as td:
        scratch = Path(td)
        for name in ("tmp", "inputs", "audit"):
            (scratch / name).mkdir()
        ledger = json.loads((HERE / "inputs.json").read_text())
        assert generate(scratch / "inputs") == ledger
        cases = [v["case"] for v in ledger["cases"]]
        assert len(set(cases)) == 6
        for index in range(3):
            for case in (cases if index % 2 == 0 else reversed(cases)):
                attempt = 1
                while not trial(out, scratch, case, index + 1, command, attempt):
                    print(f"{case}: invalid load, retaining all five rows", flush=True)
                    attempt += 1
        assert {f.name for f in scratch.iterdir()} == {"tmp", "inputs", "audit"}
        assert len(list((scratch / "inputs").iterdir())) == 6
    assert not scratch.exists()
    print("B-0 temporary directory removed", flush=True)


if __name__ == "__main__":
    main()
