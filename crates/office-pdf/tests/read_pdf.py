"""Read each PDF page with a renderer independent of Pango/Cairo."""
import json
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def ghostscript(args):
    if shutil.which("gs"):
        subprocess.run(args, check=True)
        return
    sys.dont_write_bytecode = True
    sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "src"))
    from ghostscript import run_library
    run_library(args)


def extract(path):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        ghostscript(["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE",
                     "-sDEVICE=txtwrite", "-dTextFormat=3",
                     f"-sOutputFile={root}/page-%d.txt", "-f", str(path.resolve())])
        count = len(list(root.glob("page-*.txt")))
        if not count:
            raise ValueError("PDF reader found zero pages")
        return [(root / f"page-{i}.txt").read_text(encoding="utf-8")
                for i in range(1, count + 1)]


if __name__ == "__main__":
    print(json.dumps(extract(Path(sys.argv[1])), ensure_ascii=False))
