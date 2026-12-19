"""Gather the Desktop workflow artifacts into one beta distribution folder.

Each artifact folder holds the packages of one job and its packages.json (sizes
and SHA-256 computed on the runner).  This copies exactly the four beta files,
checks them against those records, and writes SHA256SUMS.txt and manifest.json
for the R2 upload (batch 114).
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import shutil

ROOT = Path(__file__).resolve().parents[1]
BASE_URL = "https://dl.datavault.co.jp/jkoffice"
KINDS = {
    "windows-x64-setup.exe": ("nsis", "application/vnd.microsoft.portable-executable"),
    "macos-aarch64.dmg": ("dmg", "application/x-apple-diskimage"),
    "linux-amd64.deb": ("deb", "application/vnd.debian.binary-package"),
    "linux-x86_64.AppImage": ("appimage", "application/octet-stream"),
}
CACHE = "public, max-age=31536000, immutable"


def sha256(path):
    with path.open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


def gather(output, folders, run_id, commit):
    version = json.loads(
        (ROOT / "crates/office-desktop/tauri.conf.json").read_text(encoding="utf-8")
    )["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+-beta\.[1-9]\d*", version):
        raise SystemExit(f"not a beta version: {version}")
    expected = {f"JKOffice-{version}-{suffix}": kind for suffix, kind in KINDS.items()}
    output.mkdir(parents=True, exist_ok=True)
    if any(output.iterdir()):
        raise SystemExit(f"{output} is not empty; a published version is never overwritten")
    found = {}
    for folder in folders:
        for record in json.loads((folder / "packages.json").read_text()):
            name = record["name"]
            if name not in expected or name in found:
                raise SystemExit(f"unexpected or repeated package: {name}")
            if record["format"] != expected[name][0]:
                raise SystemExit(f"{name} is recorded as {record['format']}")
            target = output / name
            shutil.copyfile(folder / name, target)
            size, digest = target.stat().st_size, sha256(target)
            if (size, digest) != (record["bytes"], record["sha256"]):
                raise SystemExit(f"{name} differs from its job's packages.json")
            found[name] = dict(bytes=size, sha256=digest)
    if set(found) != set(expected):
        raise SystemExit(f"missing packages: {sorted(set(expected) - set(found))}")
    names = sorted(found)
    sums = "".join(f"{found[n]['sha256']}  {n}\n" for n in names)
    (output / "SHA256SUMS.txt").write_text(sums, encoding="utf-8")
    objects = [
        dict(
            name=n,
            key=f"jkoffice/{version}/{n}",
            url=f"{BASE_URL}/{version}/{n}",
            bytes=found[n]["bytes"],
            sha256=found[n]["sha256"],
            content_type=expected[n][1],
            content_disposition=f'attachment; filename="{n}"',
            cache_control=CACHE,
        )
        for n in names
    ]
    sums_path = output / "SHA256SUMS.txt"
    objects.append(
        dict(
            name="SHA256SUMS.txt",
            key=f"jkoffice/{version}/SHA256SUMS.txt",
            url=f"{BASE_URL}/{version}/SHA256SUMS.txt",
            bytes=sums_path.stat().st_size,
            sha256=sha256(sums_path),
            content_type="text/plain; charset=utf-8",
            content_disposition=None,
            cache_control=CACHE,
        )
    )
    manifest = dict(version=version, commit=commit, actions_run=run_id, objects=objects)
    (output.parent / f"{output.name}.manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )
    print(json.dumps(manifest, indent=2, ensure_ascii=False))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="empty folder for the five R2 files")
    parser.add_argument("artifacts", type=Path, nargs="+", help="Desktop artifact folders")
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--commit", required=True)
    args = parser.parse_args()
    gather(args.output.resolve(), [f.resolve() for f in args.artifacts], args.run_id, args.commit)
