"""Boundary inputs and checks for 115-B. The first L4 case runs separately."""
from hashlib import sha256
from io import BytesIO
import json
from pathlib import Path
from statistics import median
from struct import pack
import sys
from zipfile import ZipFile, ZipInfo, ZIP_DEFLATED
import zlib

from stage2 import FULL, PHASES, check_office, execute, gen, l4, peak, put, read, run_trials, samples

EXACT = {
    "jsheet_200": ([30, float("inf"), 30, 30, 60], 1000),
    "jslide_1000": ([15, float("inf"), 15, 15, 45], 1000),
}
ERRORS = {
    "l1_over": ("行数", "20001", "20000"),
    "l2_over": ("セル数", "400001", "400000"),
    "l3_over": ("枚数", "1001", "1000"),
    "l4_over": ("1画像画素数", "50000001", "50000000"),
    "l5_header": ("1画像画素数", "400000000", "50000000"),
    "l6_over": ("合計画素数", "400000001", "400000000", "画像資産数 9"),
    "l7_zip": ("展開後合計サイズ", "268435457", "268435456"),
}
ORDER = ["jsheet_200", "l1_over", "l2_over", "jslide_1000", "l3_over", "l4_record",
         "l4_over", "l5_header", "l6_exact", "l6_over", "l6_reuse", "l7_zip"]


def zip_excess():
    # Stream the padding; only the compressed package is held in memory.
    main = gen.sheet(1)
    member = "meta/padding.bin"
    files = [dict(path="sheet.jsheet", sha256=gen.digest(main)), dict(path=member, sha256="0"*64)]
    manifest = dict(format="jsheet", format_version="1.0", main=files[0]["path"], files=files)
    budget = 256 * 1024**2 + 1
    count = budget - len(gen.encode(manifest)) - len(main)
    chunk = bytes(1024 * 1024)
    buf = BytesIO()
    with ZipFile(buf, "w") as z:
        info = ZipInfo(member)
        info.compress_type = ZIP_DEFLATED
        digest = sha256()
        with z.open(info, "w") as f:
            for start in range(0, count, len(chunk)):
                block = chunk[:count-start]
                digest.update(block)
                f.write(block)
        files[1]["sha256"] = digest.hexdigest()
        z.writestr(ZipInfo("manifest.json"), gen.encode(manifest))
        z.writestr(ZipInfo(files[0]["path"]), main)
        assert sum(m.file_size for m in z.infolist()) == budget
    return buf.getvalue()


def special(case, folder):
    if case == "l1_over":
        return put(folder, case, "jsheet", gen.sheet(20_001), rows=20_001, columns=20)
    if case == "l2_over":
        doc = json.loads(gen.sheet(7))
        table = doc["sheets"][0]
        # 7 x 57,143 = 400,001; all seven rows remain well below the row limit.
        for j in range(20, 57_143):
            key = gen.uid(500_000 + j)
            table["columns"].append(dict(id=key, name=f"列{j}", type="number"))
            for row in table["rows"]:
                row["cells"][key] = 1
        return put(folder, case, "jsheet", gen.encode(doc), rows=7, columns=57_143)
    if case == "l3_over":
        data, assets = gen.slides(1001)
        return put(folder, case, "jslide", data, assets, slides=1001)
    if case == "l7_zip":
        return put(folder, case, "jsheet", zip_excess(), uncompressed=268_435_457)
    n = {"l4_over": 1, "l5_header": 1, "l6_exact": 8, "l6_over": 9, "l6_reuse": 8}[case]
    raw, small = gen.slides(n, pixels=(1, 1), body_width=560)
    with ZipFile(BytesIO(raw)) as z:
        deck = json.loads(z.read("slides.jslide"))
    assets, sizes = {}, {}
    for i, path in enumerate(small):
        size = (10_000, 5_000)
        if case == "l4_over":
            size = (42_123, 1_187)
        if case == "l6_reuse" and i > 0:
            deck["slides"][i]["blocks"][0]["items"][2]["attrs"]["src"] = next(iter(assets))
            continue
        if case == "l5_header":
            size = (20_000, 20_000)
            data = bytearray(small[path])
            data[16:24] = pack(">II", *size)
            data[29:33] = pack(">I", zlib.crc32(data[12:29]))
            assets[path] = bytes(data)
        else:
            if i == 8:
                size = (1, 1)
            assets[path] = gen.png(*size, i)
        sizes[path] = size
    assert len({gen.digest(v) for v in assets.values()}) == len(assets)
    data = gen.package("slides.jslide", gen.encode(deck), assets)
    return put(folder, case, "jslide", data, assets, sizes=sizes, slides=n,
               total_pixels=sum(w*h for w, h in sizes.values()))


def phases(case):
    if case in EXACT:
        return PHASES
    if case in ERRORS:
        return ["open"]
    if case == "l6_exact":
        return ["open", "save", "reload", "pdf"]
    return ["pdf"]


def run(root, case, measure):
    if case == "l4_record":
        l4(root, case, measure)
        return True
    if case in EXACT:
        if measure:
            execute(root, case, PHASES)
        return check_office(root, case, EXACT[case])
    folder = root / case
    if measure:
        run_trials(folder, [case], lambda dest: special(case, dest), f"test(=stress::b2::{case})",
                   suite="b2", phases=phases(case))
    data = samples(folder, [case], phases(case))
    entry, = json.loads((folder / "inputs.json").read_text())
    rss = max(peak(r) for k in data for r in data[k].values())
    checks = [c for c in read(folder / "checks.jsonl") if c["valid"]]
    if case in ERRORS:
        times = [r["seconds"] for r in data[case, "open"].values()]
        for c in checks:
            assert all(v in c["message"] for v in ERRORS[case]), c
            if "sizes" in entry:
                path = list(entry["sizes"])[-1]
                assert c["location"] == path and path in c["message"]
        print(case, median(times), rss, checks[0]["message"], flush=True)
        return median(times) <= 10 and rss <= (1000 if case[:2] in ("l1", "l2", "l3") else 512)*1e6
    for c in checks:
        pngs = list(entry["assets"].values())
        repeat = case == "l6_reuse"
        assert len(pngs) == (1 if repeat else 8)
        assert c["png_sha256"] == (pngs*8 if repeat else pngs)
        assert c["pages"] == 8 and [v["page"] for v in c["images"]] == list(range(1, 9))
        assert all((v["width"], v["height"]) == (10_000, 5_000) for v in c["images"])
        if not repeat:
            assert len({v["object"] for v in c["images"]}) == 8
            i = c["series"]
            saved, reopened = data[case, "save"][i], data[case, "reload"][i]
            assert saved["output_bytes"] == reopened["output_bytes"] and reopened["details"]["matched"]
    seconds = median(r["seconds"] for r in data[case, "pdf"].values())
    print(case, seconds, rss, flush=True)
    return seconds <= 45 and rss <= 1_000_000_000


if __name__ == "__main__":
    if not __debug__:
        sys.exit("Python assertions required")
    action, directory = sys.argv[1:]
    root = Path(directory).resolve()
    assert action in ("run", "check", "resume")
    if not l4(root, "l4_exact", False):
        sys.exit("L4 stop")
    for name, limits in FULL.items():
        check_office(root, name, limits)
    statuses = {}
    for name in ORDER:
        fresh = action == "run" or (action == "resume" and not (root / name).exists())
        statuses[name] = run(root, name, fresh)
    if not all(statuses.values()):
        sys.exit(f"Over threshold: {[case for case in ORDER if not statuses[case]]}")
