"""Compare real CSS widths after font readiness, across the engines in this run."""
from itertools import combinations
import json
from pathlib import Path
import sys


def compare(files):
    reports = [json.loads(path.read_text(encoding="utf8")) for path in files]
    assert len(reports) >= 2, "Two engine measurements are required"
    for a, b in combinations(reports, 2):
        def widths(r):
            return {(v["tool"], v["width"], v["height"]): v["body_width"] for v in r["views"]}
        aw, bw = widths(a), widths(b)
        required = {(tool, w, h) for tool in ("document", "sheet", "slides", "contract")
                    for w, h in [(1280, 640), (1536, 784)]}
        assert required <= aw.keys() and required <= bw.keys()
        for key in required:
            assert aw[key] == bw[key], (a["engine"], b["engine"], key, aw[key], bw[key])
        assert a["warnings"] == b["warnings"]
        assert a["pdf_geometry"] == b["pdf_geometry"]
        print(a["platform"], a["engine"], b["platform"], b["engine"], "8 rooms, identical body widths and overflow results")


if __name__ == "__main__":
    compare(sorted(Path(sys.argv[1]).rglob("*.json")))
