# Execution Lifecycle

## Loading And Running
Load takes bytecode as JSON array text, run executes it and returns the result as JSON text, and both are chainable. A minimal program:

::: code-group

<<< @/examples/tpvmd/minimalProgram.c{c:line-numbers}[Minimal Program]

:::

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:fcc11c4718b76e0b3dbc919f085bc9dad5d58bfd2170e5bdb5f81fde328e08d2 -->

A `NULL` options pointer runs with the defaults. Surrounding calls round out the lifecycle: `lightvm_provide` and `lightvm_provide_object` inject variables as JSON text (requires `Control`), `lightvm_embedded` runs the loaded bytecode and returns `{ value, outputs, halted }` as one JSON document (or `NULL` when the run fails), `lightvm_compile` writes the loaded bytecode to disk and returns the output path, `lightvm_info` returns version metadata, and `lightvm_halt` requests a running VM to stop (requires only the `Unsafe` capability; `unsafe_mode` is not required); a failed halt is reported through `lightvm_last_error()`.

<!-- /coderabbit-ai-generated:v1 -->

## Events And Callbacks
`lightvm_on` registers a plain C function pointer plus a `user_data` slot:

::: code-group

<<< @/examples/tpvmd/eventCallback.c{c:line-numbers}[Event Callback]

:::

The contract around the callback:

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:0b980a1e1a5ec6832a6bb68a00d54bc276ad5ec3d35cf759ede67b83ad1f7d21 -->

*   The first argument is the event name as text (`Start`, `Tick`, `Finish`, `Halt`, `Panic`), the second is the payload as JSON text such as `{"operation":"run"}` or `null`.
*   Both pointers are valid only for the duration of the call. Copy what you need before returning.
*   Callbacks fire synchronously on the thread that drives the VM, during `lightvm_run` and its relatives.
*   Treat the callback as an observer. Calling back into the same handle re-entrantly (starting a second `lightvm_run` on it, for example) is undefined behavior; queue work and handle it after the call returns. Do not call `lightvm_halt` from a callback.
*   `user_data` can carry anything, including a pointer to a heap-allocated context that you free when the VM is destroyed.

<!-- /coderabbit-ai-generated:v1 -->

## Calling Exported Functions
<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:683cc098dbe8424058a0f61d7aa4ead829e8c256deed65a864d8c8e91c1197a5 -->

The `export` opcode requires nightly mode; otherwise the loader rejects it with `LVM007`. Loading registers exported functions, so you can call them without first running the program or executing its `export` instructions.

<!-- /coderabbit-ai-generated:v1 -->

::: code-group

<<< @/examples/tpvmd/exportCall.c{c:line-numbers}[Export Call]

:::

<!-- coderabbit-ai-generated:v1 -->

<!-- coderabbit-ai-generated-section:v1:36aa04895d580a7fa022f3e5486fc8e01f665fad0bf556172e7428a6c37942e8 -->

`lightvm_export` only stores the export name: `lightvm_export_is_function` reports 1 for a function and 0 for a variable by resolving that name against the VM at call time, so exports loaded after `lightvm_export` are visible, and the actual call or read happens on `lightvm_export_call`. Arguments are a JSON array or `NULL` for none, and the result is raw JSON text. Handles are tied to their VM: never call one after its `lightvm_free`. Reading an exported variable can trigger a run if there is no runtime state from a previous run.

<!-- /coderabbit-ai-generated:v1 -->

## LTC Tools
The toolchain functions convert between raw JSON bytecode and readable LTC assembly. `lightvm_tools_stringify_ltc`, `lightvm_tools_parse_ltc` and `lightvm_tools_parse_ltc_array` are stateless and take no handle. `lightvm_tools_optimize_bytecode` rebuilds a private optimizer from the source VM's tool state, so the source VM needs `Control`; its input may be the JSON array itself or a JSON string containing it. All four return owned strings.
