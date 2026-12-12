# The ABI Contract
This page documents the structural guarantees your wrapper may rely on. Every rule below is enforced by the C entry points in `include/lightvm.h`.

## Opaque Handles
`LightVM` and `LightVMExport` are opaque C structs. You never dereference them, never allocate them yourself and never copy their bytes. You only pass pointers you received from `lightvm_new` or `lightvm_export` back into the API. Every function that takes a handle tolerates `NULL`: a null handle returns `NULL` (or `LIGHTVM_ERR`) without crashing and without overwriting the error that made it null.

## Structs And Enum Values
Configuration travels in `#[repr(C)]` structs that you fill in and pass by pointer; results travel back as pointers to owned strings or as struct values. Enum ids are fixed integers shared with the TypeScript interface and must not be renumbered by your wrapper:

| Group | Ids |
| --- | --- |
| Capabilities | `LIGHTVM_CAPABILITY_CONTROL` = 0, `LIGHTVM_CAPABILITY_OBSERVE` = 1, `LIGHTVM_CAPABILITY_DEBUG` = 2, `LIGHTVM_CAPABILITY_UNSAFE` = 3 |
| Events | `LIGHTVM_EVENT_TICK` = 0, `LIGHTVM_EVENT_HALT` = 1, `LIGHTVM_EVENT_PANIC` = 2, `LIGHTVM_EVENT_START` = 3, `LIGHTVM_EVENT_FINISH` = 4 |
| Time budget | `LIGHTVM_TIME_BUDGET_DEFAULT` = -1, `LIGHTVM_TIME_BUDGET_CHEAP` = 0, `LIGHTVM_TIME_BUDGET_NORMAL` = 1, `LIGHTVM_TIME_BUDGET_EXPENSIVE` = 2 |
| Target arch | `LIGHTVM_TARGET_ARCH_AARCH64` = 0 |
| File type | `LIGHTVM_FILE_TYPE_ASSEMBLY` = 0, `LIGHTVM_FILE_TYPE_BINARY` = 1 |
| Status | `LIGHTVM_OK` = 0, `LIGHTVM_ERR` = -1 |

## Memory Ownership Rules
Get these wrong and you either leak or double-free. The complete ruleset:

| Pointer | Owner and lifetime |
| --- | --- |
| `char *` from `lightvm_run`, `lightvm_inspect`, `lightvm_embedded`, `lightvm_paniclog`, `lightvm_compile`, `lightvm_info`, `lightvm_export_call` and every `lightvm_tools_*` string result | Yours. Release with `lightvm_string_free`. |
| `const char *` from `lightvm_last_error` | Borrowed from a thread-local slot. Do not free it. It stays valid until the next failing call on the same thread. |
| `LightVM *` from `lightvm_new` | Yours. Release with `lightvm_free`, which accepts `NULL`. |
| `LightVMExport *` from `lightvm_export` | Yours. Release with `lightvm_export_free` **before** the owning `lightvm_free`. |
| Arrays inside `LightVMConfig` (`caps`, `allowed_imports`) | Borrowed for the duration of the `lightvm_new` call only; the VM copies them during the call. |
| `caps` returned by `lightvm_config_default` | Points at static storage that lives as long as the process. |

## Handle Chaining
Setters and mutators return the same handle so calls nest like `return this` in the TypeScript API. On error they return `NULL`, and a `NULL` handle stays `NULL` through any further chained call without clobbering the earlier error.

::: code-group

<<< @/examples/tpvmd/handleChaining.c{c:line-numbers}[Handle Chaining]

:::
