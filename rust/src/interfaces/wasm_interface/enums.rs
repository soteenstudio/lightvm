/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

//! JS-friendly mirrors of the shared enum values so browser consumers can
//! import named constants (`Capability`, `VMEvent`, `TimeBudget`) exactly
//! like the TypeScript napi wrapper exposes them. The numeric values match
//! `ts/src/index.ts` one to one.

use wasm_bindgen::prelude::*;

/// Capability flags accepted by the `caps` config array.
#[wasm_bindgen]
pub enum Capability {
  Control = 0,
  Observe = 1,
  Debug = 2,
  Unsafe = 3,
}
/// VM lifecycle events accepted by `on()`.
#[wasm_bindgen]
pub enum VMEvent {
  Tick = 0,
  Halt = 1,
  Panic = 2,
  Start = 3,
  Finish = 4,
}
/// Optimization time budgets accepted by `setTimeBudget()`.
#[wasm_bindgen]
pub enum TimeBudget {
  Cheap = 0,
  Normal = 1,
  Expensive = 2,
}
