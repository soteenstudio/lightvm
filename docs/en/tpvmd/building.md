# Building The Distribution

## Artifact And Header
Build from a clean checkout so the header and the binary come from the same commit:

::: code-group

<<< @/examples/tpvmd/build.sh{sh:line-numbers}[Build]

:::

The library lands in `target/release/` as `lightvm.dll` on Windows, `liblightvm.so` on Linux and `liblightvm.dylib` on macOS. Copy it together with `include/lightvm.h` into your distribution artifact. The crate is compiled with `crate-type = ["rlib", "cdylib"]`, so the same build also produces the Rust library.

Ship the header and the binary from the same version. The ABI is not namespaced and symbols are not versioned: a wrapper built against one header must load a library of that exact release. On load, verify a probe symbol such as `lightvm_config_default` with `GetProcAddress` or `dlsym` and fail fast when it is missing.

## Feature Gates
The C ABI is compiled only when both conditions hold: the `node` feature is absent and the build target is not `wasm32`. The official npm build enables `node` and therefore strips the C symbols entirely, and the wasm target replaces them with the `wasm-bindgen` surface. For a TPVMD you always build the default feature set from source; there is no prebuilt third-party binary to download.
