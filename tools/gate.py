#!/usr/bin/env python3
"""Accept a review only for the exact commit and SHA256SUMS.txt under review."""

import hashlib
from pathlib import Path
import re
import sys


def check(review, commit, sums):
    if not re.fullmatch(r"[0-9a-f]{40}", commit):
        raise SystemExit("GATE NG: expected commit must be 40 lowercase hex digits")
    lines = review.read_text(encoding="utf-8").split("\n")
    expected = {
        "VERDICT": "OK",
        "COMMIT": commit,
        "SUMS": hashlib.sha256(sums.read_bytes()).hexdigest(),
    }
    for key, value in expected.items():
        # Count malformed or conflicting declarations too. Never trim the value.
        label = re.compile(rf"\s*{key}\s*:", re.IGNORECASE)
        records = [line for line in lines if label.match(line)]
        if len(records) != 1:
            raise SystemExit(f"GATE NG: expected one {key} line, found {len(records)}")
        if records[0] != f"{key}: {value}":
            raise SystemExit(f"GATE NG: expected exactly {key}: {value}")


if __name__ == "__main__":
    if len(sys.argv) != 4:
        raise SystemExit("usage: gate.py <review> <expected-commit> <SHA256SUMS.txt>")
    try:
        check(Path(sys.argv[1]), sys.argv[2], Path(sys.argv[3]))
    except (OSError, UnicodeError) as error:
        raise SystemExit(f"GATE NG: {error}")
    print("GATE OK")
