# Third-Party VM Distributions (TPVMD) <Badge type="warning" text="Preview" />
A **Third-Party VM Distribution (TPVMD)** ships LightVM inside a language or runtime that has no official binding, by targeting the stable C ABI instead of the Rust or TypeScript APIs.

## What Is A TPVMD
LightVM ships with official integrations for Rust, TypeScript and WebAssembly. A TPVMD covers everything else: Go, Python, Zig, Java, C#, Ruby, Swift, Lua, embedded targets, or any in-house runtime you want to embed the VM into. Instead of waiting for an official binding, you build and maintain a distribution of your own.

A distribution has three parts:

*   The compiled C library (`lightvm.dll`, `liblightvm.so` or `liblightvm.dylib`) produced by the Rust build.
*   The C header, `include/lightvm.h`, which is the single normative contract of the ABI.
*   Your language wrapper: generated bindings, an RAII handle type, error mapping and JSON bridging.

Everything that crosses the boundary is C ABI plus JSON text. VM internals, bytecode execution and the capability system stay inside the Rust core and never leak into your wrapper.

## Audience And Assumptions
This page is written for experts. You are expected to know the C interop story of your target language (FFI declarations, calling conventions, symbol loading), how your runtime represents JSON, and its threading model. You do not need to know Rust: the header is self-contained and every semantic detail you depend on is documented here.

If you only need to call LightVM from Node.js or from Rust directly, use the official bindings instead. A TPVMD is the heavier path and exists for languages without one.

## Building The Distribution

### Artifact And Header
Build from a clean checkout so the header and the binary come from the same commit:

```sh
git clone https://github.com/soteenstudio/lightvm.git
cd lightvm
cargo build --release --locked
```

The library lands in `target/release/` as `lightvm.dll` on Windows, `liblightvm.so` on Linux and `liblightvm.dylib` on macOS. Copy it together with `include/lightvm.h` into your distribution artifact. The crate is compiled with `crate-type = ["rlib", "cdylib"]`, so the same build also produces the Rust library.

Ship the header and the binary from the same version. The ABI is not namespaced and symbols are not versioned: a wrapper built against one header must load a library of that exact release. On load, verify a probe symbol such as `lightvm_config_default` with `GetProcAddress` or `dlsym` and fail fast when it is missing.

### Feature Gates
The C ABI is compiled only when both conditions hold: the `node` feature is absent and the build target is not `wasm32`. The official npm build enables `node` and therefore strips the C symbols entirely, and the wasm target replaces them with the `wasm-bindgen` surface. For a TPVMD you always build the default feature set from source; there is no prebuilt third-party binary to download.

## The ABI Contract

### Opaque Handles
`LightVM` and `LightVMExport` are opaque C structs. You never dereference them, never allocate them yourself and never copy their bytes. You only pass pointers you received from `lightvm_new` or `lightvm_export` back into the API. Every function that takes a handle tolerates `NULL`: a null handle returns `NULL` (or `LIGHTVM_ERR`) without crashing and without overwriting the error that made it null.

### Structs And Enum Values
Configuration travels in `#[repr(C)]` structs that you fill in and pass by pointer; results travel back as pointers to owned strings or as struct values. Enum ids are fixed integers shared with the TypeScript interface and must not be renumbered by your wrapper:

| Group | Ids |
| --- | --- |
| Capabilities | `LIGHTVM_CAPABILITY_CONTROL` = 0, `LIGHTVM_CAPABILITY_OBSERVE` = 1, `LIGHTVM_CAPABILITY_DEBUG` = 2, `LIGHTVM_CAPABILITY_UNSAFE` = 3 |
| Events | `LIGHTVM_EVENT_TICK` = 0, `LIGHTVM_EVENT_HALT` = 1, `LIGHTVM_EVENT_PANIC` = 2, `LIGHTVM_EVENT_START` = 3, `LIGHTVM_EVENT_FINISH` = 4 |
| Time budget | `LIGHTVM_TIME_BUDGET_DEFAULT` = -1, `LIGHTVM_TIME_BUDGET_CHEAP` = 0, `LIGHTVM_TIME_BUDGET_NORMAL` = 1, `LIGHTVM_TIME_BUDGET_EXPENSIVE` = 2 |
| Target arch | `LIGHTVM_TARGET_ARCH_AARCH64` = 0 |
| File type | `LIGHTVM_FILE_TYPE_ASSEMBLY` = 0, `LIGHTVM_FILE_TYPE_BINARY` = 1 |
| Status | `LIGHTVM_OK` = 0, `LIGHTVM_ERR` = -1 |

