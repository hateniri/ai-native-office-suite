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
# Distribution names: JKOffice-<version>-<os>-<arch>[-setup].<ext> (batch 114).
PLATFORMS = {
    ("x86_64-pc-windows-msvc", "nsis"): "windows-x64-setup",
    ("aarch64-apple-darwin", "dmg"): "macos-aarch64",
    ("x86_64-unknown-linux-gnu", "deb"): "linux-amd64",
    ("x86_64-unknown-linux-gnu", "appimage"): "linux-x86_64",
}


def distribution_name(version, host, kind):
    platform_part = PLATFORMS.get((host, kind))
    if platform_part is None:
        raise SystemExit(f"no distribution name for {kind} built on {host}")
    return f"JKOffice-{version}-{platform_part}{EXTENSIONS[kind]}"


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
    collect_packages(folder, output, host, formats)


def collect_packages(folder, output, host, formats):
    version = json.loads((DESKTOP / "tauri.conf.json").read_text())["version"]
    commit = os.environ.get("GITHUB_SHA") or "local"
    run_id = os.environ.get("GITHUB_RUN_ID") or "local"
    output.mkdir(parents=True, exist_ok=True)
    files = []
    for kind in formats:
        (original,) = (folder / kind).glob("*" + EXTENSIONS[kind])
        name = distribution_name(version, host, kind)
        path = output / name
        shutil.copy2(original, path)
        with path.open("rb") as source:
            digest = hashlib.file_digest(source, "sha256").hexdigest()
        files.append(
            dict(
                format=kind,
                name=name,
                bytes=path.stat().st_size,
                sha256=digest,
                version=version,
                commit=commit,
                run_id=run_id,
            )
        )
    (output / "packages.json").write_text(json.dumps(files, indent=2) + "\n")
    print(json.dumps(files, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--cli", default=os.environ.get("TAURI_CLI", "tauri"))
    args = parser.parse_args()
    build(args.output.resolve(), args.cli)
