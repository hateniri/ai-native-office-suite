"""Read each PDF page with a renderer independent of Pango/Cairo."""
import ctypes
import ctypes.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


def ghostscript(args):
    if shutil.which("gs"):
        subprocess.run(args, check=True)
        return
    # Some Linux installations package the same interpreter as a library only.
    library = ctypes.util.find_library("gs")
    if library is None:
        raise RuntimeError("Install Ghostscript (gs or libgs) to verify PDF text and pages")
    gs = ctypes.CDLL(library)
    pointer = ctypes.c_void_p
    gs.gsapi_new_instance.argtypes = [ctypes.POINTER(pointer), pointer]
    gs.gsapi_init_with_args.argtypes = [
        pointer, ctypes.c_int, ctypes.POINTER(ctypes.c_char_p)
    ]
    gs.gsapi_exit.argtypes = [pointer]
    gs.gsapi_delete_instance.argtypes = [pointer]
    gs.gsapi_delete_instance.restype = None
    instance = pointer()
    if gs.gsapi_new_instance(ctypes.byref(instance), None) < 0:
        raise RuntimeError("Ghostscript initialization failed")
    try:
        argv = (ctypes.c_char_p * len(args))(*map(os.fsencode, args))
        status = gs.gsapi_init_with_args(instance, len(args), argv)
        exit_status = gs.gsapi_exit(instance)
        if status not in (0, -101) or exit_status < 0:  # -101 is e_Quit
            raise RuntimeError(f"Ghostscript failed with {status}, {exit_status}")
    finally:
        gs.gsapi_delete_instance(instance)


def extract(path):
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        ghostscript(["gs", "-q", "-dSAFER", "-dBATCH", "-dNOPAUSE",
                     "-sDEVICE=txtwrite", "-dTextFormat=3",
                     f"-sOutputFile={root}/page-%d.txt", "-f", str(path.resolve())])
        count = len(list(root.glob("page-*.txt")))
        if not count:
            raise ValueError("PDF reader found zero pages")
        return [(root / f"page-{i}.txt").read_text(encoding="utf-8")
                for i in range(1, count + 1)]


if __name__ == "__main__":
    print(json.dumps(extract(Path(sys.argv[1])), ensure_ascii=False))