### Memory Ownership Rules
Get these wrong and you either leak or double-free. The complete ruleset:

| Pointer | Owner and lifetime |
| --- | --- |
| `char *` from `lightvm_run`, `lightvm_inspect`, `lightvm_embedded`, `lightvm_paniclog`, `lightvm_compile`, `lightvm_info`, `lightvm_export_call` and every `lightvm_tools_*` string result | Yours. Release with `lightvm_string_free`. |
| `const char *` from `lightvm_last_error` | Borrowed from a thread-local slot. Do not free it. It stays valid until the next failing call on the same thread. |
| `LightVM *` from `lightvm_new` | Yours. Release with `lightvm_free`, which accepts `NULL`. |
| `LightVMExport *` from `lightvm_export` | Yours. Release with `lightvm_export_free` **before** the owning `lightvm_free`. |
| Arrays inside `LightVMConfig` (`caps`, `allowed_imports`) | Borrowed for the duration of the `lightvm_new` call only; the VM copies them during the call. |
| `caps` returned by `lightvm_config_default` | Points at static storage that lives as long as the process. |

## Error Handling
The API signals failure with `NULL` or `LIGHTVM_ERR` and explains it through `lightvm_last_error()`, which returns the message of the last failed call **on the calling thread**. The slot is thread-local, so always read it on the thread that made the call. The message is also mirrored to stderr, which is convenient during bring-up and can be silenced by your wrapper.

Three properties matter for a binding author:

*   **Panic containment.** Every entry point runs your body inside a panic guard. A Rust panic never unwinds across the FFI boundary into your language; it is caught and converted into a `NULL` return with the message `Panic caught at the C ABI boundary`.
*   **Error codes.** Messages carry stable identifiers such as `LVM007` that you can match on instead of parsing prose. See the error code reference, for example [LVM007](/api-reference/error-codes/lvm007-code).
*   **Chain integrity.** When a chained call fails, `lightvm_last_error()` keeps the original failing message; a `NULL` that travels through further chained calls does not overwrite it.

The idiomatic wrapper looks like this: check the return value, fetch `lightvm_last_error()`, copy the message into a freshly allocated native string, and raise your language's native exception or error value from it. Never let the borrowed error pointer escape your wrapper.

## Capabilities And Defaults
The VM is capability-based: every privileged operation checks the capability set granted at construction. Capabilities cannot be added later, so your wrapper should expose them as construction-time presets.

| Capability | Gates |
| --- | --- |
| `Control` | Injecting variables, calling exported functions, bytecode optimization |
| `Observe` | `lightvm_inspect` |
| `Debug` | Reading and clearing the persisted paniclog |
| `Unsafe` | `lightvm_halt` |

`lightvm_config_default()` returns the same defaults as the TypeScript interface: capabilities default to Observe only, `max_io` is 100, `max_import` is 3, `max_alloc` is 50, `max_call` is 200, `max_jump` is 100, `max_ticks` is 1_000_000, `max_stack_size` is 128, `hint` and `diagnostic_links` are on, `backtrace`, `explain` and `nightly` are off, `allowed_imports` is empty, `unsafe_mode` is off and the time budget keeps the VM default. Copy the struct, patch only the fields you need, and pass it to `lightvm_new`.

## Handle Chaining
Setters and mutators return the same handle so calls nest like `return this` in the TypeScript API. On error they return `NULL`, and a `NULL` handle stays `NULL` through any further chained call without clobbering the earlier error.

```c
LightVM *vm = lightvm_new(NULL); /* NULL uses lightvm_config_default() */
if (vm == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  return 1;
}
/* Setters return the same handle, or NULL when the value is rejected. */
if (lightvm_set_max_ticks(vm, 1000) == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
lightvm_with_nightly(vm, true);
lightvm_free(vm);
```

## Execution Lifecycle

### Loading And Running
Load takes bytecode as JSON array text, run executes it and returns the result as JSON text, and both are chainable. A minimal program:

