"""Extract searchable text independently with Poppler, retaining page boundaries."""
import json
from pathlib import Path
import subprocess
import sys


def extract(path):
    text = subprocess.check_output(
        ["pdftotext", "-layout", "-enc", "UTF-8", str(path.resolve()), "-"]
    ).decode("utf-8")
    if not text.endswith("\f"):
        raise ValueError("PDF reader returned no final page boundary")
    return text[:-1].split("\f")


if __name__ == "__main__":
    print(json.dumps(extract(Path(sys.argv[1])), ensure_ascii=False))
