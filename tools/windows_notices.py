"""Collect Windows normal-dependency notices from checksum-verified Cargo archives."""

import argparse
import hashlib
import json
import re
import subprocess
import tarfile
import tomllib
from collections import defaultdict
from pathlib import Path, PurePosixPath

from windows_native_notices import fetch_text_or_archive, notice_directory

TARGET = "x86_64-pc-windows-gnu"
MANIFESTS = {
    "Cargo.toml": ("office-mcp", "office-inspect", "office-web"),
    "crates/office-desktop/Cargo.toml": ("office-desktop",),
}
NOTICE_NAME = re.compile(r"^(?:licen[sc]es?|unlicense|copying|copyright|notices?|authors|patents)(?:$|[-_.])", re.I)
OWNER = re.compile(
    r"(?i)copyright[:\s]*(?:\(c\)|©|[12]\d{3})|(?:©|\(c\))\s*[12]\d{3}"
    r"|^Copyright (?-i:[A-Z][a-z]+(?: [A-Z][a-z]+)+)"
)
# Supply notices at the packaged VCS revision, or the MPL named in the selectors source header.
RAW = "https://raw.githubusercontent.com/"
DROPBOX = RAW + "dropbox/rust-alloc-no-stdlib/0a81fd6928ea3b33c8cd484aa4575d50ffb98012/LICENSE"
SIMD = RAW + "Nugine/simd/d74c030d9dc4f3cae02146d1f497ff62726ef09a/LICENSE"
WV2_RS = RAW + "wravery/webview2-rs/"
WV2_LICENSE = "0dcf41516e608bbcb6cdc5229feb7b86fe4a643b85e7df251133c93408fdac73"
SIMD_LICENSE = "71674605ec4c087fe9eb534e3e4f9e26eb2e4aabcd76a29fd156c6a844d44b3d"
WINNOW_COPYRIGHT = RAW + "winnow-rs/winnow/21b3ab2535a675768a170a851efda83253b9eb21/COPYRIGHT"
UPSTREAM_TEXTS = {
    ("winnow", "1.0.5"): (WINNOW_COPYRIGHT, "472ecdadaee65c564f323a4fcb3f1ef21a23bd51dddb6d8d336f32122a680cd1"),
    ("alloc-stdlib", "0.3.0"): (DROPBOX, "c0c56f26d9c051cac4d200c34c84e7ae9aaa853e01a982a1df08b09931e518ae"),
    ("selectors", "0.41.0"): ("https://www.mozilla.org/MPL/2.0/index.txt",
                              "3f3d9e0024b1921b067d6f7f88deb4a60cbe7a78e76c64e3f1d7fc3b779b9d04"),
    ("uuid-simd", "0.8.0"): (SIMD, SIMD_LICENSE),
    ("vsimd", "0.8.0"): (SIMD, SIMD_LICENSE),
    ("webview2-com", "0.39.1"): (WV2_RS + "edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE", WV2_LICENSE),
    ("webview2-com-sys", "0.39.1"): (WV2_RS + "edc2caf886175ccaebe86078c9cfe1ae2a187328/LICENSE", WV2_LICENSE),
    ("webview2-com-macros", "0.8.1"): (WV2_RS + "dffa41a8a46d3f5565eefbff2de57d38d399f158/LICENSE", WV2_LICENSE),
}
# Standard grant texts named by the package. Their templates identify no holder.
SPDX = RAW + "spdx/license-list-data/8a04f0303d95c4f932210b118588c662665bd383/text/"
STANDARD_TEXTS = {
    "MIT": (SPDX + "MIT.txt", "6d7c9e9d7d12c8d3753bdb24417b84819ba4d6c2f025c37948113d86dc81eef9"),
    "MIT-0": (SPDX + "MIT-0.txt", "59746d6285ffa44bfc7ecada352aa5d6a20dc8eab418a60ce091cc739012c135"),
    "Apache-2.0": ("https://www.apache.org/licenses/LICENSE-2.0.txt",
                   "cfc7749b96f63bd31c3c42b5c471bf756814053e847c10f3eb003417bc523d30"),
}
DECLARED_SUPPLEMENTS = {
    ("brotli-decompressor", "6.4.2"): ("MIT",),
    ("dunce", "1.0.5"): ("Apache-2.0", "MIT-0"),
    ("ident_case", "1.0.1"): ("Apache-2.0",),
}
# The package identifies these inputs. Preserve the attribution at that scope.
COMPONENT_NOTICES = {
    ("unicode-general-category", "1.1.0"): ("Unicode 16.0.0 data used to generate the category tables",
        "https://www.unicode.org/Public/16.0.0/ucd/ReadMe.txt",
        "14cafa23788d3a20dd21d6b0cdcb8d6dab520781fcd9ad9392f3b88ea607e633"),
    ("unicode-linebreak", "0.1.5"): ("Unicode 15.0.0 line-break data used to generate the tables",
        "https://www.unicode.org/Public/15.0.0/ucd/ReadMe.txt",
        "53672c0d0b5185e3cf04c8e970d544c3af81ae7c8eeba0b9cf6d355aa954ae1f"),
    ("unsafe-libyaml", "0.2.11"): ("libyaml C sources translated to Rust, revision given in README.md",
        RAW + "yaml/libyaml/2c891fc7a770e8ba2fec34fc6b545c672beb37e6/License",
        "c40112449f254b9753045925248313e9270efa36d226b22d82d4cc6c43c57f29"),
    ("zmij", "1.0.23"): ("zmij C++ implementation ported to Rust, revision given in README.md",
        RAW + "vitaut/zmij/b32688a1849d1b8f092c1740c61a6b05ea4679ae/LICENSE",
        "a69b36adb8d116376bcd580772fa45f08fffecc17833cb9822532f4e4f5ec372"),
}
# Look for the grant and the later conditions/disclaimer, including unnamed license files.
# Unrecognized text is still included verbatim. A token without matching evidence goes in gaps.tsv.
MARKERS = {
    "0BSD": ("with or without fee is hereby granted", "use or performance of this software"),
    "Apache-2.0": ("terms and conditions for use, reproduction, and distribution", "of your accepting any such warranty or additional liability"),
    "BSD-2-Clause": ("redistributions of source code", "redistributions in binary form", "even if advised"),
    "BSD-3-Clause": ("redistributions of source code", "redistributions in binary form", "endorse or promote", "even if advised"),
    "BSL-1.0": ("boost software license", "copies or derivative works", "dealings in the software"),
    "CC0-1.0": ("cc0 1.0 universal", "public license fallback", "use of the work"),
    "MIT": ("permission is hereby granted", "shall be included", "dealings in the software"),
    "MIT-0": ("permission is hereby granted", "without restriction", "dealings in the software"),
    "MPL-2.0": ("mozilla public license", "distribution of executable form", "exhibit b"),
    "Unicode-3.0": ("unicode license v3", "permission is hereby granted", "authorization of the copyright holder"),
    "Unlicense": ("free and unencumbered software", "unlicense.org"),
    "Zlib": ("origin of this software", "altered source versions", "source distribution"),
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def collect_packages(repo):
    packages = {}
    roots = defaultdict(set)
    lock_hashes = {}
    for manifest, binaries in MANIFESTS.items():
        lock = (repo / manifest).with_name("Cargo.lock")
        raw = lock.read_bytes()
        lock_hashes[lock.relative_to(repo).as_posix()] = digest(raw)
        locked = {(p["name"], p["version"], p["source"]): p["checksum"]
                  for p in tomllib.loads(raw.decode())["package"] if "source" in p}
        meta = json.loads(subprocess.check_output([
            "cargo", "metadata", "--format-version", "1", "--locked", "--offline",
            "--filter-platform", TARGET, "--manifest-path", str(repo / manifest),
        ]))
        by_id = {p["id"]: p for p in meta["packages"]}
        nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
        for binary in binaries:
            start, = (p["id"] for p in by_id.values()
                      if p["name"] == binary and p["id"] in meta["workspace_members"])
            pending, seen = [start], set()
            while pending:
                pid = pending.pop()
                if pid in seen:
                    continue
                seen.add(pid)
                p = by_id[pid]
                if p["source"] is not None:
                    if p["source"] != "registry+https://github.com/rust-lang/crates.io-index":
                        raise ValueError(f"no archive reader for {p['source']}")
                    key = p["name"], p["version"], p["source"]
                    checksum = locked[key]
                    if key in packages and packages[key][1] != checksum:
                        raise ValueError(f"lockfiles disagree on {key}")
                    packages[key] = p, checksum
                    roots[key].add(binary)
                for edge in nodes[pid]["deps"]:
                    if any(kind["kind"] in (None, "normal") for kind in edge["dep_kinds"]):
                        pending.append(edge["pkg"])
    return packages, roots, lock_hashes


def recognized(data):
    words = " ".join(data.decode("utf-8", errors="replace").casefold().split())
    matches = {name for name, parts in MARKERS.items() if all(s in words for s in parts)}
    if "BSD-3-Clause" in matches:
        matches.discard("BSD-2-Clause")
    if "MIT" in matches:
        matches.discard("MIT-0")
    return matches


def owner_lines(data):
    lines = []
    for line in data.decode("utf-8", errors="replace").splitlines():
        line = line.strip().lstrip("/*#! ").rstrip(" */").strip()
        if OWNER.search(line) and len(line) < 600 and not re.search(r"[<\[](year|yyyy)", line, re.I):
            lines.append(line)
    return sorted(set(lines))


def read_archive(p, checksum):
    root = Path(p["manifest_path"]).parent
    archive = root.parents[2] / "cache" / root.parent.name / (root.name + ".crate")
    with archive.open("rb") as stream:
        if hashlib.file_digest(stream, "sha256").hexdigest() != checksum:
            raise ValueError(f"checksum mismatch for {archive}")
        stream.seek(0)
        documents, primary, owners, headers = {}, set(), {}, {}
        with tarfile.open(fileobj=stream, mode="r|gz") as tar:
            for member in tar:
                if not member.isfile():
                    continue
                path = PurePosixPath(member.name).relative_to(root.name)
                name = path.as_posix()
                is_license_dir = path.parts[0].casefold() in ("licenses", "licences", "license")
                declared = name == p["license_file"]
                notice = declared or NOTICE_NAME.match(path.name) or is_license_dir
                readme = len(path.parts) == 1 and path.name.casefold().startswith("readme")
                header = path.suffix in (".rs", ".c", ".h", ".cpp") and (
                    len(path.parts) == 1 or path.parts[0] == "src"
                )
                if not (notice or readme or header):
                    continue
                stream_in = tar.extractfile(member)
                data = stream_in.read() if notice or readme else stream_in.read(4096)
                if notice:
                    documents[name] = data
                    if len(path.parts) == 1 or declared or is_license_dir:
                        primary.add(name)
                elif readme and recognized(data):
                    documents[name] = data
                    primary.add(name)
                if name in primary or readme:
                    lines = owner_lines(data)
                    if lines:
                        owners[name] = lines
                elif header:
                    for line in owner_lines(data):
                        headers.setdefault(line, name)
        # Preserve each distinct source-header notice once, with its origin.
        already = {line for lines in owners.values() for line in lines}
        for line, name in sorted(headers.items()):
            if line not in already:
                owners.setdefault(name, []).append(line)
    return documents, primary, owners


def supplements(repo, key, cache):
    if key in UPSTREAM_TEXTS:
        url, sha = UPSTREAM_TEXTS[key]
        return {url: fetch_text_or_archive(cache, url, sha)}
    if key == ("krilla", "0.8.2"):
        assets = repo / "crates/office-pdf/assets"
        return {path.relative_to(repo).as_posix(): path.read_bytes()
                for path in (assets / "krilla-LICENSE-MIT.txt", assets / "krilla-LICENSE-APACHE.txt",
                             assets / "krilla-NOTICE.md")}
    return {}


def write_notices(repo, cache, output):
    packages, roots, lock_hashes = collect_packages(repo)
    rows, gaps = [], []
    with (output / "THIRD-PARTY-NOTICES.txt").open("wb") as book:
        book.write(b"Windows x64 Rust dependencies. Source archives and checksums are listed in index.json.\n"
                   b"gaps.tsv lists absent texts, supplements and unconfirmed attributions.\n")
        for key in sorted(packages):
            p, checksum = packages[key]
            documents, primary, owners = read_archive(p, checksum)
            declared = p["license"] or ""
            tokens = set(re.findall(r"[A-Za-z0-9.-]+", declared)) - {"AND", "OR", "WITH"}
            found = set().union(*(recognized(documents[name]) for name in primary))
            missing = sorted(tokens - found)
            extra = supplements(repo, key[:2], cache)
            for source, data in extra.items():
                lines = owner_lines(data)
                if source == WINNOW_COPYRIGHT:
                    paragraphs = data.decode().strip().split("\n\n")
                    lines = [" ".join(p.splitlines()) for p in paragraphs if "retain" in p]
                if lines:
                    owners[source] = lines
            scope = {}
            for token in DECLARED_SUPPLEMENTS.get(key[:2], ()):
                url, sha = STANDARD_TEXTS[token]
                extra[url] = fetch_text_or_archive(cache, url, sha)
                scope[url] = f"Standard {token} text for the manifest declaration (publisher template)"
            still_missing = sorted(set(missing) - set().union(*(recognized(data) for data in extra.values())))
            reasons = []
            if not primary:
                reasons.append("no crate-level license/notice document found")
            if not declared:
                reasons.append("no license expression declared")
            if missing:
                reasons.append("text not identified in crate for " + ", ".join(missing))
            if extra:
                reasons.append("supplement supplied: " + ", ".join(sorted(extra)))
            if key[:2] in COMPONENT_NOTICES:
                part, url, sha = COMPONENT_NOTICES[key[:2]]
                extra[url] = fetch_text_or_archive(cache, url, sha)
                scope[url] = part
                reasons.append(f"component attribution: {part}; see {url}")
            if still_missing:
                reasons.append("text still unconfirmed: " + ", ".join(still_missing))
            if not owners:
                reasons.append("no explicit copyright holder identified in inspected notices, README or source headers")
            name, version = key[:2]
            archive_url = f"https://static.crates.io/crates/{name}/{name}-{version}.crate"
            book.write(f"\n===== {name} {version} | {declared} =====\nSource: {archive_url}\n".encode())
            for name, lines in sorted(owners.items()):
                for line in lines:
                    book.write(f"{name}: {line}\n".encode())
            for reason in reasons:
                book.write(f"CHECK: {reason}\n".encode())
                gaps.append((p["name"], p["version"], reason))
            sections = []
            for name, data in sorted((documents | extra).items()):
                book.write(f"\n--- {name} ---\n".encode())
                if name in scope:
                    book.write((scope[name] + "\n").encode())
                sections.append(dict(file=name, offset=book.tell(), bytes=len(data),
                                     sha256=digest(data), crate_level=name in primary, supplement=name in extra))
                if name in scope:
                    sections[-1]["scope"] = scope[name]
                book.write(data + b"\n")
            rows.append(dict(name=p["name"], version=p["version"], source=p["source"],
                             checksum=checksum, source_archive=archive_url, binaries=sorted(roots[key]), license=declared,
                             license_file=p["license_file"], repository=p["repository"],
                             manifest_authors=p["authors"], copyright_evidence=owners,
                             texts=sections, missing_in_crate=missing,
                             unconfirmed_tokens=still_missing, gaps=reasons))
    index = dict(target=TARGET, lockfiles=lock_hashes, count=len(rows), packages=rows)
    (output / "index.json").write_text(json.dumps(index, ensure_ascii=False, indent=2,
                                                 sort_keys=True) + "\n", encoding="utf-8")
    with (output / "gaps.tsv").open("w", encoding="utf-8", newline="\n") as f:
        f.write("crate\tversion\tfinding or supplement\n")
        for row in gaps:
            f.write("\t".join(row) + "\n")
    print(f"{len(rows)} packages, {sum(bool(row['gaps']) for row in rows)} with findings (see gaps.tsv)")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("repo", type=Path, help="source checkout with both Cargo.lock files")
    parser.add_argument("cache", type=Path, help="cache for checksum-pinned supplementary license texts")
    parser.add_argument("output", type=Path, help="directory for the three notice files")
    args = parser.parse_args()
    with notice_directory(args.output) as output:
        write_notices(args.repo.resolve(), args.cache, output)
