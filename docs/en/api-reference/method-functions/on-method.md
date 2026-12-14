# On Method <Badge type="warning" text="Nightly" />
The `on` method is the event-driven heart of `LightVM`, allowing you to hook into specific VM lifecycle events. By registering callbacks, you can react to internal state changes and execution milestones in real-time.

## Using TypeScript
For **TypeScript**, the `on` method allows you to attach event listeners that execute whenever a registered event is triggered. This is ideal for logging, monitoring VM state changes, or triggering external logic when specific conditions are met.

::: code-group

<<< @/examples/methodFunctions/onEventTick.ts{ts:line-numbers}[On Event Tick]

<<< @/examples/methodFunctions/onEventHalt.ts{ts:line-numbers}[On Event Halt]

<<< @/examples/methodFunctions/onEventStart.ts{ts:line-numbers}[On Event Start]

<<< @/examples/methodFunctions/onEventFinish.ts{ts:line-numbers}[On Event Finish]

:::

::: warning Asynchronous Delivery
In **TypeScript**, listeners are invoked asynchronously through Node's event loop, so a one-shot script can exit before its queued callbacks run and print nothing. Keep the process alive after the triggering call (a server, a REPL, or a pending timer) to observe the events. **Rust** listeners run synchronously and print immediately.
:::

## Using Rust
In **Rust**, the `on` method enables you to define event handlers that integrate directly with your system's logic. This allows for robust asynchronous notification when the VM enters a certain state, such as halting or encountering an error.

::: code-group

<<< @/examples/methodFunctions/on_event_tick.rs{rust:line-numbers}[On Event Tick]

<<< @/examples/methodFunctions/on_event_halt.rs{rust:line-numbers}[On Event Halt]

<<< @/examples/methodFunctions/on_event_start.rs{rust:line-numbers}[On Event Start]

<<< @/examples/methodFunctions/on_event_finish.rs{rust:line-numbers}[On Event Finish]

:::

::: info
**Capability Required**: no specific capability

**Owned Events**: `Tick`, `Halt`, `Panic`, `Start`, and `Finish`
:::
