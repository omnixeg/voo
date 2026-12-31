"""Run Voo queries and expose the result through the Arrow PyCapsule stream protocol (__arrow_c_stream__)."""
import ctypes
import os

_ARROW_STREAM = b"arrow_array_stream"
_STREAM_SIZE = 40  # five pointers; release is the 4th (offset 24)
_pyapi = ctypes.pythonapi
_DESTRUCTOR = ctypes.CFUNCTYPE(None, ctypes.c_void_p)
_pyapi.PyCapsule_New.restype = ctypes.py_object
_pyapi.PyCapsule_New.argtypes = [ctypes.c_void_p, ctypes.c_char_p, _DESTRUCTOR]
_pyapi.PyCapsule_GetPointer.restype = ctypes.c_void_p
_pyapi.PyCapsule_GetPointer.argtypes = [ctypes.c_void_p, ctypes.c_char_p]

_live = {}


def _destroy(cap):
    addr = _pyapi.PyCapsule_GetPointer(cap, _ARROW_STREAM)
    buf = _live.pop(addr, None)
    if buf is not None:
        release = ctypes.c_void_p.from_address(addr + 24).value
        if release:  # consumer did not take ownership
            ctypes.CFUNCTYPE(None, ctypes.c_void_p)(release)(addr)


_destructor = _DESTRUCTOR(_destroy)
_lib = None


class VooError(RuntimeError):
    def __init__(self, code, message):
        super().__init__(f"voo error {code}: {message}")
        self.code = code


def _load():
    global _lib
    if _lib is None:
        here = os.path.dirname(os.path.abspath(__file__))
        bundled = os.path.join(here, "libvoo_front.so")
        dev = os.path.join(here, "..", "..", "target", "release", "libvoo_front.so")
        path = os.environ.get("VOO_LIB") or (bundled if os.path.exists(bundled) else dev)
        lib = ctypes.CDLL(path)
        lib.voo_run_stream.argtypes = [ctypes.c_char_p, ctypes.c_size_t, ctypes.c_char_p, ctypes.c_size_t, ctypes.c_void_p, ctypes.POINTER(ctypes.c_uint64), ctypes.c_char_p, ctypes.c_size_t]
        lib.voo_run_stream.restype = ctypes.c_int
        _lib = lib
    return _lib


class Result:
    """A query. Each __arrow_c_stream__ call re-executes it and returns a fresh single-use stream."""

    def __init__(self, source, base="."):
        self.source, self.base = source, base
        self.first_buffer_address = 0

    def __arrow_c_stream__(self, requested_schema=None):
        lib = _load()
        buf = (ctypes.c_char * _STREAM_SIZE)()
        addr = ctypes.addressof(buf)
        first, err = ctypes.c_uint64(0), ctypes.create_string_buffer(512)
        s, b = self.source.encode(), self.base.encode()
        rc = lib.voo_run_stream(s, len(s), b, len(b), addr, ctypes.byref(first), err, 512)
        if rc != 0:
            raise VooError(rc, err.value.decode(errors="replace"))
        self.first_buffer_address = first.value
        _live[addr] = buf
        return _pyapi.PyCapsule_New(addr, _ARROW_STREAM, _destructor)


def query(source, base="."):
    return Result(source, base)
