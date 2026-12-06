"""Assemble the pinned XLSX/XLS corpus from fixtures and official downloads."""
import argparse
import csv
from hashlib import sha256
from pathlib import Path
import tempfile
from urllib.request import urlopen

CATALOG = Path(__file__).resolve().parent
FIXTURES = CATALOG.parent / "crates/office-convert/tests/fixtures"


def prepare(output):
    output.parent.mkdir(parents=True, exist_ok=True)
    if output.exists():
        raise SystemExit(f"新しい入力フォルダを指定してください: {output}")
    with tempfile.TemporaryDirectory(dir=output.parent) as tmp, (CATALOG / "inputs.tsv").open(encoding="utf-8") as manifest:
        staging = Path(tmp) / "inputs"
        for row in csv.DictReader(manifest, delimiter="\t"):
            name = row["input"]
            if row["fixture"]:
                data = (FIXTURES / row["fixture"]).read_bytes()
            else:
                try:
                    with urlopen(row["download"], timeout=45) as response:
                        data = response.read()
                except OSError as error:
                    raise SystemExit(f"{name}: {row['download']}: {error}") from error
            actual = sha256(data).hexdigest()
            if actual != row["sha256"]:
                raise SystemExit(f"{name}: SHA-256 {actual}, expected {row['sha256']}")
            path = staging / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as destination:
                destination.write(data)
        staging.rename(output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    prepare(parser.parse_args().output)
