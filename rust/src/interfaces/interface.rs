/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::codegen::compile::compile;
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::krates::paniclog::{self, SafeState};
#[cfg(not(feature = "wasm"))]
use crate::modules::versions::get_versions;
use crate::modules::vmerror::VMError;
use crate::modules::{
  gazle::optimize_bytecode::optimize_bytecode, itme::benchmark::Benchmark,
  krates::has_nightly_opcodes::has_nightly_opcodes,
};
#[cfg(not(feature = "wasm"))]
use crate::types::info_vm::InfoVM;
use crate::types::{
  capability::Capability,
  compile_config::CompileConfig,
  instructions::Instructions,
  security_config::SecurityConfig,
  time_budget::TimeBudget,
  value::{FuncMetadata, RunOptions, Value},
  vmevent::VmEvent,
  vmstate::VmState,
};
use ahash::AHashMap;
use regex::Regex;
use serde::Serialize;
use smol_str::SmolStr;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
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
impl LightVM {
  fn execute_typed(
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
  fn capture_panic(&self, category: &str, context: &str) {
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
  #[cfg(not(feature = "wasm"))]
  pub fn info_internal(&mut self) -> InfoVM {
    get_versions()
  }
  pub fn load_internal(&mut self, source: String) -> Result<(), VMError> {
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    let trimmed = source.trim();
    let raw_code: String;
    if trimmed.starts_with('[') {
      raw_code = trimmed.to_string();
    } else {
      let path = std::path::Path::new(trimmed);
      if path.exists() {
        raw_code = std::fs::read_to_string(path)
          .map_err(|e| VMError::SystemError(smol_str::SmolStr::new(e.to_string())))?;
      } else {
        return Err(VMError::InvalidOpcode {
          ip: 0,
          code: smol_str::SmolStr::new("INVALID_SOURCE"),
        });
      }
    }
    if !self.nightly && has_nightly_opcodes(&raw_code) {
      let mut nightly_ip = 0;
      if let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&raw_code) {
        for (ip, item) in list.iter().enumerate() {
          if has_nightly_opcodes(&item.to_string()) {
            nightly_ip = ip;
            break;
          }
        }
      }
      return Err(VMError::FeatureRestricted {
        ip: nightly_ip,
        feature: "Nightly Opcodes (Experimental)",
      });
    }
    if raw_code.starts_with('[') {
      let raw_list: Vec<serde_json::Value> = serde_json::from_str(&raw_code).map_err(|e| {
        VMError::SystemError(smol_str::SmolStr::new(format!(
          "Failed to parse JSON: {}",
          e
        )))
      })?;
      self.bytecode = raw_list
        .iter()
        .enumerate()
        .map(|(ip, item)| Instructions::from_json_array(item, ip))
        .collect::<Result<Vec<Instructions>, VMError>>()?;
    } else {
      self.bytecode = crate::utils::loader::parse_ltc(&raw_code);
    }
    self.index_metadata();
    self.last_run_options = None;
    Ok(())
  }
  pub fn run_internal(&mut self, options: Option<RunOptions>) -> Result<String, VMError> {
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    self.require(Capability::Control)?;
    if self.bytecode.is_empty() {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: smol_str::SmolStr::new("EMPTY_BYTECODE"),
      });
    }
    self.state = VmState::Running;
    self.emit(VmEvent::Start, serde_json::json!({ "operation": "run" }));
    self.emit(VmEvent::Tick, serde_json::json!({ "state": "start" }));
    let (result, options) = self.execute_typed(
      None,
      Vec::new(),
      options.is_some_and(|options| options.capture_return),
    )?;
    self.last_run_options = options;
    self.state = VmState::Idle;
    self.emit(VmEvent::Finish, serde_json::json!({ "operation": "run" }));
    Ok(result)
  }
  #[inline]
  pub fn compile_internal(&mut self, config: CompileConfig) -> Result<(), VMError> {
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    self.require(Capability::Control)?;
    if self.bytecode.is_empty() {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: smol_str::SmolStr::new("EMPTY_BYTECODE"),
      });
    }
    self.state = VmState::Running;
    let emit_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      self.emit(
        VmEvent::Start,
        serde_json::json!({ "operation": "compile" }),
      );
      self.emit(
        VmEvent::Tick,
        serde_json::json!({ "state": "compile_start" }),
      );
    }));
    if emit_result.is_err() {
      #[cfg(not(target_arch = "wasm32"))]
      self.capture_panic("listener_panic", "compile_start");
      self.state = VmState::Idle;
      return Err(VMError::SystemError(
        "Compile lifecycle listener panicked during compile_start".into(),
      ));
    }
    let compile_result = compile(
      &self.bytecode,
      config.target_arch,
      config.path,
      config.file_type,
    );
    self.state = VmState::Idle;
    compile_result?;
    let emit_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      self.emit(
        VmEvent::Tick,
        serde_json::json!({ "state": "compile_success" }),
      );
      self.emit(
        VmEvent::Finish,
        serde_json::json!({ "operation": "compile" }),
      );
    }));
    if emit_result.is_err() {
      #[cfg(not(target_arch = "wasm32"))]
      self.capture_panic("listener_panic", "compile_success");
      return Err(VMError::SystemError(
        "Compile lifecycle listener panicked during compile_success".into(),
      ));
    }
    Ok(())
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
  pub fn provide_internal(
    &mut self,
    name: SmolStr,
    value: serde_json::Value,
  ) -> Result<(), VMError> {
    self.require(Capability::Control)?;
    let val: Value = value.into();
    self._imports.insert(name, val);
    Ok(())
  }
  #[inline]
  pub fn inspect_internal(&self) -> Result<String, VMError> {
    self.require(Capability::Observe)?;
    let info = serde_json::json!({
        "state": format!("{:?}", self.state),
        "instructions": self.bytecode.len(),
        "capabilities": self.caps.iter().collect::<Vec<_>>(),
        "functions": self.functions.len(),
        "exported": self.exported.iter().collect::<Vec<_>>()
    });
    Ok(info.to_string())
  }
  #[inline]
  pub fn halt_internal(&mut self) -> Result<(), VMError> {
    self.require(Capability::Unsafe)?;
    self.should_halt.store(true, Ordering::Relaxed);
    self.state = VmState::Halted;
    self.emit(VmEvent::Halt, serde_json::Value::Null);
    Ok(())
  }
  pub fn call_exported_internal(
    &mut self,
    name: String,
    args_raw: serde_json::Value,
  ) -> Result<String, VMError> {
    self.require(Capability::Control)?;
    if !self.exported.contains(name.as_str()) {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: SmolStr::new(format!("NOT_EXPORTED:{}", name)),
      });
    }
    let fn_meta = self
      .functions
      .get(name.as_str())
      .ok_or_else(|| VMError::InvalidOpcode {
        ip: 0,
        code: SmolStr::new(format!("NOT_FOUND:{}", name)),
      })?;
    let json_args = args_raw.to_string();
    let args: Vec<Value> = serde_json::from_str(&json_args)
      .map_err(|e| VMError::SystemError(SmolStr::new(format!("Invalid args: {}", e))))?;
    self.state = VmState::Running;
    let result_run = self
      .execute_typed(Some(fn_meta.start), args, true)
      .map(|(result, _)| result);
    self.state = VmState::Idle;
    result_run
  }
  pub fn var_exported_internal(&mut self, name: String) -> Result<String, VMError> {
    self.require(Capability::Observe)?;
    let smol_name = SmolStr::new(name);
    if !self.exported.contains(&smol_name) {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: SmolStr::new(format!("NOT_EXPORTED:{}", smol_name)),
      });
    }
    if self.last_run_options.is_none() {
      self.run_internal(None)?;
    }
    let opts = self
      .last_run_options
      .as_ref()
      .ok_or_else(|| VMError::SystemError(SmolStr::new("No runtime state available")))?;
    let sym_table = opts
      .symbol_table
      .as_ref()
      .ok_or_else(|| VMError::SystemError(SmolStr::new("Symbol table not available")))?;
    let vars = opts
      .vars
      .as_ref()
      .ok_or_else(|| VMError::SystemError(SmolStr::new("Variables state not available")))?;
    let idx = sym_table.get(&smol_name).ok_or_else(|| {
      VMError::SystemError(SmolStr::new(format!(
        "Symbol '{}' not found in symbol table",
        smol_name
      )))
    })?;
    let val = vars.get(*idx).cloned().unwrap_or(Value::Undefined);
    let is_uninitialized = matches!(val, Value::Undefined)
      || matches!(&val, Value::Marker(marker) if marker.as_str() == "NoInitExpression");
    let defined = !is_uninitialized;
    let payload = ValuePayload {
      defined,
      value: if is_uninitialized {
        Value::Undefined
      } else {
        val
      },
    };
    serde_json::to_string(&payload).map_err(|e| {
      VMError::SystemError(SmolStr::new(format!("Failed to stringify variable: {}", e)))
    })
  }
  #[inline]
  pub fn get_outputs_internal(&mut self) -> Result<Vec<String>, VMError> {
    self.require(Capability::Observe)?;
    Ok(std::mem::take(&mut self._outputs))
  }
  #[inline]
  pub fn clear_outputs_internal(&mut self) -> Result<(), VMError> {
    self.require(Capability::Control)?;
    self._outputs.clear();
    Ok(())
  }
  #[inline]
  pub fn black_box<T>(value: T) -> T {
    std::hint::black_box(value)
  }
  #[inline]
  pub fn bench(&self, name: &str) -> Result<Benchmark, VMError> {
    self.require(Capability::Debug)?;
    Ok(Benchmark::new(name))
  }
  #[cfg(not(target_arch = "wasm32"))]
  pub fn list_paniclog_internal(&self) -> Result<String, VMError> {
    self.list_paniclog_with(paniclog::export)
  }
  #[cfg(not(target_arch = "wasm32"))]
  fn list_paniclog_with(
    &self,
    export: impl FnOnce() -> std::io::Result<String>,
  ) -> Result<String, VMError> {
    self.require(Capability::Debug)?;
    export().map_err(|_| VMError::SystemError("Paniclog unavailable".into()))
  }
  #[cfg(not(target_arch = "wasm32"))]
  pub fn clear_paniclog_internal(&self) -> Result<(), VMError> {
    self.require(Capability::Debug)?;
    paniclog::clear().map_err(|_| VMError::SystemError("Paniclog unavailable".into()))
  }
  #[allow(dead_code)]
  pub fn optimize_bytecode_internal(
    &mut self,
    bytecode_raw: serde_json::Value,
  ) -> Result<String, VMError> {
    let optimized = self.optimize_bytecode_typed(bytecode_raw)?;
    serde_json::to_string(&optimized)
      .map_err(|e| VMError::SystemError(format!("Failed to stringify: {}", e).into()))
  }
  pub(crate) fn optimize_bytecode_typed(
    &mut self,
    bytecode_raw: serde_json::Value,
  ) -> Result<serde_json::Value, VMError> {
    self.require(Capability::Control)?;
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    let json_str = bytecode_raw.to_string();
    if !self.nightly && has_nightly_opcodes(&json_str) {
      let mut nightly_ip = 0;
      if let Ok(raw_list) = serde_json::from_value::<Vec<serde_json::Value>>(bytecode_raw.clone()) {
        for (ip, item) in raw_list.iter().enumerate() {
          if has_nightly_opcodes(&item.to_string()) {
            nightly_ip = ip;
            break;
          }
        }
      }
      return Err(VMError::FeatureRestricted {
        ip: nightly_ip,
        feature: "Nightly Opcodes (Experimental)",
      });
    }
    let raw_list = match bytecode_raw {
      serde_json::Value::Array(raw_list) => raw_list,
      value => serde_json::from_str::<Vec<serde_json::Value>>(&value.to_string())
        .map_err(|e| VMError::SystemError(format!("Invalid JSON format: {}", e).into()))?,
    };
    let bytecode: Result<Vec<Instructions>, VMError> = raw_list
      .iter()
      .enumerate()
      .map(|(ip, item)| Instructions::from_json_array(item, ip))
      .collect();
    let optimized = optimize_bytecode(bytecode?, self.time_budget);
    serde_json::to_value(optimized)
      .map_err(|e| VMError::SystemError(format!("Failed to stringify: {}", e).into()))
  }
  // TODO: Is there a bug in the following code?
  pub fn parse_ltc_internal(code: String) -> Result<String, VMError> {
    static RE_IP_INTERNAL: OnceLock<Regex> = OnceLock::new();
    static RE_TOKEN_INTERNAL: OnceLock<Regex> = OnceLock::new();
    let re_ip = RE_IP_INTERNAL.get_or_init(|| Regex::new(r"\s;; IP=(\d+)").unwrap());
    let re_token =
      RE_TOKEN_INTERNAL.get_or_init(|| Regex::new(r#""([^"\\]|\\.)*"|[^\s;]+"#).unwrap());
    let cleaned_code = re_ip.replace_all(&code, "");
    let mut array_of_array: Vec<Vec<serde_json::Value>> = Vec::new();
    for line in cleaned_code.split(['\n', ';']) {
      let trimmed = line.trim();
      if trimmed.is_empty() {
        continue;
      }
      let mut current_line: Vec<serde_json::Value> = Vec::new();
      for m in re_token.find_iter(trimmed) {
        let arg = m.as_str();
        let val = if arg.starts_with('"') && arg.ends_with('"') && arg.len() >= 2 {
          serde_json::from_str::<serde_json::Value>(arg)
            .unwrap_or_else(|_| serde_json::Value::from(&arg[1..arg.len() - 1]))
        } else if let Ok(num) = arg.parse::<f64>() {
          serde_json::Value::from(num)
        } else {
          serde_json::Value::from(arg)
        };
        current_line.push(val);
      }
      if !current_line.is_empty() {
        array_of_array.push(current_line);
      }
    }
    serde_json::to_string(&array_of_array).map_err(|e| {
      VMError::SystemError(smol_str::SmolStr::from(format!(
        "Failed to stringify parsed LTC: {}",
        e
      )))
    })
  }
  pub fn parse_ltc_array_internal(code: String) -> Result<String, VMError> {
    let instructions = crate::utils::loader::parse_ltc_to_vec(&code);
    serde_json::to_string(&instructions).map_err(|e| {
      VMError::SystemError(smol_str::SmolStr::from(format!(
        "Failed to stringify parsed instructions: {}",
        e
      )))
    })
  }
  pub fn stringify_ltc_internal(bytecode_raw: serde_json::Value) -> Result<String, VMError> {
    let json_str = bytecode_raw.to_string();
    let raw_list: Vec<serde_json::Value> = serde_json::from_str(&json_str)
      .map_err(|e| VMError::SystemError(format!("Invalid JSON format: {}", e).into()))?;
    let instructions: Result<Vec<Instructions>, VMError> = Ok(
      raw_list
        .iter()
        .enumerate()
        .map(|(ip, item)| Instructions::from_json_array(item, ip))
        .collect::<Result<Vec<Instructions>, _>>(),
    )?;
    Ok(crate::utils::loader::stringify_ltc(instructions?))
  }
}
#[cfg(test)]
mod tests {
  use super::*;
  use crate::types::{capability::Capability, value::Value, vmevent::VmEvent, vmstate::VmState};
  use ahash::AHashMap;
  use smol_str::SmolStr;
  use std::{
    collections::HashSet,
    sync::{
      Arc, Mutex,
      atomic::{AtomicBool, AtomicUsize, Ordering},
    },
  };
  fn make_vm(caps: Vec<Capability>) -> LightVM {
    use crate::types::security_config::SecurityConfig;
    let mut caps_set = HashSet::new();
    if caps.is_empty() {
      caps_set.insert(Capability::Observe);
    } else {
      for cap in caps {
        caps_set.insert(cap);
      }
    }
    let default_security = SecurityConfig::default();
    LightVM {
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
      max_io: default_security.max_io,
      max_import: default_security.max_import,
      max_alloc: default_security.max_alloc,
      max_call: default_security.max_call,
      max_jump: default_security.max_jump,
      max_ticks: default_security.max_ticks,
      max_stack_size: default_security.max_stack_size,
      allowed_imports: default_security.allowed_imports,
      unsafe_mode: default_security.unsafe_mode,
      time_budget: default_security.time_budget,
      nightly: false,
      backtrace: false,
      explain: false,
      hint: true,
      diagnostic_links: true,
    }
  }
  #[test]
  fn require_success_when_capability_exists() {
    let vm = make_vm(vec![Capability::Control]);
    assert!(vm.require(Capability::Control).is_ok());
  }
  #[test]
  fn require_fails_when_capability_missing() {
    let vm = make_vm(vec![Capability::Observe]);
    assert!(vm.require(Capability::Control).is_err());
  }
  #[test]
  fn on_internal_registers_listener() {
    let mut vm = make_vm(vec![]);
    vm.on_internal(VmEvent::Tick, |_| {}).unwrap();
    assert_eq!(vm.listeners.get(&VmEvent::Tick).unwrap().len(), 1);
  }
  #[test]
  fn emit_calls_listener() {
    let mut vm = make_vm(vec![]);
    let called = Arc::new(AtomicBool::new(false));
    let flag = called.clone();
    vm.on_internal(VmEvent::Tick, move |_| {
      flag.store(true, Ordering::SeqCst);
    })
    .unwrap();
    vm.emit(VmEvent::Tick, serde_json::json!({"state":"start"}));
    assert!(called.load(Ordering::SeqCst));
  }
  #[test]
  fn emit_passes_payload() {
    let mut vm = make_vm(vec![]);
    let payload = Arc::new(Mutex::new(String::new()));
    let payload_ref = payload.clone();
    vm.on_internal(VmEvent::Tick, move |data| {
      *payload_ref.lock().unwrap() = data.payload.to_string();
    })
    .unwrap();
    vm.emit(VmEvent::Tick, serde_json::json!({"hello":"world"}));
    assert_eq!(*payload.lock().unwrap(), r#"{"hello":"world"}"#);
  }
  #[test]
  fn emit_calls_all_registered_listeners() {
    let mut vm = make_vm(vec![]);
    let count = Arc::new(AtomicUsize::new(0));
    let c1 = count.clone();
    let c2 = count.clone();
    vm.on_internal(VmEvent::Tick, move |_| {
      c1.fetch_add(1, Ordering::SeqCst);
    })
    .unwrap();
    vm.on_internal(VmEvent::Tick, move |_| {
      c2.fetch_add(1, Ordering::SeqCst);
    })
    .unwrap();
    vm.emit(VmEvent::Tick, serde_json::Value::Null);
    assert_eq!(count.load(Ordering::SeqCst), 2);
  }
  #[test]
  fn provide_internal_adds_import() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm.provide_internal(SmolStr::new("foo"), serde_json::json!(123))
      .unwrap();
    assert!(vm._imports.contains_key("foo"));
  }
  #[test]
  fn provide_internal_requires_control_capability() {
    let mut vm = make_vm(vec![Capability::Observe]);
    assert!(
      vm.provide_internal(SmolStr::new("foo"), serde_json::json!(123),)
        .is_err()
    );
  }
  #[test]
  fn inspect_internal_returns_valid_json() {
    let vm = make_vm(vec![Capability::Observe]);
    let json = vm.inspect_internal().unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert!(parsed.get("state").is_some());
    assert!(parsed.get("instructions").is_some());
    assert!(parsed.get("capabilities").is_some());
  }
  #[test]
  fn inspect_internal_requires_observe_capability() {
    let vm = make_vm(vec![Capability::Control]);
    assert!(vm.inspect_internal().is_err());
  }
  #[test]
  fn halt_internal_changes_state() {
    let mut vm = make_vm(vec![Capability::Unsafe]);
    vm.halt_internal().unwrap();
    assert_eq!(vm.state, VmState::Halted);
  }
  #[test]
  fn halt_internal_emits_event() {
    let mut vm = make_vm(vec![Capability::Unsafe]);
    let called = Arc::new(AtomicBool::new(false));
    let flag = called.clone();
    vm.on_internal(VmEvent::Halt, move |_| {
      flag.store(true, Ordering::SeqCst);
    })
    .unwrap();
    vm.halt_internal().unwrap();
    assert!(called.load(Ordering::SeqCst));
  }
  #[test]
  fn get_outputs_internal_returns_and_clears_outputs() {
    let mut vm = make_vm(vec![Capability::Observe]);
    vm._outputs.push("hello".into());
    vm._outputs.push("world".into());
    let outputs = vm.get_outputs_internal().unwrap();
    assert_eq!(outputs.len(), 2);
    assert!(vm._outputs.is_empty());
  }
  #[test]
  fn clear_outputs_internal_clears_outputs() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm._outputs.push("hello".into());
    vm._outputs.push("world".into());
    vm.clear_outputs_internal().unwrap();
    assert!(vm._outputs.is_empty());
  }
  #[test]
  fn run_internal_rejects_empty_bytecode() {
    let mut vm = make_vm(vec![Capability::Control]);
    let result = vm.run_internal(None);
    assert!(result.is_err());
  }
  #[test]
  fn run_internal_uses_only_caller_capture_return_option() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm.bytecode = vec![Instructions::Push(Value::Int32(42)), Instructions::Stop];
    vm.max_ticks = 100;
    let result = vm
      .run_internal(Some(RunOptions {
        capture_return: true,
        security_config: SecurityConfig {
          max_ticks: 0,
          ..Default::default()
        },
        ..Default::default()
      }))
      .unwrap();
    let payload: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(payload["result"]["value"], 42);
    assert_eq!(
      vm.last_run_options
        .as_ref()
        .unwrap()
        .security_config
        .max_ticks,
      100
    );
  }
  #[test]
  fn typed_execution_matches_json_execution_and_retained_state() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm.bytecode = vec![Instructions::Push(Value::Int32(42)), Instructions::Stop];
    vm.provide_internal(SmolStr::new("answer"), serde_json::json!(42))
      .unwrap();
    let bytecode_json = serde_json::to_string(&vm.bytecode).unwrap();
    let typed_result = vm
      .run_internal(Some(RunOptions {
        capture_return: true,
        ..Default::default()
      }))
      .unwrap();
    let typed_options = vm.last_run_options.clone().unwrap();
    let mut json_options = Some(RunOptions {
      entry: None,
      args: Vec::new(),
      capture_return: true,
      imports: vm._imports.clone(),
      halt_flag: vm.should_halt.clone(),
      security_config: SecurityConfig {
        max_io: vm.max_io,
        max_import: vm.max_import,
        max_alloc: vm.max_alloc,
        max_call: vm.max_call,
        max_jump: vm.max_jump,
        max_ticks: vm.max_ticks,
        max_stack_size: vm.max_stack_size,
        allowed_imports: vm.allowed_imports.clone(),
        unsafe_mode: vm.unsafe_mode,
        time_budget: vm.time_budget,
      },
      symbol_table: None,
      vars: None,
    });
    let json_result = crate::vm::run::run(&bytecode_json, &mut json_options).unwrap();
    assert_eq!(typed_result, json_result);
    let json_options = json_options.unwrap();
    assert_eq!(typed_options.entry, json_options.entry);
    assert_eq!(typed_options.args, json_options.args);
    assert_eq!(typed_options.capture_return, json_options.capture_return);
    assert_eq!(typed_options.imports, json_options.imports);
    assert_eq!(typed_options.symbol_table, json_options.symbol_table);
    assert_eq!(typed_options.vars, json_options.vars);
    assert_eq!(
      typed_options.security_config.max_ticks,
      json_options.security_config.max_ticks
    );
  }
  #[test]
  fn run_internal_emits_start_and_finish_with_event_data() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm.bytecode = vec![Instructions::Push(crate::types::value::Value::Float64(
      42.0,
    ))];
    let events = Arc::new(Mutex::new(Vec::new()));
    let starts = events.clone();
    vm.on_internal(VmEvent::Start, move |data| {
      starts
        .lock()
        .unwrap()
        .push((format!("{:?}", data.event), data.payload.clone()));
    })
    .unwrap();
    let finishes = events.clone();
    vm.on_internal(VmEvent::Finish, move |data| {
      finishes
        .lock()
        .unwrap()
        .push((format!("{:?}", data.event), data.payload.clone()));
    })
    .unwrap();
    vm.run_internal(None).unwrap();
    assert_eq!(
      *events.lock().unwrap(),
      vec![
        (
          "Start".to_string(),
          serde_json::json!({ "operation": "run" })
        ),
        (
          "Finish".to_string(),
          serde_json::json!({ "operation": "run" })
        ),
      ]
    );
  }
  #[test]
  fn failed_run_does_not_emit_finish() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm.bytecode = vec![Instructions::Add(
      crate::types::primitive_types::PrimitiveTypes::Int,
    )];
    let finished = Arc::new(AtomicBool::new(false));
    let flag = finished.clone();
    vm.on_internal(VmEvent::Finish, move |_| {
      flag.store(true, Ordering::SeqCst);
    })
    .unwrap();
    assert!(vm.run_internal(None).is_err());
    assert!(!finished.load(Ordering::SeqCst));
  }
  #[test]
  fn var_exported_internal_runs_loaded_program_lazily() {
    let mut vm = make_vm(vec![Capability::Observe, Capability::Control]);
    vm.nightly = true;
    vm.load_internal(r#"[["val","x"],["push",5],["set","x"],["export","x"]]"#.to_string())
      .unwrap();
    let result = vm.var_exported_internal("x".to_string()).unwrap();
    let payload: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(payload["defined"], true);
    assert_eq!(payload["value"], 5);
  }
  #[test]
  fn load_internal_invalidates_exported_variable_runtime_state() {
    let mut vm = make_vm(vec![Capability::Observe, Capability::Control]);
    vm.nightly = true;
    vm.load_internal(r#"[["val","x"],["push",5],["set","x"],["export","x"]]"#.to_string())
      .unwrap();
    vm.run_internal(None).unwrap();
    vm.load_internal(r#"[["val","x"],["push",9],["set","x"],["export","x"]]"#.to_string())
      .unwrap();
    let result = vm.var_exported_internal("x".to_string()).unwrap();
    let payload: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(payload["defined"], true);
    assert_eq!(payload["value"], 9);
  }
  #[test]
  fn load_internal_preserves_json_bytecode_metadata_and_resets_runtime_state() {
    let mut vm = make_vm(vec![Capability::Control]);
    vm.nightly = true;
    vm.last_run_options = Some(RunOptions::default());
    vm.load_internal(
      r#"[["jump",4],["func","sum",0,2,3],["return"],["stop"],["export","sum"]]"#.to_string(),
    )
    .unwrap();
    assert_eq!(vm.bytecode.len(), 5);
    assert!(vm.functions.contains_key("sum"));
    assert!(vm.exported.contains("sum"));
    assert!(vm.last_run_options.is_none());
  }
  #[test]
  fn load_internal_preserves_malformed_json_error_prefix() {
    let mut vm = make_vm(vec![Capability::Control]);
    let error = vm
      .load_internal(r#"[["push", 1]"#.to_string())
      .expect_err("expected malformed JSON to fail");
    assert!(error.to_string().contains("Failed to parse JSON:"));
  }
  #[test]
  fn load_internal_rejects_malformed_nightly_source_before_json_parsing() {
    let mut vm = make_vm(vec![Capability::Control]);
    let error = vm
      .load_internal(r#"[["push", 1], ["import""#.to_string())
      .expect_err("expected nightly opcode rejection");
    assert!(matches!(error, VMError::FeatureRestricted { ip: 0, .. }));
  }
  #[test]
  fn load_internal_preserves_nightly_instruction_index() {
    let mut vm = make_vm(vec![Capability::Control]);
    let error = vm
      .load_internal(r#"[["push", 1], ["import", "math"]]"#.to_string())
      .expect_err("expected nightly opcode rejection");
    assert!(matches!(error, VMError::FeatureRestricted { ip: 1, .. }));
  }
  #[test]
  fn bench_succeeds_with_debug_capability() {
    let vm = make_vm(vec![Capability::Debug]);
    assert!(vm.bench("debug-bench").is_ok());
  }
  #[test]
  fn bench_fails_without_debug_capability() {
    let vm = make_vm(vec![Capability::Observe]);
    assert!(vm.bench("no-debug-bench").is_err());
  }
  #[cfg(not(target_arch = "wasm32"))]
  #[test]
  fn paniclog_access_requires_debug_capability() {
    let vm = make_vm(vec![Capability::Observe]);
    assert!(vm.list_paniclog_internal().is_err());
    assert!(vm.clear_paniclog_internal().is_err());
  }
  #[cfg(not(target_arch = "wasm32"))]
  #[test]
  fn paniclog_can_be_exported_and_cleared_with_debug_capability() {
    let _guard = paniclog::TEST_SERIAL_LOCK
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    let vm = make_vm(vec![Capability::Debug]);
    vm.clear_paniclog_internal().unwrap();
    assert_eq!(vm.list_paniclog_internal().unwrap(), "[]");
  }
  #[cfg(not(target_arch = "wasm32"))]
  #[test]
  fn paniclog_storage_failure_is_readable() {
    let vm = make_vm(vec![Capability::Debug]);
    let error = vm
      .list_paniclog_with(|| Err(std::io::Error::other("storage unavailable")))
      .expect_err("expected a storage error");
    let message = error.to_string();
    assert!(message.contains("Paniclog unavailable"));
    assert!(!message.contains(r#"{"status":"error""#));
  }
  #[test]
  fn optimize_bytecode_internal_succeeds_with_control_capability() {
    let mut vm = make_vm(vec![Capability::Control]);
    let bytecode = serde_json::json!([["stop"]]);
    assert!(vm.optimize_bytecode_internal(bytecode).is_ok());
  }
  #[test]
  fn typed_optimizer_serializes_identically_to_string_boundary() {
    let bytecode = serde_json::json!([["push", 1], ["push", 2], ["add", "int"], ["stop"]]);
    let mut typed_vm = make_vm(vec![Capability::Control]);
    let typed = typed_vm.optimize_bytecode_typed(bytecode.clone()).unwrap();
    let mut string_vm = make_vm(vec![Capability::Control]);
    let string = string_vm.optimize_bytecode_internal(bytecode).unwrap();
    assert_eq!(serde_json::to_string(&typed).unwrap(), string);
  }
  #[test]
  fn optimize_bytecode_internal_fails_without_control_capability() {
    let mut vm = make_vm(vec![Capability::Observe]);
    let bytecode = serde_json::json!([["noop"]]);
    assert!(vm.optimize_bytecode_internal(bytecode).is_err());
  }
  #[test]
  fn optimize_bytecode_internal_denied_does_not_change_mode_or_state() {
    use crate::modules::vmerror::config::{get_thread_or_global_config, set_thread_error_config};
    let mut vm = make_vm(vec![Capability::Observe]);
    vm.backtrace = true;
    vm.explain = true;
    vm.hint = false;
    set_thread_error_config(false, false, true, true);
    let before = get_thread_or_global_config();
    let result = vm.optimize_bytecode_internal(serde_json::json!([["noop"]]));
    let after = get_thread_or_global_config();
    assert!(result.is_err());
    assert_eq!(vm.state, VmState::Idle);
    assert_eq!(before.backtrace, after.backtrace);
    assert_eq!(before.explain, after.explain);
    assert_eq!(before.hint, after.hint);
  }
  #[test]
  fn compile_internal_catches_panicking_listener_and_restores_state() {
    use crate::types::{
      compile_config::CompileConfig, file_type::FileType, target_arch::TargetArch,
    };
    #[cfg(not(target_arch = "wasm32"))]
    let _guard = paniclog::TEST_SERIAL_LOCK
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut vm = make_vm(vec![Capability::Control]);
    vm.bytecode = vec![Instructions::Push(crate::types::value::Value::Float64(
      42.0,
    ))];
    vm.on_internal(VmEvent::Tick, |data| {
      if data.payload.to_string().contains("compile_start") {
        panic!("Intentional panic in listener");
      }
    })
    .unwrap();
    let config = CompileConfig {
      target_arch: TargetArch::AArch64,
      path: "/tmp/test_output",
      file_type: FileType::Assembly,
    };
    let result = vm.compile_internal(config);
    assert!(result.is_err());
    assert_eq!(vm.state, VmState::Idle);
    if let Err(VMError::SystemError(msg)) = result {
      assert!(msg.contains("panicked"));
    } else {
      panic!("Expected SystemError with panic message");
    }
  }
  #[cfg(not(target_arch = "wasm32"))]
  #[test]
  fn compile_listener_panic_is_recorded_without_its_payload() {
    use crate::types::{
      compile_config::CompileConfig, file_type::FileType, target_arch::TargetArch,
    };
    let _guard = paniclog::TEST_SERIAL_LOCK
      .lock()
      .unwrap_or_else(|poisoned| poisoned.into_inner());
    let mut vm = make_vm(vec![Capability::Control, Capability::Debug]);
    vm.clear_paniclog_internal().unwrap();
    vm.bytecode = vec![Instructions::Push(Value::Float64(42.0))];
    vm.on_internal(VmEvent::Tick, |data| {
      if data.payload.to_string().contains("compile_start") {
        panic!("token=very-secret-value");
      }
    })
    .unwrap();
    let result = vm.compile_internal(CompileConfig {
      target_arch: TargetArch::AArch64,
      path: "/tmp/test_output",
      file_type: FileType::Assembly,
    });
    assert!(result.is_err());
    let records = vm.list_paniclog_internal().unwrap();
    assert!(records.contains("listener_panic"));
    assert!(records.contains("compile_start"));
    assert!(!records.contains("very-secret-value"));
    vm.clear_paniclog_internal().unwrap();
  }
}
