"""Compare Windows third-party notices with the fixed index in docs/THIRD_PARTY_NOTICES_INDEX.json.

verify DIR      Check a copied licenses/ directory against the index. No network, no regeneration.
                This is the check used when packaging a distribution.
regenerate      Regenerate all notices online (cargo fetch, checksum-pinned HTTPS downloads) into a new
                work directory and compare the result with the index. Used to detect upstream or code drift.

Exit status, for both commands: 0 when every file matches, 1 when any file differs, is missing or
is extra, 2 when the check cannot be made. Exit 2 covers an index that is missing, unreadable or
malformed, a verify directory that does not exist or cannot be read (the directory itself, any
directory below it, a directory that can be listed but not entered, or any entry or file in it),
and any failure while regenerating (a command exits non-zero or is missing, an input file is
missing, or any other error). Exit 2 prints a one-line reason and no traceback.

Symbolic links below the verify directory are never followed. A link to a file or a directory, a
broken link, or any other entry that is not a regular file or a directory is a difference (exit 1):
it is listed as EXTRA, or as NOTFILE when the index expects a regular file at that path. This rule
covers entries below the directory only: when the verify directory given on the command line is
itself a symbolic link, the directory it points to is checked, because the user named that path.

Directories are not counted on their own. The index fixes regular files only, so an empty directory
that the index does not list holds no notice text and is not a difference, as long as it can be
listed: 755, or 644 that can be listed but not entered (with nothing in it there is no entry to
examine) both give no difference. An empty directory that cannot be listed (000 or 311) is still
exit 2, because the check cannot tell that it is empty.
"""

import argparse
import hashlib
import json
import os
import shutil
import stat
import subprocess
import sys
import tempfile
from pathlib import Path

REPO = Path(__file__).resolve().parent.parent
INDEX = REPO / "docs" / "THIRD_PARTY_NOTICES_INDEX.json"
ASSETS = "crates/office-pdf/assets"
COPIED = {
    "LICENSE": "LICENSE",
    "CC0-1.0.txt": f"{ASSETS}/CC0-1.0.txt",
    "OFL-1.1.txt": f"{ASSETS}/OFL-1.1.txt",
    "krilla-LICENSE-APACHE.txt": f"{ASSETS}/krilla-LICENSE-APACHE.txt",
    "krilla-LICENSE-MIT.txt": f"{ASSETS}/krilla-LICENSE-MIT.txt",
    "krilla-NOTICE.md": f"{ASSETS}/krilla-NOTICE.md",
    "PDF-ASSETS.md": f"{ASSETS}/README.md",
}
FONT_NOTICES = ("© 2014-2021 Adobe (http://www.adobe.com/).", "© 2017-2024 Adobe (http://www.adobe.com/).")


def digest(data):
    return hashlib.sha256(data).hexdigest()


def load_index(index_path):
    """Read the fixed index; raise ValueError unless it lists at least one well-formed file."""
    index = json.loads(index_path.read_text(encoding="utf-8"))
    files = index.get("files") if isinstance(index, dict) else None
    if not isinstance(files, list) or not files:
        raise ValueError(f"{index_path}: no file list")
    expected = {}
    for f in files:
        if not (isinstance(f, dict) and isinstance(f.get("path"), str) and f["path"]
                and type(f.get("bytes")) is int and f["bytes"] >= 0 and isinstance(f.get("sha256"), str)
                and len(f["sha256"]) == 64 and all(c in "0123456789abcdef" for c in f["sha256"])):
            raise ValueError(f"{index_path}: malformed entry {f!r}"[:300])
        if f["path"] in expected:
            raise ValueError(f"{index_path}: duplicate path {f['path']}")
        expected[f["path"]] = f
    return expected


def raise_walk_error(err):
    raise err


def scan(directory):
    """Classify every entry below directory without following symbolic links.

    Returns (files, others): files maps a relative path to a regular file, others maps a relative
    path to a description of anything that is neither a regular file nor a directory walked into
    (a symbolic link to a file or a directory, a broken link, a FIFO, a socket or a device).
    Each name is checked with os.lstat, so an entry that cannot be examined (for example inside a
    directory that can be listed but not entered, chmod 644 or 444) raises OSError, and so does a
    directory that cannot be listed (os.walk onerror). Path.is_file() and Path.rglob would hide both.
    """
    files, others = {}, {}
    for root, dirs, names in os.walk(directory, onerror=raise_walk_error):
        for name in dirs + names:
            path = Path(root) / name
            rel = path.relative_to(directory).as_posix()
            mode = os.lstat(path).st_mode
            if stat.S_ISLNK(mode):
                others[rel] = f"symbolic link -> {os.readlink(path)}"
            elif stat.S_ISREG(mode):
                files[rel] = path
            elif not stat.S_ISDIR(mode):
                others[rel] = f"special file mode={stat.filemode(mode)}"
    return files, others


