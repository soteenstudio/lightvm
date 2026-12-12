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
This guide is written for experts. You are expected to know the C interop story of your target language (FFI declarations, calling conventions, symbol loading), how your runtime represents JSON, and its threading model. You do not need to know Rust: the header is self-contained and every semantic detail you depend on is documented here.

If you only need to call LightVM from Node.js or from Rust directly, use the official bindings instead. A TPVMD is the heavier path and exists for languages without one.

## Guide Contents

*   [Building the Distribution](/tpvmd/building)
*   [The ABI Contract](/tpvmd/abi-contract)
*   [Error Handling](/tpvmd/error-handling)
*   [Capabilities and Defaults](/tpvmd/capabilities)
*   [Execution Lifecycle](/tpvmd/execution)
*   [Threading Model](/tpvmd/threading)
*   [Porting Recipe](/tpvmd/porting)
*   [Symbol Reference](/tpvmd/symbol-reference)