```c
LightVM *vm = lightvm_new(NULL);
if (lightvm_load(vm, "[[\"push\",42],[\"stop\"]]") == NULL) {
  fprintf(stderr, "lightvm: %s\n", lightvm_last_error());
  lightvm_free(vm);
  return 1;
}
LightVMRunOptions options = { .capture_return = true };
char *result = lightvm_run(vm, &options);
if (result != NULL) {
  printf("%s\n", result); /* JSON, includes 42 */
  lightvm_string_free(result);
}
char *state = lightvm_inspect(vm);
lightvm_string_free(state);
lightvm_free(vm);
```

A `NULL` options pointer runs with the defaults. Surrounding calls round out the lifecycle: `lightvm_provide` and `lightvm_provide_object` inject variables as JSON text (requires `Control`), `lightvm_embedded` runs the loaded bytecode and returns `{ value, outputs, halted }` as one JSON document, `lightvm_compile` writes the loaded bytecode to disk and returns the output path, `lightvm_info` returns version metadata, and `lightvm_halt` forces the running VM to stop (requires `Unsafe`).

### Events And Callbacks
`lightvm_on` registers a plain C function pointer plus a `user_data` slot:

```c
static void on_event(const char *event, const char *payload, void *user_data) {
  printf("%s %s\n", event, payload);
}

lightvm_on(vm, LIGHTVM_EVENT_START, on_event, NULL);
```

The contract around the callback:

*   The first argument is the event name as text (`Start`, `Tick`, `Finish`, `Halt`, `Panic`), the second is the payload as JSON text such as `{"operation":"run"}` or `null`.
*   Both pointers are valid only for the duration of the call. Copy what you need before returning.
*   Callbacks fire synchronously on the thread that drives the VM, during `lightvm_run` and its relatives.
*   Treat the callback as an observer. Calling back into the same handle re-entrantly (starting a second `lightvm_run` on it, for example) is undefined behavior; queue work and handle it after the call returns.
*   `user_data` can carry anything, including a pointer to a heap-allocated context that you free when the VM is destroyed.

### Calling Exported Functions
Exporting bridges VM-side functions into your host. Two gates apply: the `export` opcode is restricted to nightly mode (otherwise the loader rejects it with `LVM007`), and the program must actually execute its `export` instructions before a call can succeed.

```c
LightVM *vm = lightvm_new(NULL);
lightvm_with_nightly(vm, true);
lightvm_load(vm, source); /* source contains ["export","add"] */
lightvm_run(vm, NULL);    /* executes the export opcode */

LightVMExport *add = lightvm_export(vm, "add");
char *out = lightvm_export_call(vm, add, "[5, 6]"); /* Control required */
printf("%s\n", out); /* the raw JSON result, 11 */
lightvm_string_free(out);
lightvm_export_free(add);  /* before lightvm_free */
lightvm_free(vm);
```

`lightvm_export` only builds a handle and validates lazily: `lightvm_export_is_function` reports 1 for a function and 0 for a variable, while the actual lookup happens on `lightvm_export_call`. Arguments are a JSON array or `NULL` for none, and the result is raw JSON text. Handles are tied to their VM: never call one after its `lightvm_free`.

## LTC Tools
The toolchain functions convert between raw JSON bytecode and readable LTC assembly. `lightvm_tools_stringify_ltc`, `lightvm_tools_parse_ltc` and `lightvm_tools_parse_ltc_array` are stateless and take no handle. `lightvm_tools_optimize_bytecode` rebuilds a private optimizer from the source VM's tool state, so the source VM needs `Control`; its input may be the JSON array itself or a JSON string containing it. All four return owned strings.

## Threading Model
The error slot is thread-local, which is the only cross-thread guarantee the ABI makes. The library does not serialize access to a handle for you. As a distribution author, adopt these rules and document them in your wrapper:

*   Give each `LightVM *` a single owning thread. If you must share it, wrap every call in your language's external-locking discipline.
*   Read `lightvm_last_error()` on the thread that failed, immediately after the failing call, before any other API call on that thread.
*   Callbacks run on the VM's thread; `user_data` is your responsibility to make safe across that boundary.
*   Do not free a handle from a different thread while another thread may still be executing inside it.

## Porting Recipe
A working port follows the same sequence regardless of the target language:

