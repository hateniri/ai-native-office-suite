"""Run one ordered 115-B stage using the B-0 and B-1 adapters."""
from hashlib import sha256
import json
from pathlib import Path
from statistics import median
import sys

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent / "b115_stage1"))
from f2 import generate as gen, peak, read, run_trials, samples

L4 = {"l4_exact": (10_000, 5_000), "l4_record": (5_000, 5_000)}


FULL = {
    "jsheet_100": ([15, 8, 15, 15, 30], 983),
    "jslide_100": ([2] * 5, 609),
    "jmd_100": ([2] * 5, 757),
}
PHASES = ["open", "edit", "save", "reload", "pdf"]


def make(case, folder):
    if case.startswith("jsheet_"):
        n = int(case.split("_")[1]) * 100
        return put(folder, case, "jsheet", gen.sheet(n), rows=n, columns=20, formulas=2*n)
    if case.startswith("jslide_"):
        n = int(case.split("_")[1])
        data, images = gen.slides(n)
        return put(folder, case, "jslide", data, images, slides=n, pixels=[320, 180])
    if case == "jmd_100":
        images = {f"assets/{gen.uid(10000+i)}.png": gen.png(4000, 3000, i) for i in range(4)}
        return put(folder, case, "jmd", gen.document(100, images), images, characters=100000,
                   pixels=[4000, 3000])
    pixels = L4[case]
    data, images = gen.slides(1, pixels=pixels, body_width=560)
    return put(folder, case, "jslide", data, images, pixels=pixels)


def put(folder, case, ext, data, images=None, **info):
    path = folder / f"{case}.{ext}"
    path.write_bytes(data)
    ledger = dict(case=case, seed=gen.SEED, input_bytes=len(data),
                  sha256=sha256(data).hexdigest(), **info)
    if images:
        ledger["assets"] = {k: sha256(v).hexdigest() for k, v in images.items()}
    return [ledger]


def execute(root, case, phases):
    dest = root / case
    run_trials(dest, [case], lambda folder: make(case, folder), f"test(=stress::b2::{case})",
               suite="b2", phases=phases)
    return samples(dest, [case], phases)


def l4(root, case, measure):
    if measure:
        execute(root, case, ["pdf"])
    path = root / case
    entries = samples(path, [case], ["pdf"])[case, "pdf"].values()
    item, = json.loads((path / "inputs.json").read_text())
    for check in read(path / "checks.jsonl"):
        assert check["pages"] == 1
        img, = check["images"]
        assert img["page"] == 1 and (img["width"], img["height"]) == L4[case]
        assert check["png_sha256"] == list(item["assets"].values())
    seconds = median(r["seconds"] for r in entries)
    rss = max(map(peak, entries))
    print(case, "median", seconds, "peak", rss, flush=True)
    return rss <= 1_000_000_000 and seconds <= 45


def check_office(root, case, limits):
    path = root / case
    data = samples(path, [case], PHASES)
    entry, = json.loads((path / "inputs.json").read_text())
    checks = [c for c in read(path / "checks.jsonl") if c["valid"]]
    assert len({c["saved_sha256"] for c in checks}) == 1
    for c in checks:
        i = c["series"]
        assert c["assets"] == entry.get("assets", {})
        assert c["input_sha256"] == data[case, "open"][i]["details"]["revision"]
        assert c["saved_sha256"] != c["input_sha256"]
        for phase in ("save", "reload"):
            r = data[case, phase][i]
            assert c["saved_sha256"] == r["details"]["revision"]
            assert r["output_bytes"] == data[case, "edit"][i]["output_bytes"]
        assert c["pages"] == data[case, "pdf"][i]["details"]["pages"] > 0
        if case.startswith("jsheet"):
            assert data[case, "edit"][i]["details"]["edits"] == 10
        elif case.startswith("jslide"):
            assert c["pages"] == c["images"] == entry["slides"]
            assert c["image_pages"] == list(range(1, c["pages"] + 1))
        else:
            assert c["images"] == 0 and c["alt_labels"] == len(c["assets"]) == 4
    times = [median(r["seconds"] for r in data[case, p].values()) for p in PHASES]
    rss = max(peak(r) for key in data for r in data[key].values())
    print(case, times, rss, flush=True)
    return all(t <= limit for t, limit in zip(times, limits[0], strict=True)) and rss <= limits[1] * 1e6


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    action, directory = sys.argv[1:]
    root = Path(directory).resolve()
    if action == "gate":
        if not l4(root, "l4_exact", True):
            l4(root, "l4_record", True)
            sys.exit("L4 stop")
    elif action in ("full", "verify-full"):
        if not l4(root, "l4_exact", False):
            sys.exit("L4 stop")
        results = []
        for case, limits in FULL.items():
            if action == "full":
                execute(root, case, PHASES)
            results.append(check_office(root, case, limits))
        if not all(results):
            sys.exit("S threshold exceeded")
    elif action == "check":
        if not l4(root, "l4_exact", False):
            sys.exit("L4 stop")
    else:
        sys.exit("unknown stage")
