"""Invoke the system Ghostscript library when only libgs is installed."""
import ctypes
import ctypes.util
import os
import sys


def run_library(args):
    library = ctypes.util.find_library("gs")
    if library is None:
        raise RuntimeError("Install Ghostscript (gs or libgs)")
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


if __name__ == "__main__":
    run_library(["gs", *sys.argv[1:]])
