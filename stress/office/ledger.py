"""Serialize the reviewed TOML ledger for the product adapter. No mutation."""
import json
import sys
import tomllib
from pathlib import Path

root = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(root / "gen/tests"))
from catalog import arguments, inventory

rows = []
for path in sorted((root / "cases").glob("*.toml")):
    with path.open("rb") as stream:
        rows.extend(tomllib.load(stream)["case"])
inventory(rows)
assert len(rows) == 88
for case in rows:
    case["args"] = arguments(case)
Path(sys.argv[1]).write_text(json.dumps({case["id"]: case for case in rows}))
