/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::{LightVM, VmEventData};
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::krates::paniclog::{self, SafeState};
use crate::modules::vmerror::VMError;
use crate::types::{
  capability::Capability,
  instructions::Instructions,
  security_config::SecurityConfig,
  value::{FuncMetadata, RunOptions, Value},
  vmevent::VmEvent,
};
use smol_str::SmolStr;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

impl LightVM {
  pub(super) fn execute_typed(
    &self,
    entry: Option<usize>,
    args: Vec<Value>,
    capture_return: bool,
  ) -> Result<(String, Option<RunOptions>), VMError> {
    let options = RunOptions {
      entry,
      args,
      capture_return,
      imports: self._imports.clone(),
      halt_flag: self.should_halt.clone(),
      security_config: SecurityConfig {
        max_io: self.max_io,
        max_import: self.max_import,
        max_alloc: self.max_alloc,
        max_call: self.max_call,
        max_jump: self.max_jump,
        max_ticks: self.max_ticks,
        max_stack_size: self.max_stack_size,
        allowed_imports: self.allowed_imports.clone(),
        unsafe_mode: self.unsafe_mode,
        time_budget: self.time_budget,
      },
      symbol_table: None,
      vars: None,
    };
    let mut options = Some(options);
    let result = crate::vm::run::execute_and_log(self.bytecode.clone(), &mut options)?;
    Ok((result, options))
  }
  #[cfg(not(target_arch = "wasm32"))]
  pub(super) fn capture_panic(&self, category: &str, context: &str) {
    let listener_count = self.listeners.values().map(Vec::len).sum();
    paniclog::capture(
      category,
      context,
      SafeState::new(
        format!("{:?}", self.state),
        self.bytecode.len(),
        self.functions.len(),
        self.exported.len(),
        listener_count,
      ),
    );
  }
  pub fn new_node(
    security_config: SecurityConfig,
    nightly: bool,
    backtrace: bool,
    explain: bool,
    hint: bool,
    diagnostic_links: bool,
  ) -> Self {
    use crate::types::value::Value;
    use crate::types::vmstate::VmState;
    use ahash::AHashMap;
    use std::collections::HashSet;
    let caps_set = HashSet::new();
    Self {
      bytecode: Vec::new(),
      listeners: AHashMap::new(),
      caps: caps_set,
      should_halt: Arc::new(AtomicBool::new(false)),
      state: VmState::Idle,
      _outputs: Vec::new(),
      _last_value: Value::Undefined,
      functions: AHashMap::new(),
      exported: HashSet::new(),
      _imports: AHashMap::new(),
      last_run_options: None,
      max_io: security_config.max_io,
      max_import: security_config.max_import,
      max_alloc: security_config.max_alloc,
      max_call: security_config.max_call,
      max_jump: security_config.max_jump,
      max_ticks: security_config.max_ticks,
      max_stack_size: security_config.max_stack_size,
      allowed_imports: security_config.allowed_imports,
      unsafe_mode: security_config.unsafe_mode,
      time_budget: security_config.time_budget,
      nightly,
      backtrace,
      explain,
      hint,
      diagnostic_links,
    }
  }
  #[inline(always)]
  pub fn require(&self, cap: Capability) -> Result<(), VMError> {
    if !self.caps.contains(&cap) {
      return Err(VMError::SystemError(smol_str::SmolStr::new(format!(
        "Capability {:?} not granted",
        cap
      ))));
    }
    Ok(())
  }
  pub fn set_mode(&self, backtrace: bool, explain: bool, hint: bool, diagnostic_links: bool) {
    crate::modules::vmerror::config::set_thread_error_config(
      backtrace,
      explain,
      hint,
      diagnostic_links,
    );
  }
  pub fn index_metadata(&mut self) {
    self.functions.clear();
    self.exported.clear();
    let mut itoa_buf = itoa::Buffer::new();
    for (i, instr) in self.bytecode.iter().enumerate() {
      match instr {
        Instructions::Func(name, params, start, end, names) => {
          let idx_str = itoa_buf.format(i);
          let mut key = String::with_capacity(6 + idx_str.len());
          key.push_str("__idx_");
          key.push_str(idx_str);
          let meta = FuncMetadata {
            params_count: *params,
            param_names: names.to_vec(),
            start: *start,
            end: *end,
          };
          self.functions.insert(SmolStr::from(key), meta.clone());
          self.functions.insert(name.clone(), meta);
        }
        Instructions::Export(name) => {
          self.exported.insert(name.clone());
        }
        _ => {}
      }
    }
  }
  pub fn emit(&self, event: VmEvent, payload: serde_json::Value) {
    if let Some(listeners) = self.listeners.get(&event) {
      let data = VmEventData { event, payload };
      for listener in listeners {
        listener(&data);
      }
    }
  }
  #[inline]
  pub fn on_internal<F>(&mut self, event: VmEvent, callback: F) -> Result<(), String>
  where
    F: Fn(&VmEventData) + Send + Sync + 'static,
  {
    self
      .listeners
      .entry(event)
      .or_default()
      .push(Box::new(callback));
    Ok(())
  }
}
