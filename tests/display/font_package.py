"""Verify the staged distribution, including fonts accidentally embedded in executables."""
import argparse
import hashlib
import json
import mmap
from pathlib import Path

ASSETS = Path(__file__).resolve().parents[2] / "crates/office-pdf/assets"
PINS = {
    "NotoSansCJKjp-Regular.otf": "68a3fc98800b2a27b371f2fb79991daf3633bd89309d4ffaa6946fd587f375b5",
    "NotoSansCJKjp-Bold.otf": "e53dcb0dcb2922e45d01aae1ebd2f382bb81d4229b18b6b883bd170678af1f76",
    "NotoSerifCJKjp-Regular.otf": "d9854c7a8ef170b5a7932558856fd64eb8de0b007cd823fed6f9f514ad2803d3",
    "NotoSerifCJKjp-Bold.otf": "861a2b2c0e24b23745c262be8c3fdef63f12628f0492fb120ee51aa55c503af8",
    "NotoSansJP-Regular.otf": "dff723ba59d57d136764a04b9b2d03205544f7cd785a711442d6d2d085ac5073",
}


def inspect(directory):
    originals = {name: (ASSETS / name).read_bytes() for name in PINS}
    found = {name: [] for name in PINS}
    for name, data in originals.items():
        assert hashlib.sha256(data).hexdigest() == PINS[name], name
    for path in sorted(directory.rglob("*")):
        if not path.is_file() or path.stat().st_size < min(map(len, originals.values())):
            continue
        with path.open("rb") as file, mmap.mmap(file.fileno(), 0, access=mmap.ACCESS_READ) as contents:
            for name, data in originals.items():
                # Search for each complete original, even in another file or midway through a binary.
                index = contents.find(data[:512])
                while index != -1:
                    if hashlib.sha256(contents[index:index + len(data)]).hexdigest() == PINS[name]:
                        found[name].append([path.relative_to(directory).as_posix(), index])
                    index = contents.find(data[:512], index + 1)
    for name, copies in found.items():
        assert copies == [["fonts/" + name, 0]], (name, copies)
    assert (directory / "fonts/OFL-1.1.txt").read_bytes() == (ASSETS / "OFL-1.1.txt").read_bytes()
    return {name: {"sha256": PINS[name], "locations": copies} for name, copies in found.items()}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("runtime", type=Path)
    print(json.dumps(inspect(parser.parse_args().runtime), indent=2))
