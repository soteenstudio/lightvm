/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::ExportedHandle;
use super::LightVMTools;
#[cfg(not(target_arch = "wasm32"))]
use super::paniclog::{parse_paniclog, report_paniclog_error};
use crate::interfaces::interface::{LightVM, VmEventData};
use crate::modules::vmerror::VMError;
use crate::traits::{json_value_trait::IntoJsonValue, vmevent_trait::IntoVmEvent};
#[cfg(not(feature = "wasm"))]
use crate::types::info_vm::InfoVM;
use crate::types::{
  capability::Capability,
  compile_config::CompileConfig,
  error_options::ErrorOptions,
  file_type::FileType,
  runtime_config::RuntimeConfig,
  security_config::SecurityConfig,
  time_budget::TimeBudget,
  value::{RunOptions, Value},
  vmconfig::VmConfig,
  vmstate::VmState,
};
use ahash::AHashMap;
use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

#[cfg(not(feature = "node"))]
impl LightVM {
  pub fn new<C: Into<VmConfig>>(config: C) -> Self {
    let config: VmConfig = config.into();
    let runtime_config: RuntimeConfig = config.runtime_config.unwrap_or_default();
    let error_options: ErrorOptions = config.error_options.unwrap_or_default();
    let security_config: SecurityConfig = config.security_config.unwrap_or_default();
    let mut caps_set = HashSet::new();
    if config.caps.is_empty() {
      caps_set.insert(Capability::Observe);
    } else {
      for c in config.caps {
        caps_set.insert(c);
      }
    }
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
      nightly: runtime_config.nightly,
      backtrace: error_options.backtrace,
      explain: error_options.explain,
      hint: error_options.hint,
      diagnostic_links: error_options.diagnostic_links,
    }
  }
  pub fn set_max_io(mut self, value: usize) -> Self {
    self.max_io = value;
    self
  }
  pub fn set_max_import(mut self, value: usize) -> Self {
    self.max_import = value;
    self
  }
  pub fn set_max_alloc(mut self, value: usize) -> Self {
    self.max_alloc = value;
    self
  }
  pub fn set_max_call(mut self, value: usize) -> Self {
    self.max_call = value;
    self
  }
  pub fn set_max_jump(mut self, value: usize) -> Self {
    self.max_jump = value;
    self
  }
  pub fn set_max_ticks(mut self, value: u64) -> Self {
    self.max_ticks = value;
    self
  }
  pub fn set_max_stack_size(mut self, value: usize) -> Self {
    self.max_stack_size = value;
    self
  }
  pub fn set_allowed_imports(mut self, value: Vec<String>) -> Self {
    self.allowed_imports = value;
    self
  }
  pub fn set_time_budget(mut self, value: TimeBudget) -> Self {
    self.time_budget = value;
    self
  }
  pub fn with_unsafe_mode(mut self, enabled: bool) -> Self {
    self.unsafe_mode = enabled;
    self
  }
  pub fn with_nightly(mut self, enabled: bool) -> Self {
    self.nightly = enabled;
    self
  }
  pub fn with_backtrace(mut self, enabled: bool) -> Self {
    self.backtrace = enabled;
    self
  }
  pub fn with_explain(mut self, enabled: bool) -> Self {
    self.explain = enabled;
    self
  }
  pub fn with_hint(mut self, enabled: bool) -> Self {
    self.hint = enabled;
    self
  }
  pub fn with_diagnostic_links(mut self, enabled: bool) -> Self {
    self.diagnostic_links = enabled;
    self
  }
  #[cfg(not(feature = "wasm"))]
  pub fn info(&mut self) -> InfoVM {
    self.info_internal()
  }
  /// Function used to load bytecode before execution
  pub fn load<T: IntoJsonValue>(&mut self, source: T) -> &mut Self {
    let source_value = source.into_json_value().unwrap_or_else(|err| {
      let vm_err = VMError::SystemError(format!("Failed to process load input: {}", err).into());
      eprintln!("{}", vm_err);
      std::process::exit(1);
    });
    let payload = if source_value.is_string() {
      source_value.as_str().unwrap_or("").to_string()
    } else {
      source_value.to_string()
    };
    if let Err(err) = self.load_internal(payload) {
      eprintln!("{}", err);
      std::process::exit(1);
    }
    self
  }
  /// Function to start bytecode execution.
  ///
  /// # Examples
  /// ```rust,ignore
  /// let raw = r#"[
  ///   ["push", 5],
  ///   ["val", "x"],
  ///   ["set", "x"]
  /// ]"#;
  /// vm.load(vm.tools().optimize_bytecode(raw).clone())
  ///   .run(None);
  /// ```
  pub fn run(&mut self, options: Option<RunOptions>) -> String {
    match self.run_internal(options) {
      Ok(val) => val,
      Err(err) => {
        println!("{}", err);
        serde_json::json!({
          "status": "error",
          "code": err.error_code(),
          "message": err.to_string(),
        })
        .to_string()
      }
    }
  }
  pub fn compile(&mut self, config: CompileConfig) -> String {
    let output_path = if matches!(config.file_type, FileType::Assembly) {
      if config.path.ends_with(".s") {
        config.path.to_string()
      } else {
        format!("{}.s", config.path)
      }
    } else {
      config.path.to_string()
    };
    match self.compile_internal(config) {
      Ok(_) => output_path,
      Err(e) => {
        eprintln!("{}", e);
        std::process::exit(1);
      }
    }
  }
  /// Function to export functions in the VM out.
  ///
  /// # Examples
  /// ```rust,ignore
  /// let add = vm.export("add".to_string());
  /// let args = vec![5.into(), 6.into()];
  /// let result = add.call(&mut vm, args);
  /// println!("Result from VM: {}", result);
  /// ```
  pub fn export(&self, name: String) -> ExportedHandle {
    ExportedHandle {
      is_function: self.functions.contains_key(name.as_str()),
      name,
    }
  }
  /// Function to inject data/variables into the VM.
  ///
  /// # Examples
  /// ```rust,ignore
  /// vm.provide(serde_json::json!({
  ///   "name": "John Doe",
  ///   "force": 2021
  /// }));
  /// let raw = r#"[
  ///   ["get", "name"],
  ///   ["println"],
  ///   ["get", "force"],
  ///   ["println"]
  /// ]"#;
  /// ```
  pub fn provide(&mut self, data: serde_json::Value) -> &mut Self {
    if let serde_json::Value::Object(map) = data {
      for (name, val) in map {
        if let Err(e) = self.provide_internal(name.into(), val) {
          eprintln!("{}", e);
          std::process::exit(1);
        }
      }
    }
    self
  }
  /// Function to force/manually stop VM.
  ///
  /// # Examples
  /// ```rust,ignore
  /// vm.halt();
  /// vm.run(None); // starts, but stops before executing any bytecode
  /// println!("The VM has been terminated.");
  /// ```
  pub fn halt(&mut self) {
    if let Err(error) = self.halt_internal() {
      eprintln!("{}", error);
    }
  }
  pub fn on<E, F>(&mut self, event: E, callback: F) -> &mut Self
  where
    E: IntoVmEvent,
    F: Fn(&VmEventData) + Send + Sync + 'static,
  {
    let vm_event = event.to_vm_event();
    if let Err(error) = self.on_internal(vm_event, callback) {
      eprintln!("{}", error);
    }
    self
  }
  /// Function to view state, number of instructions, and capability.
  ///
  /// # Examples
  /// ```rust,ignore
  /// let report = vm.inspect();
  /// println!("{}", serde_json::to_string_pretty(&report).unwrap());
  /// ```
  pub fn inspect(&self) -> serde_json::Value {
    match self.inspect_internal() {
      Ok(json_str) => serde_json::from_str(&json_str).unwrap_or(serde_json::Value::Null),
      Err(error) => {
        eprintln!("{}", error);
        serde_json::Value::Null
      }
    }
  }
  /// Returns the persisted paniclog records.
  ///
  /// # Examples
  /// ```rust,ignore
  /// let vm = LightVM::new(VmConfig {
  ///   caps: vec![Capability::Debug],
  ///   ..Default::default()
  /// });
  /// let records = vm.paniclog()?;
  /// ```
  #[cfg(not(target_arch = "wasm32"))]
  pub fn paniclog(&self) -> Result<serde_json::Value, VMError> {
    report_paniclog_error(
      self
        .list_paniclog_internal()
        .and_then(|records| parse_paniclog(&records)),
    )
  }
  /// Clears all persisted paniclog records.
  ///
  /// # Examples
  /// ```rust,ignore
  /// let vm = LightVM::new(VmConfig {
  ///   caps: vec![Capability::Debug],
  ///   ..Default::default()
  /// });
  /// vm.clear_paniclog()?;
  /// ```
  #[cfg(not(target_arch = "wasm32"))]
  pub fn clear_paniclog(&self) -> Result<(), VMError> {
    report_paniclog_error(self.clear_paniclog_internal())
  }
  pub fn embedded(&mut self) -> serde_json::Value {
    let error_response = |error: VMError| {
      serde_json::json!({
        "status": "error",
        "code": error.error_code(),
        "message": error.to_string()
      })
    };
    if let Err(error) = self.clear_outputs_internal() {
      return error_response(error);
    }
    let raw_result = match self.run_internal(Some(RunOptions {
      capture_return: true,
      ..Default::default()
    })) {
      Ok(result) => result,
      Err(run_error) => return error_response(run_error),
    };
    let outputs = match self.get_outputs_internal() {
      Ok(outputs) => outputs,
      Err(output_error) => return error_response(output_error),
    };
    let result: serde_json::Value = match serde_json::from_str(&raw_result) {
      Ok(result) => result,
      Err(parse_error) => {
        return error_response(VMError::SystemError(parse_error.to_string().into()));
      }
    };
    let value = result
      .get("result")
      .filter(|result| result.get("defined").and_then(|defined| defined.as_bool()) == Some(true))
      .and_then(|result| result.get("value"))
      .cloned()
      .unwrap_or(serde_json::Value::Null);
    serde_json::json!({
      "value": value,
      "outputs": outputs,
      "halted": self.should_halt.load(std::sync::atomic::Ordering::Relaxed)
    })
  }
  /// Functions used to call utilities
  pub fn tools(&mut self) -> LightVMTools {
    LightVMTools {
      nightly: self.nightly,
      backtrace: self.backtrace,
      explain: self.explain,
      hint: self.hint,
      diagnostic_links: self.diagnostic_links,
      time_budget: self.time_budget,
      can_control: self.caps.contains(&Capability::Control),
      can_debug: self.caps.contains(&Capability::Debug),
    }
  }
}
