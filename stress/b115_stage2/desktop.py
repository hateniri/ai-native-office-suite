"""D1–D5 on the extracted Linux deb in the existing offline WebDriver job."""
from datetime import datetime, timezone
from hashlib import sha256
import json
import os
from pathlib import Path
from statistics import median
import subprocess
import sys
import tempfile
import threading
import time

ROOT = Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tests/desktop"), str(ROOT / "stress/b0")]
from driver import Desktop, until, xdo
from generate import sheet, uid


def now():
    return datetime.now(timezone.utc).isoformat()


def load():
    return os.getloadavg()[0]


def runner_info():
    def field(text, name):
        for line in text.splitlines():
            key, _, value = line.partition(":")
            if key.strip() == name and value.strip():
                return value.strip()
        raise ValueError(f"Missing runner field: {name}")

    cpu = subprocess.check_output(["lscpu"], text=True, env=dict(os.environ, LC_ALL="C"))
    model = field(cpu, "Model name")
    cores = int(subprocess.check_output(["nproc"], text=True))
    total, unit = field(Path("/proc/meminfo").read_text(), "MemTotal").split()
    memory = int(total)
    if cores <= 0 or memory <= 0 or unit != "kB":
        raise ValueError("Invalid runner nproc or MemTotal")
    return dict(model_name=model, nproc=cores, mem_total_kb=memory)


def summarize(rows):
    opens = [r["seconds"] for r in rows if r["phase"] == "open"]
    edits = [r["seconds"] for r in rows if r["phase"] == "edit"]
    if len(opens) != 3 or len(edits) != 3:
        raise ValueError("Expected three valid Desktop trials")
    over = sum(t > 5 for t in edits)
    return dict(open_median_seconds=median(opens), edit_median_seconds=median(edits),
                edit_over_5s_count=over, edit_over_5s_fraction=over / len(edits),
                edit_max_seconds=max(edits))


def processes():
    result = {}
    for name in os.listdir("/proc"):
        if not name.isdecimal():
            continue
        try:
            fields = dict(line.split(":", 1) for line in Path("/proc", name, "status").read_text().splitlines()
                          if line.startswith(("Name:", "PPid:", "VmRSS:")))
            result[int(name)] = (int(fields["PPid"]), fields["Name"].strip(),
                                 1024 * int(fields["VmRSS"].split()[0]))
        except (OSError, KeyError, ValueError):
            continue
    return result


def children(procs, roots):
    group = set(roots)
    while True:
        added = {i for i, (parent, _, _) in procs.items() if parent in group} - group
        if not added:
            return group
        group.update(added)


class Monitor:
    def __init__(self, driver):
        self.driver = driver
        self.stop = threading.Event()
        self.thread = threading.Thread(target=self.watch)
        self.samples = []
        self.loads = []

    def watch(self):
        while not self.stop.is_set():
            self.loads.append(load())
            proc = self.driver.proc
            if proc:
                procs = processes()
                roots = {i for i in children(procs, [proc.pid])
                         if i in procs and procs[i][1] == "jk-office"}
                members = children(procs, roots)
                if members:
                    self.samples.append((sum(procs[i][2] for i in members),
                                         [(i, procs[i][1], procs[i][2]) for i in sorted(members)]))
            self.stop.wait(0.1)


def expected(payload):
    rows = json.loads(payload)["sheets"][0]["rows"]
    assert len(rows) == 10_000
    a, b, c, d = [rows[0]["cells"][uid(100+i)] for i in range(4)]
    return [a, (a+b-c)*d/2, sum(row["cells"][uid(100)] for i, row in enumerate(rows) if i != 1)]


# A1 is edited. S1 uses arithmetic, and T2 depends on A1 via the column SUM.
VALUES = """(() => {
  const number = (r,c) => {
    const cell = document.querySelector('.grid tr[data-row="'+r+'"] td[data-column="'+c+'"]');
    return cell?.textContent ? Number(cell.textContent.replaceAll(',', '')) : null;
  };
  return [number(0,0),number(0,18),number(1,19)];
})()"""


def close_app(app):
    xdo("windowactivate", "--sync", app.window())
    xdo("key", "alt+F4")
    def closed():
        procs = processes()
        return not any(i in procs and procs[i][1] == "jk-office" for i in children(procs, [app.proc.pid]))
    until(closed, 35)
    app.stop()


