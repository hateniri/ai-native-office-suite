"""Inspect the actual installed package using the display suite's original-font scanner."""

import argparse
import contextlib
import hashlib
import json
import mmap
import os
from pathlib import Path
import plistlib
import shutil
import subprocess
import sys
import tempfile
import xml.etree.ElementTree as ET

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "display"))
from font_package import inspect

CONFIG = json.loads(
    (Path(__file__).resolve().parents[2] / "crates/office-desktop/tauri.conf.json")
    .read_text(encoding="utf-8")
)


def run(*args, **kwargs):
    return subprocess.check_output(
        list(args), text=True, encoding="utf-8", **kwargs
    ).strip()


def verify(path, tree, kind):
    exe = "jk-office.exe" if kind == "nsis" else "jk-office"
    (main,) = (p for p in tree.rglob(exe) if p.is_file() and not p.is_symlink())
    sidecar = main.with_name("office-pdf" + (".exe" if kind == "nsis" else ""))
    assert sidecar.is_file(), sidecar
    (fontdir,) = (
        p.parent for p in tree.rglob("OFL-1.1.txt") if p.parent.name == "fonts"
    )
    expected_id = "jp.co.datavault.office"
    display_name = "JKオフィス"
    with (
        main.open("rb") as binary,
        mmap.mmap(binary.fileno(), 0, access=mmap.ACCESS_READ) as image,
    ):
        assert image.find(expected_id.encode()) >= 0, (
            main,
            "packaged Tauri identifier",
        )
    metadata = []
    if kind == "deb":
        assert run("dpkg-deb", "-f", path, "Package") == "jk-office"
        assert run("dpkg-deb", "-f", path, "Version") == CONFIG["version"]
        assert run("dpkg-deb", "-f", path, "Maintainer") == CONFIG["bundle"]["publisher"]
    if kind in ("deb", "appimage"):
        (desktop,) = (
            p
            for p in tree.rglob("jk-office.desktop")
            if p.is_file() and not p.is_symlink() and "applications" in p.parts
        )
        content = desktop.read_text()
        component = ET.parse(
            next(tree.rglob("jp.co.datavault.office.metainfo.xml"))
        ).getroot()
        assert (
            component.findtext("id") == "jp.co.datavault.office"
            and component.findtext("name") == "JKオフィス"
        )
        assert component.findtext("launchable") == desktop.name
        mime = next(tree.rglob("jp.co.datavault.office.xml")).read_text()
        metadata.extend([content, ET.tostring(component, encoding="unicode"), mime])
        assert all(
            f'pattern="*.{suffix}"' in mime for suffix in ("jmd", "jsheet", "jslide")
        )
        assert "Name=JKオフィス" in content and "Exec=jk-office %F" in content, content
        assert all(
            ext in content
            for ext in (
                "application/x-jk-jmd",
                "application/x-jk-jsheet",
                "application/x-jk-jslide",
            )
        )
    if kind == "nsis":
        command = "(Get-Item -LiteralPath $env:JK_CHECK_EXE).VersionInfo.ProductName"
        actual = run(
            "pwsh",
            "-NoProfile",
            "-Command",
            command,
            env=dict(os.environ, JK_CHECK_EXE=str(main)),
        )
        assert actual == display_name, actual
        metadata.append(actual)
    if kind == "dmg":
        info = plistlib.loads((main.parent.parent / "Info.plist").read_bytes())
        metadata.append(plistlib.dumps(info).decode())
        assert info["CFBundleIdentifier"] == expected_id
        assert info.get("CFBundleDisplayName", info["CFBundleName"]) == "JKオフィス"
        assert info["CFBundleExecutable"] == "jk-office"
        assert info["CFBundleShortVersionString"] == CONFIG["version"]
        assert info["CFBundleVersion"] == CONFIG["bundle"]["macOS"]["bundleVersion"]
        assert {
            s
            for item in info["CFBundleDocumentTypes"]
            for s in item["CFBundleTypeExtensions"]
        } >= {"jmd", "jsheet", "jslide"}
    obsolete = ("文書エディター", "Office Editor", "org.example")
    counts = {name: sum(value.count(name) for value in metadata) for name in obsolete}
    assert metadata and not any(counts.values()), counts
    # Preserve the entire extracted file set. Only move the canonical resource
    # directory to the relative location expected by the batch-112 scanner.
    with tempfile.TemporaryDirectory() as view:
        root = Path(view)
        for source in tree.rglob("*"):
            if not source.is_file() or source.is_symlink():
                continue
            rel = (
                Path("fonts") / source.relative_to(fontdir)
                if source.is_relative_to(fontdir)
                else Path("contents") / source.relative_to(tree)
            )
            dest = root / rel
            dest.parent.mkdir(parents=True, exist_ok=True)
            try:
                os.link(source, dest)
            except OSError:
                shutil.copyfile(source, dest)
        found = inspect(root)
    return dict(
        identifier=expected_id,
        display_name=display_name,
        obsolete_metadata_matches=counts,
        executable=main.relative_to(tree).as_posix(),
        sidecar=sidecar.relative_to(tree).as_posix(),
        font_directory=fontdir.relative_to(tree).as_posix(),
        fonts=found,
    )


def check(folder):
    files = json.loads((folder / "packages.json").read_text())
    for package in files:
        path = folder / package["name"]
        assert path.name.isascii() and path.stat().st_size == package["bytes"]
        with path.open("rb") as src:
            assert hashlib.file_digest(src, "sha256").hexdigest() == package["sha256"]
        with tempfile.TemporaryDirectory() as tmp, contextlib.ExitStack() as cleanup:
            tree = Path(tmp) / "installed"
            tree.mkdir()
            kind = package["format"]
            if kind == "deb":
                run("dpkg-deb", "-x", path, tree)
            elif kind == "appimage":
                path.chmod(0o755)
                run(path, "--appimage-extract", cwd=tree)
                tree = tree / "squashfs-root"
            elif kind == "nsis":
                run("7z", "x", "-y", str(path), "-o" + str(tree))
            elif kind == "dmg":
                run(
                    "hdiutil",
                    "attach",
                    "-readonly",
                    "-nobrowse",
                    "-mountpoint",
                    tree,
                    path,
                )
                cleanup.callback(run, "hdiutil", "detach", tree)
            package["installed"] = verify(path, tree, kind)
    (folder / "installed.json").write_text(
        json.dumps(files, indent=2, ensure_ascii=False) + "\n", encoding="utf-8"
    )


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    check(parser.parse_args().folder.resolve())
