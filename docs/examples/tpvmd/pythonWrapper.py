import ctypes
import sys

# One library name per platform; the tpvmd archives ship all three.
LIB_NAME = {"win32": "lightvm.dll", "darwin": "liblightvm.dylib"}.get(
    sys.platform, "liblightvm.so"
)
lib = ctypes.CDLL(LIB_NAME)


class LightVMRuntimeConfig(ctypes.Structure):
    _fields_ = [("nightly", ctypes.c_bool)]


class LightVMErrorOptions(ctypes.Structure):
    _fields_ = [
        ("backtrace", ctypes.c_bool),
        ("explain", ctypes.c_bool),
        ("hint", ctypes.c_bool),
        ("diagnostic_links", ctypes.c_bool),
    ]


class LightVMSecurityConfig(ctypes.Structure):
    _fields_ = [
        ("max_io", ctypes.c_size_t),
        ("max_import", ctypes.c_size_t),
        ("max_alloc", ctypes.c_size_t),
        ("max_call", ctypes.c_size_t),
        ("max_jump", ctypes.c_size_t),
        ("max_ticks", ctypes.c_uint64),
        ("max_stack_size", ctypes.c_size_t),
        ("allowed_imports", ctypes.POINTER(ctypes.c_char_p)),
        ("allowed_imports_len", ctypes.c_size_t),
        ("unsafe_mode", ctypes.c_bool),
        ("time_budget", ctypes.c_int),
    ]


class LightVMConfig(ctypes.Structure):
    _fields_ = [
        ("caps", ctypes.POINTER(ctypes.c_int)),
        ("caps_len", ctypes.c_size_t),
        ("runtime_config", LightVMRuntimeConfig),
        ("error_options", LightVMErrorOptions),
        ("security_config", LightVMSecurityConfig),
    ]


lib.lightvm_config_default.restype = LightVMConfig
lib.lightvm_new.argtypes = [ctypes.POINTER(LightVMConfig)]
lib.lightvm_new.restype = ctypes.c_void_p
lib.lightvm_last_error.restype = ctypes.c_char_p
lib.lightvm_load.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
lib.lightvm_load.restype = ctypes.c_void_p
lib.lightvm_run.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
lib.lightvm_run.restype = ctypes.c_void_p
lib.lightvm_string_free.argtypes = [ctypes.c_void_p]
lib.lightvm_free.argtypes = [ctypes.c_void_p]


def check(ptr):
    if not ptr:
        raise RuntimeError(lib.lightvm_last_error().decode())
    return ptr


config = lib.lightvm_config_default()  # copy, patch the fields you need
caps = (ctypes.c_int * 2)(1, 0)  # LightVMCapability: Observe = 1, Control = 0
config.caps = caps
config.caps_len = 2  # the default grants only Observe; run needs Control
vm = check(lib.lightvm_new(ctypes.byref(config)))
check(lib.lightvm_load(vm, b'[["push",42],["stop"]]'))
raw = check(lib.lightvm_run(vm, None))
try:
    print(ctypes.string_at(raw).decode())
finally:
    lib.lightvm_string_free(raw)
lib.lightvm_free(vm)
