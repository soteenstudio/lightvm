# Capabilities And Defaults
The VM is capability-based: every privileged operation checks the capability set granted at construction. Capabilities cannot be added later, so your wrapper should expose them as construction-time presets.

| Capability | Gates |
| --- | --- |
| `Control` | Injecting variables, running programs (`lightvm_run`, `lightvm_embedded`), calling exported functions, compiling bytecode, bytecode optimization |
| `Observe` | `lightvm_inspect` |
| `Debug` | Reading and clearing the persisted paniclog |
| `Unsafe` | `lightvm_halt` |

`lightvm_config_default()` returns the same defaults as the TypeScript interface: capabilities default to Observe only, `max_io` is 100, `max_import` is 3, `max_alloc` is 50, `max_call` is 200, `max_jump` is 100, `max_ticks` is 1_000_000, `max_stack_size` is 128, `hint` and `diagnostic_links` are on, `backtrace`, `explain` and `nightly` are off, `allowed_imports` is empty, `unsafe_mode` is off and the time budget keeps the VM default. Copy the struct, patch only the fields you need, and pass it to `lightvm_new`.

::: info
The capability set is fixed at `lightvm_new` time; there is no later call that can widen it. Model this in your wrapper's constructor rather than in a setter.
:::
