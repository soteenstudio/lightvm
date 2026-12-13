/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::types::{
  capability::Capability,
  instructions::Instructions,
  time_budget::TimeBudget,
  value::{FuncMetadata, RunOptions, Value},
  vmevent::VmEvent,
  vmstate::VmState,
};
use ahash::AHashMap;
use serde::Serialize;
use smol_str::SmolStr;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

mod exports;
mod lifecycle;
mod paniclog;
mod state;
#[cfg(test)]
mod tests;
mod tools;

#[derive(Debug)]
pub struct VmEventData {
  pub event: VmEvent,
  pub payload: serde_json::Value,
}
pub type VmCallback = Box<dyn Fn(&VmEventData) + Send + Sync>;
pub type VmEventMap = AHashMap<VmEvent, Vec<VmCallback>>;
#[derive(Serialize)]
struct ValuePayload {
  defined: bool,
  value: Value,
}
pub struct LightVM {
  pub bytecode: Vec<Instructions>,
  pub listeners: VmEventMap,
  pub caps: HashSet<Capability>,
  pub should_halt: Arc<AtomicBool>,
  pub state: VmState,
  pub _outputs: Vec<String>,
  pub _last_value: Value,
  pub functions: AHashMap<SmolStr, FuncMetadata>,
  pub exported: HashSet<SmolStr>,
  pub _imports: AHashMap<SmolStr, Value>,
  pub last_run_options: Option<RunOptions>,
  pub max_io: usize,
  pub max_import: usize,
  pub max_alloc: usize,
  pub max_call: usize,
  pub max_jump: usize,
  pub max_ticks: u64,
  pub max_stack_size: usize,
  pub allowed_imports: Vec<String>,
  pub unsafe_mode: bool,
  pub time_budget: TimeBudget,
  pub nightly: bool,
  pub backtrace: bool,
  pub explain: bool,
  pub hint: bool,
  pub diagnostic_links: bool,
}
