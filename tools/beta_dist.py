"""Gather the Desktop workflow artifacts into one beta distribution folder.

Check all four packages against the provenance, sizes and SHA-256 recorded by
the jobs. Publish the folder with SHA256SUMS.txt and its sibling manifest only
after all checks pass.
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import tempfile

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


def assemble(output, folders, run_id, commit):
    version = json.loads(
        (ROOT / "crates/office-desktop/tauri.conf.json").read_text(encoding="utf-8")
    )["version"]
    if not re.fullmatch(r"\d+\.\d+\.\d+-beta\.[1-9]\d*", version):
        raise SystemExit(f"not a beta version: {version}")
    expected = {f"JKOffice-{version}-{suffix}": kind for suffix, kind in KINDS.items()}
    provenance = dict(version=version, commit=commit, run_id=run_id)
    output.mkdir()
    found = {}
    for folder in folders:
        for record in json.loads((folder / "packages.json").read_text(encoding="utf-8")):
            name = record["name"]
            if name not in expected or name in found:
                raise SystemExit(f"unexpected or repeated package: {name}")
            for field, value in provenance.items():
                if not value or record.get(field) != value:
                    raise SystemExit(f"{name}: missing or mismatched {field} in packages.json")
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
    return dict(version=version, commit=commit, actions_run=run_id, objects=objects)


def require_unused(path):
    if os.path.lexists(path):
        raise SystemExit(f"{path} already exists; refusing to overwrite")


def gather(output, folders, run_id, commit):
    manifest = output.parent / f"{output.name}.manifest.json"
    require_unused(output)
    require_unused(manifest)
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent, prefix=".partial-") as temp:
        staged = Path(temp) / "dist"
        data = assemble(staged, folders, run_id, commit)
        text = json.dumps(data, indent=2, ensure_ascii=False)
        staged_manifest = Path(temp) / "dist.manifest.json"
        staged_manifest.write_text(text + "\n", encoding="utf-8")

        # Linking the complete manifest claims this name exclusively, even if
        # another gather passed the initial checks at the same time.
        manifest.hardlink_to(staged_manifest)
        try:
            require_unused(output)
            staged.rename(output)
        except BaseException:
            if manifest.samefile(staged_manifest):
                manifest.unlink()
            raise
    print(text)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path, help="new folder for the five R2 files")
    parser.add_argument("artifacts", type=Path, nargs="+", help="Desktop artifact folders")
    parser.add_argument("--run-id", required=True)
    parser.add_argument("--commit", required=True)
    args = parser.parse_args()
    try:
        gather(args.output.absolute(), args.artifacts, args.run_id, args.commit)
    except (OSError, ValueError) as error:
        raise SystemExit(str(error))
