# Building The Distribution

## Artifact And Header
Every GitHub release ships prebuilt TPVMD archives. Open the [Releases](https://github.com/soteenstudio/lightvm/releases) tab of this repository, pick the archive for your platform and unpack it:

::: code-group

<<< @/examples/tpvmd/download.sh{sh:line-numbers}[Download]

:::

Each archive pairs the shared library with `include/lightvm.h` from the same commit: `lightvm.dll` on Windows, `liblightvm.so` on Linux and `liblightvm.dylib` on macOS. The crate is compiled with `crate-type = ["rlib", "cdylib"]`, so the same build also produces the Rust library.

Ship the header and the binary from the same version. The ABI is not namespaced and symbols are not versioned: a wrapper built against one header must load a library of that exact release. On load, verify a probe symbol such as `lightvm_config_default` with `GetProcAddress` or `dlsym` and fail fast when it is missing.

## Feature Gates
The C ABI is compiled only when both conditions hold: the `node` feature is absent and the build target is not `wasm32`. The official npm build enables `node` and therefore strips the C symbols entirely, and the wasm target replaces them with the `wasm-bindgen` surface. The attached archives are built with the default feature set, so every prebuilt TPVMD artifact contains the C symbols; if your platform is missing from the release, build the default feature set from source with `cargo build --profile tpvmd --locked`, the same unwind-enabled profile the attached archives use.
