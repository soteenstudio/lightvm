# Porting Recipe
A working port follows the same sequence regardless of the target language:

1.  Download the TPVMD archive for your platform from the [Releases](https://github.com/soteenstudio/lightvm/releases) tab and unpack it next to your wrapper sources; it already pairs the shared library with `include/lightvm.h`.
2.  Generate bindings from the header with your ecosystem's generator (bindgen and c2ffi are common choices), or hand-write the `extern` block; the header is small enough to transcribe faithfully.
3.  Wrap `LightVM *` in a native handle type whose destructor calls `lightvm_free`, and do the same for `LightVMExport *` with `lightvm_export_free` registered before VM teardown.
4.  Map every `NULL` or `LIGHTVM_ERR` return to a native error raised from `lightvm_last_error()`, copying the message out of the borrowed buffer.
5.  Bridge JSON with your language's JSON library on both directions; never assemble or parse VM payloads by string concatenation.
6.  Expose capability presets at construction time, because the capability set cannot be widened after `lightvm_new`.
7.  Provide an event registration API that boxes a closure behind a C function pointer plus `user_data`, and document the no-re-entrancy rule.
8.  Run a conformance suite against the header: null handles, rejected values, bad JSON, missing capabilities, chained setters, event delivery, export calls with and without nightly mode, and panic containment.
9.  Verify symbol presence at load time and pin the wrapper to the exact library version it was built against.

A minimal Python wrapper using `ctypes` shows the shape every port converges to:

::: code-group

<<< @/examples/tpvmd/pythonWrapper.py{python:line-numbers}[Python Wrapper]

:::

::: tip
Keep the wrapper thin: every rule above is verified by the conformance suite in step 8, so prefer failing loudly at bind time over inventing fallbacks.
:::
