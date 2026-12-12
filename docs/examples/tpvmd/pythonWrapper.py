import ctypes

lib = ctypes.CDLL("./liblightvm.so")
lib.lightvm_new.restype = ctypes.c_void_p
lib.lightvm_last_error.restype = ctypes.c_char_p
lib.lightvm_load.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
lib.lightvm_run.restype = ctypes.c_void_p
lib.lightvm_string_free.argtypes = [ctypes.c_void_p]
lib.lightvm_free.argtypes = [ctypes.c_void_p]

def check(ptr):
    if not ptr:
        raise RuntimeError(lib.lightvm_last_error().decode())
    return ptr

vm = check(lib.lightvm_new(None))
check(lib.lightvm_load(vm, b'[["push",42],["stop"]]'))
raw = check(lib.lightvm_run(vm, None))
try:
    print(ctypes.string_at(raw).decode())
finally:
    lib.lightvm_string_free(raw)
lib.lightvm_free(vm)