def run(binary, data, before, after, evidence, series, attempt, commit):
    with tempfile.TemporaryDirectory(prefix="jk-b115-") as scratch:
        work = Path(scratch)
        tmp = work / "tmp"
        tmp.mkdir()
        path = work / "s1.jsheet"
        path.write_bytes(data)
        app = Desktop(binary, work, evidence, {"TMPDIR": str(tmp)})
        monitor = Monitor(app)
        monitor.thread.start()
        records = []
        def mark(phase):
            return dict(case="desktop_s1", phase=phase, started_at=now(), load1_before=load(),
                        commit=commit, start_rss_bytes=monitor.samples[-1][0] if monitor.samples else 0,
                        details=dict(series=series, attempt=attempt)), time.monotonic(), len(monitor.samples)
        def finish(stamp):
            row, start, pos = stamp
            row.update(seconds=time.monotonic()-start, load1_after=load(), output_bytes=path.stat().st_size,
                       peak_rss_bytes=max([row["start_rss_bytes"]] + [v[0] for v in monitor.samples[pos:]]))
            monitor.loads.extend((row["load1_before"], row["load1_after"]))
            records.append(row)
            print("D", series, attempt, row["phase"], row["seconds"], flush=True)
        try:
            stamp = mark("open")
            app.start(str(path))
            app.ready("sheet")
            app.wait("""(() => {const e=document.querySelector('#cell-editor');
                if (!e || e.disabled || e.readOnly) return false;
                e.focus(); return document.activeElement===e &&
                !!document.querySelector('.grid tr[data-row="0"] td[data-column="0"][aria-selected="true"]')})()""")
            finish(stamp)
            assert app.js("return " + VALUES) == before
            stamp = mark("edit")
            app.fill("#cell-editor", "100")
            app.js("""document.querySelector('#cell-editor').dispatchEvent(
                new KeyboardEvent('keydown',{key:'Enter',bubbles:true,cancelable:true}))""")
            app.wait(VALUES + ".every((v,i)=>v===arguments[0][i])", after)
            app.js("const done=arguments[0]; requestAnimationFrame(()=>requestAnimationFrame(()=>done(true)))",
                   asynchronous=True)
            finish(stamp)
            assert path.read_bytes() == data
            stamp = mark("save_reopen")
            app.click("#save")
            app.wait("!document.querySelector('#receipt').hidden && document.querySelector('#status').textContent==='保存済み'")
            close_app(app)
            saved = path.read_bytes()
            assert expected(saved) == after
            app.start(str(path))
            app.ready("sheet")
            shown = app.js("return " + VALUES)
            assert shown == after and path.read_bytes() == saved
            finish(stamp)
            close_app(app)
        finally:
            app.stop()
            monitor.stop.set()
            monitor.thread.join()
        unexpected = [str(p.relative_to(tmp)) for p in tmp.rglob("*") if p.is_file()]
        assert not unexpected, unexpected
        high, group = max(monitor.samples, key=lambda x:x[0])
        assert any(name.startswith("WebKitWeb") for _, name, _ in group), group
        maximum = max(monitor.loads + [load()])
        for r in records:
            r["details"]["max_load1"] = maximum
        result = dict(series=series, attempt=attempt, commit=commit, load1_max=maximum,
                      valid=maximum < 16, before=before, saved=shown, input_sha256=sha256(data).hexdigest(),
                      saved_sha256=sha256(saved).hexdigest(), group_peak_bytes=high, processes=group,
                      samples=len(monitor.samples), temp_files=unexpected)
    assert not work.exists()
    return records, result


def write(path, data):
    with path.open("a") as f:
        print(json.dumps(data, ensure_ascii=False, separators=(",", ":")), file=f)


def main():
    binary = Path(sys.argv[1]).resolve(strict=True)
    out = Path(sys.argv[2]).resolve() / "b115"
    out.mkdir()
    runner = runner_info()
    commit = subprocess.check_output(["git", "-C", ROOT, "rev-parse", "HEAD"], text=True).strip()
    data = sheet(10_000)
    ledger = json.loads((Path(__file__).parent / "records/inputs.json").read_text())
    assert sha256(data).hexdigest() == next(v["sha256"] for v in ledger if v["case"] == "jsheet_100")
    before = expected(data)
    obj = json.loads(data)
    obj["sheets"][0]["rows"][0]["cells"][uid(100)] = 100
    after = expected(json.dumps(obj))
    assert all(x != y for x, y in zip(before, after, strict=True))
    rows = []
    for series in (1, 2, 3):
        attempt = 0
        while True:
            while load() >= 16:
                time.sleep(5)
            attempt += 1
            result, check = run(binary, data, before, after, out, series, attempt, commit)
            check["runner"] = runner
            if check["valid"]:
                rows.extend(result)
                if series == 3:
                    check["summary"] = summarize(rows)
            write(out / "checks.jsonl", check)
            print("B115-D", json.dumps(check), flush=True)
            for row in result:
                write(out / ("measurements.jsonl" if check["valid"] else "invalid.jsonl"), row)
            if check["valid"]:
                break
    summary = check["summary"]
    print("B115-D summary", json.dumps(summary), flush=True)
    if summary["open_median_seconds"] > 60:
        sys.exit("D1 opening median exceeded 60 seconds")
    if summary["edit_max_seconds"] > 10:
        sys.exit("D2′ edit exceeded 10 seconds")


if __name__ == "__main__":
    main()
