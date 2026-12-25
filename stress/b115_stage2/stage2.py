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


def make(case, folder):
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


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    action, directory = sys.argv[1:]
    root = Path(directory).resolve()
    if action == "gate":
        if not l4(root, "l4_exact", True):
            l4(root, "l4_record", True)
            sys.exit("L4 stop")
    elif action == "check":
        if not l4(root, "l4_exact", False):
            sys.exit("L4 stop")
    else:
        sys.exit("unknown stage")
