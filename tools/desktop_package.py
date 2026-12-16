"""Build the native sidecar and bundle it beside JKOffice on the build host."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[1]
DESKTOP = ROOT / "crates/office-desktop"
SYSTEM = platform.system()
FORMATS = {"Linux": ("deb", "appimage"), "Darwin": ("dmg",), "Windows": ("nsis",)}
EXTENSIONS = {"deb": ".deb", "appimage": ".AppImage", "dmg": ".dmg", "nsis": ".exe"}


def run(args, cwd):
    subprocess.run(args, cwd=cwd, check=True)


def target(cwd):
    return Path(
        json.loads(
            subprocess.check_output(
                ["cargo", "metadata", "--no-deps", "--format-version", "1"], cwd=cwd
            )
        )["target_directory"]
    )


def build(output, cli):
    cli = shutil.which(cli) or cli
    host = next(
        line.split(": ", 1)[1]
        for line in subprocess.check_output(["rustc", "-vV"], text=True).splitlines()
        if line.startswith("host: ")
    )
    suffix = ".exe" if SYSTEM == "Windows" else ""
    run(
        [
            "cargo",
            "build",
            "--locked",
            "--release",
            "--target",
            host,
            "-p",
            "office-pdf",
        ],
        ROOT,
    )
    binaries = DESKTOP / "binaries"
    binaries.mkdir(exist_ok=True)
    shutil.copy2(
        target(ROOT) / host / "release" / ("office-pdf" + suffix),
        binaries / ("office-pdf-" + host + suffix),
    )
    formats = FORMATS[SYSTEM]
    run(
        [
            cli,
            "build",
            "--ci",
            "--target",
            host,
            "--bundles",
            ",".join(formats),
            "--config",
            "tauri.bundle.conf.json",
            "--",
            "--locked",
        ],
        DESKTOP,
    )
    folder = target(DESKTOP) / host / "release/bundle"
    version = json.loads((DESKTOP / "tauri.conf.json").read_text())["version"]
    output.mkdir(parents=True, exist_ok=True)
    files = []
    for kind in formats:
        (original,) = (folder / kind).glob("*" + EXTENSIONS[kind])
        name = (
            f"JKOffice-{version}-{host}"
            + ("-setup" if kind == "nsis" else "")
            + EXTENSIONS[kind]
        )
        path = output / name
        shutil.copy2(original, path)
        with path.open("rb") as source:
            digest = hashlib.file_digest(source, "sha256").hexdigest()
        files.append(
            dict(format=kind, name=name, bytes=path.stat().st_size, sha256=digest)
        )
    (output / "packages.json").write_text(json.dumps(files, indent=2) + "\n")
    print(json.dumps(files, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cli", default=os.environ.get("TAURI_CLI", "tauri"))
    args = parser.parse_args()
    build(args.output.resolve(), args.cli)