1.  Build the library from source with `cargo build --release --locked` and package it next to `include/lightvm.h`.
2.  Generate bindings from the header with your ecosystem's generator (bindgen and c2ffi are common choices), or hand-write the `extern` block; the header is small enough to transcribe faithfully.
3.  Wrap `LightVM *` in a native handle type whose destructor calls `lightvm_free`, and do the same for `LightVMExport *` with `lightvm_export_free` registered before VM teardown.
4.  Map every `NULL` or `LIGHTVM_ERR` return to a native error raised from `lightvm_last_error()`, copying the message out of the borrowed buffer.
5.  Bridge JSON with your language's JSON library on both directions; never assemble or parse VM payloads by string concatenation.
6.  Expose capability presets at construction time, because the capability set cannot be widened after `lightvm_new`.
7.  Provide an event registration API that boxes a closure behind a C function pointer plus `user_data`, and document the no-re-entrancy rule.
8.  Run a conformance suite against the header: null handles, rejected values, bad JSON, missing capabilities, chained setters, event delivery, export calls with and without nightly mode, and panic containment.
9.  Verify symbol presence at load time and pin the wrapper to the exact library version it was built against.

A minimal Python wrapper using `ctypes` shows the shape every port converges to:

```python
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
```

## Symbol Reference
The complete exported surface, grouped as in `include/lightvm.h`. Signatures are copied verbatim from the header; treat the header itself as authoritative.

```c
/* Errors and memory */
const char *lightvm_last_error(void);
void lightvm_string_free(char *text);

/* Lifecycle */
LightVMConfig lightvm_config_default(void);
LightVM *lightvm_new(const LightVMConfig *config);
void lightvm_free(LightVM *vm);

/* Chainable setters: return the same handle, or NULL on error */
LightVM *lightvm_set_max_io(LightVM *vm, size_t value);
LightVM *lightvm_set_max_import(LightVM *vm, size_t value);
LightVM *lightvm_set_max_alloc(LightVM *vm, size_t value);
LightVM *lightvm_set_max_call(LightVM *vm, size_t value);
LightVM *lightvm_set_max_jump(LightVM *vm, size_t value);
LightVM *lightvm_set_max_ticks(LightVM *vm, uint64_t value);
LightVM *lightvm_set_max_stack_size(LightVM *vm, size_t value);
LightVM *lightvm_set_allowed_imports(LightVM *vm, const char *json_array);
LightVM *lightvm_set_time_budget(LightVM *vm, int budget);
LightVM *lightvm_with_unsafe_mode(LightVM *vm, bool enabled);
LightVM *lightvm_with_nightly(LightVM *vm, bool enabled);
LightVM *lightvm_with_backtrace(LightVM *vm, bool enabled);
LightVM *lightvm_with_explain(LightVM *vm, bool enabled);
LightVM *lightvm_with_hint(LightVM *vm, bool enabled);
LightVM *lightvm_with_diagnostic_links(LightVM *vm, bool enabled);

/* Execution */
LightVM *lightvm_load(LightVM *vm, const char *source);
LightVM *lightvm_provide(LightVM *vm, const char *name, const char *value_json);
LightVM *lightvm_provide_object(LightVM *vm, const char *json_object);
LightVM *lightvm_on(LightVM *vm, int event, lightvm_event_cb callback, void *user_data);
char *lightvm_run(LightVM *vm, const LightVMRunOptions *options);
char *lightvm_inspect(LightVM *vm);
char *lightvm_embedded(LightVM *vm);
char *lightvm_paniclog(LightVM *vm);
int lightvm_clear_paniclog(LightVM *vm);
void lightvm_halt(LightVM *vm);
char *lightvm_info(LightVM *vm); /* unavailable with the wasm feature */
LightVMCompileConfig lightvm_compile_config_default(void);
char *lightvm_compile(LightVM *vm, const LightVMCompileConfig *config);

/* Exports */
LightVMExport *lightvm_export(LightVM *vm, const char *name);
int lightvm_export_is_function(const LightVMExport *handle);
char *lightvm_export_call(LightVM *vm, const LightVMExport *handle, const char *args_json);
void lightvm_export_free(LightVMExport *handle);

/* LTC tools */
char *lightvm_tools_optimize_bytecode(LightVM *vm, const char *input);
char *lightvm_tools_stringify_ltc(const char *input);
char *lightvm_tools_parse_ltc(const char *code);
char *lightvm_tools_parse_ltc_array(const char *code);
```

::: info Support Level
The C ABI is a **Preview** feature: the symbols above are stable enough to build on, but the surface may still be refined before it reaches the [Stable](/support-levels) tier. Report gaps in the issue tracker and keep your wrapper version-pinned.
:::
