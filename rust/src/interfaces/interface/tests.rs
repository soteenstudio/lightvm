/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::*;
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::krates::paniclog;
use crate::modules::vmerror::VMError;
use crate::types::security_config::SecurityConfig;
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
fn failed_run_restores_idle_state() {
  let mut vm = make_vm(vec![Capability::Control]);
  vm.bytecode = vec![Instructions::Add(
    crate::types::primitive_types::PrimitiveTypes::Int,
  )];
  assert!(vm.run_internal(None).is_err());
  assert_eq!(vm.state, VmState::Idle);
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
  use crate::types::{compile_config::CompileConfig, file_type::FileType, target_arch::TargetArch};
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
  use crate::types::{compile_config::CompileConfig, file_type::FileType, target_arch::TargetArch};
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