def compare(directory, index_path):
    expected = load_index(index_path)
    if not directory.is_dir():
        raise NotADirectoryError(f"not a directory: {directory}")
    actual, others = scan(directory)
    problems = []
    matched = 0
    for path in sorted(expected.keys() | actual.keys() | others.keys()):
        if path in others:
            # Links and special files are never followed or read; the index lists regular files only.
            problems.append(f"{'NOTFILE' if path in expected else 'EXTRA  '} {path} {others[path]}")
        elif path not in actual:
            problems.append(f"MISSING {path}")
        elif path not in expected:
            data = actual[path].read_bytes()
            problems.append(f"EXTRA   {path} bytes={len(data)} sha256={digest(data)}")
        else:
            data = actual[path].read_bytes()
            want = expected[path]
            if len(data) != want["bytes"] or digest(data) != want["sha256"]:
                problems.append(f"CHANGED {path} index bytes={want['bytes']} sha256={want['sha256']}"
                                f" -> actual bytes={len(data)} sha256={digest(data)}")
            else:
                matched += 1
    for line in problems:
        print(line)
    print(f"{matched}/{len(expected)} files match {index_path.name}; {len(problems)} difference(s); directory {directory}")
    return 1 if problems else 0


def font_copyright(repo):
    rows = []
    for font in sorted((repo / ASSETS).glob("*.otf")):
        data = font.read_bytes()
        notice, = (n for n in FONT_NOTICES if n.encode("utf-16-be") in data)
        rows.append(f"{font.name}\t{notice}")
    if len(rows) != 5:
        raise ValueError(f"expected 5 fonts, found {len(rows)}")
    return ("\n".join(rows) + "\n").encode("utf-8")


def failed(what, err):
    reason = f"{type(err).__name__}: {err}".replace("\n", " ")
    print(f"{what} failed: {reason}", file=sys.stderr)
    return 2


def run_verify(args):
    # An input or read failure is exit 2, so it cannot be read as a difference (1) or a match (0).
    try:
        return compare(args.directory, args.index)
    except Exception as err:  # noqa: BLE001 - every input/read error maps to exit 2
        return failed("verify", err)


def regenerate(args):
    # Any failure while regenerating is exit 2, so it cannot be read as a difference (1) or a match (0).
    try:
        return _regenerate(args)
    except Exception as err:  # noqa: BLE001 - every generation error maps to exit 2
        return failed("regeneration", err)


def _regenerate(args):
    load_index(args.index)  # fail before downloading when the index cannot be used
    work = Path(tempfile.mkdtemp(prefix="notices-drift-", dir=args.work_parent))
    cargo_home = args.cargo_home or work / "cargo"
    cache = args.cache or work / "blobs"
    licenses = work / "licenses"
    licenses.mkdir()
    env = dict(os.environ, CARGO_HOME=str(cargo_home), PYTHONDONTWRITEBYTECODE="1")
    print(f"work directory {work}", flush=True)
    steps = [
        ["cargo", "fetch", "--locked", "--manifest-path", str(REPO / "Cargo.toml")],
        ["cargo", "fetch", "--locked", "--manifest-path", str(REPO / "crates/office-desktop/Cargo.toml")],
        [sys.executable, "-B", str(REPO / "tools/windows_notices.py"), str(REPO), str(cache), str(licenses / "crates")],
        [sys.executable, "-B", str(REPO / "tools/windows_native_notices.py"), str(cache), str(args.mingw),
         str(args.loader), str(licenses / "native")],
    ]
    for step in steps:
        print("+ " + " ".join(step), flush=True)
        done = subprocess.run(step, env=env, stdin=subprocess.DEVNULL, stderr=subprocess.PIPE)
        if done.returncode:
            # Report the last line only (a child traceback ends with its exception), not the whole trace.
            last = next((line for line in reversed(done.stderr.decode(errors="replace").splitlines()) if line.strip()), "")
            print(f"regeneration failed: {Path(step[0]).name} {Path(step[2] if step[1] == '-B' else step[1]).name}"
                  f" exited {done.returncode}: {last.strip()}", file=sys.stderr)
            return 2
        sys.stderr.buffer.write(done.stderr)
        sys.stderr.flush()
    for name, source in COPIED.items():
        shutil.copyfile(REPO / source, licenses / name)
    (licenses / "font-copyright.txt").write_bytes(font_copyright(REPO))
    return compare(licenses, args.index)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--index", type=Path, default=INDEX, help="fixed index (default: %(default)s)")
    sub = parser.add_subparsers(dest="command", required=True)
    verify = sub.add_parser("verify", help="check a copied licenses/ directory")
    verify.add_argument("directory", type=Path)
    regen = sub.add_parser("regenerate", help="regenerate online and compare")
    regen.add_argument("--mingw", type=Path, required=True, help="extracted MinGW deb tree (usr/share/doc/...)")
    regen.add_argument("--loader", type=Path, required=True, help="WebView2Loader.dll shipped with the build")
    regen.add_argument("--work-parent", type=Path, default=None, help="parent for the new work directory (default: TMPDIR)")
    regen.add_argument("--cargo-home", type=Path, default=None, help="reuse a Cargo home instead of a new empty one")
    regen.add_argument("--cache", type=Path, default=None, help="reuse a supplement cache instead of a new empty one")
    args = parser.parse_args()
    if args.command == "verify":
        return run_verify(args)
    return regenerate(args)


if __name__ == "__main__":
    sys.exit(main())
