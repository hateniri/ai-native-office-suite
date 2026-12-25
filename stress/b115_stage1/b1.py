"""115-B B-1: PDF export of one large PNG on each of one or four slides."""
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys

from f2 import HERE, assess, b0, generate, peak, read, run_trials, samples

DECKS = ["png_1", "png_4"]
PIXELS = (10_000, 9_999)


def decks(inputs):
    entries = []
    for case, n in zip(DECKS, [1, 4], strict=True):
        # Keep the nearly square image inside the 800-unit-high body slot.
        data, assets = generate.slides(n, pixels=PIXELS, body_width=560)
        (inputs / (case + ".jslide")).write_bytes(data)
        images = [dict(path=path, bytes=len(buf), sha256=sha256(buf).hexdigest())
                  for path, buf in assets.items()]
        assert len(set(i["sha256"] for i in images)) == n
        entries.append(dict(case=case, seed=generate.SEED, slides=n, pixels=PIXELS,
                            pixels_per_png=PIXELS[0] * PIXELS[1], png=images,
                            input_bytes=len(data), sha256=sha256(data).hexdigest()))
    assert entries[0]["png"][0] == entries[1]["png"][0]
    return entries


def measure(folder):
    trace = []

    def observe(label, env):
        # Observe the test PID, not the cargo or nextest parent. A marker is
        # present only between setup and the end of the timed PDF operation.
        try:
            pid = (Path(env["B0_AUDIT"]) / "render.pid").read_text()
            if not pid.isdecimal():
                return
            status = Path("/proc", pid, "status").read_text().splitlines()
        except (FileNotFoundError, ProcessLookupError):
            return
        rss = next((int(s.split()[1]) * 1024 for s in status if s.startswith("VmRSS:")), None)
        if rss:
            trace.append(dict(label=label, observed_at=b0.now(), rss_bytes=rss))

    run_trials(folder, DECKS, decks, "test(/^stress::b1::/)", suite="b1",
               phases=["pdf"], observe=observe)
    for row in trace:
        b0.write(folder / "rss.jsonl", row)


def report(folder):
    groups = samples(folder, DECKS, ["pdf"])
    inputs = json.loads((folder / "inputs.json").read_text())
    checks = read(folder / "checks.jsonl")
    trace = read(folder / "rss.jsonl")
    assert inputs[0]["png"][0] == inputs[1]["png"][0]
    peaks = []
    print("| 枚数 | 回 | 秒 | 開始 MB | VmHWM MB | 採用 MB | PDF B | 1分負荷の最大値 |")
    print("|---:|---:|---:|---:|---:|---:|---:|---:|")
    for case, entry, n in zip(DECKS, inputs, [1, 4], strict=True):
        assert entry["case"] == case and entry["slides"] == n
        assert entry["pixels"] == list(PIXELS) and entry["pixels_per_png"] == 99_990_000
        rows = groups[case, "pdf"]
        for i, r in sorted(rows.items()):
            c, = [c for c in checks if c["case"] == case and c["series"] == i and c["valid"]]
            assert c["pages"] == r["details"]["pages"] == n
            assert c["png_sha256"] == [item["sha256"] for item in entry["png"]]
            assert len(set(c["png_sha256"])) == len(set(p["object"] for p in c["images"])) == n
            assert [p["page"] for p in c["images"]] == list(range(1, n + 1))
            assert all((p["width"], p["height"]) == PIXELS for p in c["images"])
            assert any(t["label"] == f"{case}-{i}-{c['attempt']}" for t in trace)
            print(f"| {n} | {i} | {r['seconds']:.6f} | {r['start_rss_bytes']/1e6:.2f} "
                  f"| {r['peak_rss_bytes']/1e6:.2f} | {peak(r)/1e6:.2f} | {r['output_bytes']:,} "
                  f"| {r['details']['max_load1']:.2f} |")
        times = [r["seconds"] for r in rows.values()]
        rss = [peak(r) for r in rows.values()]
        peaks.append(max(rss))
        print(f"| {n} | 中央値 | {median(times):.6f} | — | — | {median(rss)/1e6:.2f} | — | — |")
        print(f"| {n} | 最大値 | {max(times):.6f} | — | — | {max(rss)/1e6:.2f} | — | — |")
    print(f"\n4枚と1枚のピークRSS最大値の差は {(peaks[1]-peaks[0])/1e6:+.2f} MB。")


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    if len(sys.argv) == 3:
        folder = Path(sys.argv[1]).resolve()
        assess(Path(sys.argv[2]).resolve())
        measure(folder)
    elif len(sys.argv) == 1:
        folder = HERE / "b1"
    else:
        sys.exit("usage: b1.py [new_output_dir f2_results_dir]")
    report(folder)
