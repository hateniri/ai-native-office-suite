"""Check fixture definitions and generated inputs independently of the application."""

from collections import Counter
from hashlib import sha256
from io import BytesIO
from pathlib import Path
import re
import subprocess
import sys
import tomllib
from zipfile import ZipFile

ROOT = Path(__file__).resolve().parents[2]
MIB = 1 << 20
FORMATS = {"jmd": "document.jmd", "jsheet": "sheet.jsheet", "jslide": "slides.jslide"}
LIMITS = {"document": 8 * MIB, "pack": 512 * MIB}
ENTRY = {
    **{fmt: "core." + fmt for fmt in FORMATS},
    "choba-pack": "pack.import",
    "document": "http.document",
    "pack": "http.pack",
}
BASIC = {"empty", "random", "magic", "cut", "drop_last"}


def arguments(case):
    """Map named TOML parameters to positional CLI arguments, independent of key order."""
    op, params = case["generator"], case["params"]
    source = params["source"]
    assert case["entry"] == ("core.package" if op == "package" else ENTRY[source])
    key = {
        "empty": None,
        "drop_last": None,
        "random": "bytes",
        "magic": "bytes",
        "cut": "percent",
        "http": "body_bytes" if "body_bytes" in params else "variant",
        "package": "variant",
        "pack": "variant",
        "text": "variant",
        "formula": "variant",
    }[op]
    assert set(params) == ({"source", key} if key else {"source"})
    return [op, str(case["seed"]), source] + ([str(params[key])] if key else [])


def inventory(cases):
    assert len(cases) >= 60
    assert len({c["id"] for c in cases}) == len(cases)
    assert {c["entry"] for c in cases} == set(ENTRY.values()) | {"core.package"}
    for c in cases:
        arguments(c)
        assert re.fullmatch(r"[a-z0-9-]+", c["id"]), c
        assert re.fullmatch(r"[a-f0-9]{64}", c["sha256"]), c
        assert type(c["seed"]) is int and c["seed"] >= 0
        assert c["guard"] in ("existing", "new") and c["check"].strip()
        assert c["expected"] in ("reject", "accept_preserve")
        assert c["timeout_seconds"] == 5 and c["rss_limit_mib"] > 0
        if c["generator"] == "formula":
            assert c["expected"] == "accept_preserve" and c["evaluation"] == "reject"
        if c["generator"] == "http":
            assert c["http_status"] // 100 == (4 if c["expected"] == "reject" else 2)
    for fmt in FORMATS:
        rows = [c for c in cases if c["params"]["source"] == fmt and c["generator"] in BASIC]
        assert {c["generator"] for c in rows} == BASIC
        assert {c["params"]["percent"] for c in rows if c["generator"] == "cut"} == {10, 25, 50, 90}
    variants = {(c["generator"], c["params"]["variant"]) for c in cases if "variant" in c["params"]}
    assert len(variants) >= 20
    assert {("package", name) for name in ("duplicate", "manifest-limit", "main-limit", "total-limit")} <= variants
    assert {("formula", name) for name in ("cycle", "depth", "over")} <= variants
    for source, limit in LIMITS.items():
        statuses = {c["params"]["body_bytes"]: c["http_status"] for c in cases
                    if c["params"]["source"] == source and "body_bytes" in c["params"]}
        inside = 200 if source == "document" else 422
        assert statuses == {limit - 1: inside, limit: inside, limit + 1: 413}
    print(len(cases), "cases", Counter((c["expected"], c["guard"]) for c in cases))


def check_shape(case, prefix, size):
    op, params = case["generator"], case["params"]
    source = params["source"]
    if op in BASIC:
        seed = (ROOT / "seeds" / FORMATS[source]).read_bytes()
        if op == "empty":
            assert size == 0
        elif op == "cut":
            assert prefix == seed[:len(seed) * params["percent"] // 100]
        elif op == "drop_last":
            assert prefix == seed[:-1] and seed.endswith(b"\n")
        else:
            assert size == params["bytes"]
            assert prefix.startswith(b"PK\x03\x04") == (op == "magic")
    elif op == "http":
        head, _ = prefix.split(b"\r\n\r\n", 1)
        endpoint = "/api/document" if source == "document" else "/api/templates/packs/example.choba-pack"
        assert head.startswith(f"POST {endpoint} HTTP/1.1\r\n".encode())
        if "body_bytes" in params:
            body_size = size - len(head) - 4
            assert body_size == params["body_bytes"]
            assert f"Content-Length: {body_size}".encode() in head.split(b"\r\n")
    elif op in ("package", "pack") and params["variant"] not in ("magic", "tail"):
        assert len(prefix) == size
        with ZipFile(BytesIO(prefix)) as archive:
            lengths = {info.filename: info.file_size for info in archive.infolist()}
            match params["variant"]:
                case "duplicate":
                    assert archive.namelist().count("document.jmd") == 2
                case "manifest-limit":
                    assert lengths["manifest.json"] == MIB + 1
                case "main-limit":
                    assert lengths["document.jmd"] == 64 * MIB + 1
                case "payload-limit":
                    assert lengths["templates/delegation.jmd"] == 64 * MIB + 1
                case "total-limit":
                    assert sum(lengths.values()) == 256 * MIB + 1
                case "local-name":
                    assert prefix[30:43] != archive.infolist()[0].filename.encode()
                case "local-method":
                    assert int.from_bytes(prefix[8:10], "little") != archive.infolist()[0].compress_type


def replay(cases, binary):
    for case in cases:
        digest, size, prefix = sha256(), 0, bytearray()
        with subprocess.Popen([binary, *arguments(case)], stdout=subprocess.PIPE) as proc:
            while block := proc.stdout.read(64 * 1024):
                digest.update(block)
                size += len(block)
                # ZIP metadata is at EOF. Only HTTP needs bounded prefix storage.
                if case["generator"] != "http" or not prefix:
                    prefix.extend(block)
            assert proc.wait() == 0, case["id"]
        assert digest.hexdigest() == case["sha256"], case["id"]
        try:
            check_shape(case, prefix, size)
        except Exception as exc:
            raise AssertionError(case["id"]) from exc
    print(len(cases), "SHA-256 matches and input shape checks complete")


if __name__ == "__main__":
    rows = []
    for path in sorted((ROOT / "cases").glob("*.toml")):
        with path.open("rb") as stream:
            rows.extend(tomllib.load(stream)["case"])
    if sys.argv[1] == "inventory":
        inventory(rows)
    elif sys.argv[1] == "replay":
        replay(rows, sys.argv[2])
    else:
        raise ValueError(sys.argv[1])
