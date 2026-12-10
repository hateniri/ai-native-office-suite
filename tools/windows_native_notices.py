"""Collect the notices for the Windows loader and cross-toolchain used by this build."""

import argparse
import errno
import hashlib
import io
import json
import os
import tarfile
import tempfile
import urllib.request
import zipfile
from contextlib import contextmanager
from pathlib import Path

SDK = "https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/1.0.3800.47/microsoft.web.webview2.1.0.3800.47.nupkg"
SDK_SHA256 = "56c9f26bdd07916a2d1949fb58a5c7e434dfa1173577dca879206050c4e718db"
MINGW = "https://raw.githubusercontent.com/mingw-w64/mingw-w64/v13.0.0/"
GCC = "https://raw.githubusercontent.com/gcc-mirror/gcc/releases/gcc-13.2.0/"

CEPHES = "https://www.netlib.org/cephes/cmath.tgz"
CEPHES_SHA256 = "edd158659ecf529ccc5d5eb22c1ef2792ad9204cd1e6823bf082b3c05b3be421"

UPSTREAM = {
    "cephes-readme.txt": ("https://www.netlib.org/cephes/readme",
                          "82004ae6ed8feb08fd16783b6b32e82adfe047f60cb2f238dbf5d4bf9dae42a2"),
    "mingw-COPYING": (MINGW + "COPYING", "99a69660981156c21336fdb5661f89341b013c94e4bf9e1c7467b4745718397f"),
    "mingw-COPYING.MinGW-w64-runtime.txt": (MINGW + "COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt",
                                           "e9b2dc02451ea29092a1f25fa0f3c07207ed421f1807dffb0c4e6dce69dee7bd"),
    "mingw-COPYING.MinGW-w64.txt": (MINGW + "COPYING.MinGW-w64/COPYING.MinGW-w64.txt",
                                   "f38e6194bd3bfa1b654f118e5acefe0aead437bbe669eee43957ccc65a7127f1"),
    "gcc-COPYING3": (GCC + "COPYING3", "8ceb4b9ee5adedde47b31e975c1d90c73ad27b6b165a1dcd80c7c545eb65b903"),
    "gcc-COPYING.RUNTIME": (GCC + "COPYING.RUNTIME", "9d6b43ce4d8de0c878bf16b54d8e7a10d9bd42b75178153e3af6a815bdc90f74"),
}
DEBIAN_COPYRIGHT = {
    "mingw-w64-common": "43270e85280a76674fc840781d9863289b1565463d41696dabf61131a87ce710",
    "gcc-mingw-w64-x86-64-posix-runtime": "a481f772f7a53335f13b32c6c54eb1c8577ce97704edd3757ab7ed4287a8e96a",
}


def checked(data, expected, origin):
    if hashlib.sha256(data).hexdigest() != expected:
        raise ValueError(f"SHA-256 mismatch: {origin}")
    return data


def fetch_text_or_archive(cache, url, sha):
    cache.mkdir(parents=True, exist_ok=True)
    path = cache / sha
    if path.is_file():
        return checked(path.read_bytes(), sha, path)
    with urllib.request.urlopen(url, timeout=60) as response:
        data = checked(response.read(), sha, url)
    with tempfile.NamedTemporaryFile(dir=cache, delete=False) as f:
        try:
            f.write(data)
            f.flush()
            os.replace(f.name, path)
        finally:
            Path(f.name).unlink(missing_ok=True)
    return data


@contextmanager
def notice_directory(output):
    # Publish the complete set together. A repeat can reuse an identical set.
    output.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=output.parent) as temp:
        ready = Path(temp) / "notices"
        ready.mkdir()
        yield ready
        try:
            ready.rename(output)
        except OSError as err:
            if err.errno not in (errno.ENOTEMPTY, errno.EEXIST):
                raise
            if ({f.name for f in ready.iterdir()} != {f.name for f in output.iterdir()} or
                    any(p.read_bytes() != (output / p.name).read_bytes() for p in ready.iterdir())):
                raise ValueError(f"Use a new output directory. {output} already contains different notices.") from err


def collect(cache, mingw, loader, output):
    sdk = fetch_text_or_archive(cache, SDK, SDK_SHA256)
    member = "runtimes/win-x64/native/WebView2Loader.dll"
    documents = {}
    with zipfile.ZipFile(io.BytesIO(sdk)) as z:
        if z.read(member) != loader.read_bytes():
            raise ValueError(f"{loader} differs from {SDK}#{member}")
        for item in ("LICENSE", "NOTICE"):
            name = item + ".txt"
            documents["WebView2-SDK-" + name] = (SDK + "#" + name, z.read(name))
    cmath = fetch_text_or_archive(cache, CEPHES, CEPHES_SHA256)
    with tarfile.open(fileobj=io.BytesIO(cmath), mode="r:gz") as archive:
        source_cbrt = archive.extractfile("./cbrt.c").read()
    # Preserve the release/copyright comment of the compared Netlib implementation.
    start = source_cbrt.index(b"/*\nCephes Math Library Release")
    end = source_cbrt.index(b"*/\n", start) + 3
    documents["cephes-cbrt-notice.txt"] = (CEPHES + "#./cbrt.c", source_cbrt[start:end])
    for name, (url, sha) in UPSTREAM.items():
        documents[name] = (url, fetch_text_or_archive(cache, url, sha))
    for package, sha in DEBIAN_COPYRIGHT.items():
        rel = Path("usr/share/doc") / package / "copyright"
        documents[package + "-copyright.txt"] = (str(rel), checked((mingw / rel).read_bytes(), sha, rel))
    sources = {}
    for name, (source, data) in sorted(documents.items()):
        (output / name).write_bytes(data)
        sources[name] = dict(source=source, sha256=hashlib.sha256(data).hexdigest())
    sources["cephes-cbrt-notice.txt"].update(archive_sha256=CEPHES_SHA256,
        member_sha256=hashlib.sha256(source_cbrt).hexdigest(), offset=start, bytes=end - start)
    index = dict(sdk=SDK, sdk_sha256=SDK_SHA256, loader_member=member,
                 loader_sha256=hashlib.sha256(loader.read_bytes()).hexdigest(), documents=sources)
    (output / "sources.json").write_text(json.dumps(index, indent=2) + "\n", encoding="utf-8")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("cache", "mingw", "loader", "output"):
        parser.add_argument(name, type=Path)
    args = parser.parse_args()
    with notice_directory(args.output) as output:
        collect(args.cache, args.mingw, args.loader, output)
