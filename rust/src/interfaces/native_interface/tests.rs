/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

#[cfg(not(target_arch = "wasm32"))]
use super::paniclog::{parse_paniclog, report_paniclog_error};
use crate::interfaces::interface::LightVM;
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::krates::paniclog::{self, SafeState};
use crate::modules::vmerror::VMError;
use crate::types::{
  capability::Capability, error_options::ErrorOptions, instructions::Instructions,
  runtime_config::RuntimeConfig, time_budget::TimeBudget, value::Value, vmconfig::VmConfig,
  vmevent::VmEvent, vmstate::VmState,
};
use serde_json::json;
use std::sync::{
  Arc, Mutex,
  atomic::{AtomicBool, Ordering},
};

#[test]
fn new_creates_vm() {
  let config = VmConfig {
    caps: vec![],
    ..Default::default()
  };
  let vm = LightVM::new(config);
  assert!(vm.bytecode.is_empty());
  assert_eq!(vm.state, VmState::Idle);
}
#[test]
fn diagnostic_links_can_be_disabled() {
  let mut vm = LightVM::new(VmConfig::default()).with_diagnostic_links(false);
  let error = vm
    .load_internal("invalid source".to_string())
    .expect_err("expected invalid source to fail");
  assert!(!error.to_string().contains("documentation:"));
}
#[test]
fn on_registers_listener() {
  let config = VmConfig {
    caps: vec![],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  vm.on(VmEvent::Tick, |_| {});
  assert_eq!(vm.listeners.get(&VmEvent::Tick).unwrap().len(), 1);
}
#[test]
fn tick_event_calls_listener() {
  let config = VmConfig {
    caps: vec![],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let called = Arc::new(AtomicBool::new(false));
  let flag = called.clone();
  vm.on(VmEvent::Tick, move |_| {
    flag.store(true, Ordering::SeqCst);
  });
  vm.emit(VmEvent::Tick, json!({"state":"start"}));
  assert!(called.load(Ordering::SeqCst));
}
#[test]
fn tick_event_sends_payload() {
  let config = VmConfig {
    caps: vec![],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let payload = Arc::new(Mutex::new(String::new()));
  let out = payload.clone();
  vm.on(VmEvent::Tick, move |data| {
    *out.lock().unwrap() = data.payload.to_string();
  });
  vm.emit(VmEvent::Tick, json!({"hello":"world"}));
  assert_eq!(*payload.lock().unwrap(), r#"{"hello":"world"}"#);
}
#[test]
fn run_delivers_start_and_finish_events() {
  let config = VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  vm.bytecode = vec![Instructions::Push(crate::types::value::Value::Float64(
    42.0,
  ))];
  let events = Arc::new(Mutex::new(Vec::new()));
  let starts = events.clone();
  vm.on(VmEvent::Start, move |data| {
    starts
      .lock()
      .unwrap()
      .push((format!("{:?}", data.event), data.payload.clone()));
  });
  let finishes = events.clone();
  vm.on(VmEvent::Finish, move |data| {
    finishes
      .lock()
      .unwrap()
      .push((format!("{:?}", data.event), data.payload.clone()));
  });
  vm.run(None);
  assert_eq!(
    *events.lock().unwrap(),
    vec![
      ("Start".to_string(), json!({ "operation": "run" })),
      ("Finish".to_string(), json!({ "operation": "run" })),
    ]
  );
}
#[test]
fn run_failure_returns_structured_error_json() {
  let config = VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let output = vm.run(None);
  let parsed: serde_json::Value =
    serde_json::from_str(&output).expect("error output must be valid JSON");
  assert_eq!(parsed["status"], "error");
  assert_eq!(parsed["code"], "LVM003");
  let message = parsed["message"].as_str().unwrap_or_default();
  assert!(message.contains("Error[LVM003]"), "{message}");
}
#[test]
fn failed_internal_calls_return_instead_of_silently_dropping() {
  let config = VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  // halt without the Unsafe capability reports the error on stderr and
  // still returns instead of swallowing it.
  vm.halt();
  // inspect without the Observe capability reports the error on stderr
  // and still returns null.
  assert!(vm.inspect().is_null());
}
#[test]
fn provide_adds_imports() {
  let config = VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  vm.provide(json!({
      "foo": 123,
      "bar": "hello"
  }));
  assert_eq!(vm._imports.len(), 2);
}
#[test]
fn inspect_returns_json() {
  let config = VmConfig {
    caps: vec![],
    ..Default::default()
  };
  let vm = LightVM::new(config);
  let info = vm.inspect();
  assert!(info.is_object());
  assert!(info.get("state").is_some());
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn paniclog_requires_debug_capability() {
  let vm = LightVM::new(VmConfig::default());
  let error = vm.paniclog().expect_err("expected a capability error");
  assert!(error.to_string().contains("Debug"));
  assert!(!error.to_string().contains(r#"{"status":"error""#));
  let error = vm
    .clear_paniclog()
    .expect_err("expected a capability error");
  assert!(error.to_string().contains("Debug"));
  assert!(!error.to_string().contains(r#"{"status":"error""#));
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn invalid_paniclog_json_returns_a_readable_error() {
  let error =
    report_paniclog_error(parse_paniclog("invalid")).expect_err("expected a decoding error");
  assert!(error.to_string().contains("Failed to parse paniclog"));
  assert!(!error.to_string().contains(r#"{"status":"error""#));
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn paniclog_storage_failure_returns_a_readable_error() {
  let error = report_paniclog_error::<serde_json::Value>(Err(VMError::SystemError(
    "Paniclog unavailable".into(),
  )))
  .expect_err("expected a storage error");
  assert!(error.to_string().contains("Paniclog unavailable"));
  assert!(!error.to_string().contains(r#"{"status":"error""#));
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn paniclog_returns_records_and_clears_them() {
  let _guard = paniclog::TEST_SERIAL_LOCK
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner());
  let vm = LightVM::new(VmConfig {
    caps: vec![Capability::Debug],
    ..Default::default()
  });
  vm.clear_paniclog().unwrap();
  paniclog::capture(
    "interface_test",
    "native",
    SafeState::new("Idle".into(), 0, 0, 0, 0),
  );
  let records = vm.paniclog().unwrap();
  assert!(records.is_array());
  assert_eq!(records.as_array().unwrap().len(), 1);
  assert_eq!(records[0]["category"], "interface_test");
  vm.clear_paniclog().unwrap();
  assert_eq!(vm.paniclog().unwrap(), serde_json::json!([]));
}
#[test]
fn tools_exists() {
  let config = VmConfig {
    caps: vec![],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let _tools = vm.tools();
}
#[test]
fn tools_capture_source_capability_state() {
  let config = VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let tools = vm.tools();
  assert!(tools.can_control);
  assert!(!tools.can_debug);
}
#[test]
fn tools_optimizer_normal_budget_optimizes_at_least_as_much_as_cheap() {
  let bytecode = serde_json::Value::Array(
    (0..500_000)
      .map(|_| serde_json::json!(["push", 0]))
      .collect(),
  );
  let mut cheap_vm = LightVM::new(VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  })
  .set_time_budget(TimeBudget::Cheap);
  let cheaply_optimized = cheap_vm.tools().optimize_bytecode(bytecode.clone());
  let mut vm = LightVM::new(VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  })
  .set_time_budget(TimeBudget::Normal);
  let normally_optimized = vm.tools().optimize_bytecode(bytecode);
  let normal_len = normally_optimized
    .as_array()
    .expect("expected an array")
    .len();
  let cheap_len = cheaply_optimized
    .as_array()
    .expect("expected an array")
    .len();
  assert!(
    normal_len <= cheap_len,
    "expected normal optimization to remove at least as many instructions (normal: {normal_len}, cheap: {cheap_len})"
  );
}
#[test]
fn tools_bench_requires_debug_capability() {
  let config = VmConfig {
    caps: vec![Capability::Observe],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let tools = vm.tools();
  assert!(tools.bench("bench").is_err());
}
#[test]
fn tools_bench_succeeds_with_debug_capability() {
  let config = VmConfig {
    caps: vec![Capability::Debug],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let tools = vm.tools();
  assert!(tools.bench("bench").is_ok());
}
#[test]
fn tools_optimizer_vm_preserves_denied_control_decision() {
  let config = VmConfig {
    caps: vec![Capability::Observe],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let tools = vm.tools();
  let mut optimizer_vm = LightVM::new(VmConfig {
    caps: if tools.can_control {
      vec![Capability::Control]
    } else {
      vec![Capability::Observe]
    },
    runtime_config: Some(RuntimeConfig {
      nightly: tools.nightly,
    }),
    error_options: Some(ErrorOptions {
      backtrace: tools.backtrace,
      explain: tools.explain,
      hint: tools.hint,
      diagnostic_links: tools.diagnostic_links,
    }),
    ..Default::default()
  });
  let result = optimizer_vm.optimize_bytecode_internal(json!([["noop"]]));
  assert!(result.is_err());
}
#[test]
fn tools_optimizer_vm_preserves_allowed_control_decision() {
  let config = VmConfig {
    caps: vec![Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  let tools = vm.tools();
  let mut optimizer_vm = LightVM::new(VmConfig {
    caps: if tools.can_control {
      vec![Capability::Control]
    } else {
      vec![Capability::Observe]
    },
    runtime_config: Some(RuntimeConfig {
      nightly: tools.nightly,
    }),
    error_options: Some(ErrorOptions {
      backtrace: tools.backtrace,
      explain: tools.explain,
      hint: tools.hint,
      diagnostic_links: tools.diagnostic_links,
    }),
    ..Default::default()
  });
  let result = optimizer_vm.optimize_bytecode_internal(json!([["stop"]]));
  assert!(result.is_ok());
}
#[test]
fn embedded_returns_defined_value() {
  let config = VmConfig {
    caps: vec![Capability::Observe, Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  vm.load_internal(r#"[["push",42],["stop"]]"#.to_string())
    .unwrap();
  let result = vm.embedded();
  assert_eq!(result["value"], 42);
  assert_eq!(result["outputs"], json!([]));
  assert_eq!(result["halted"], false);
}
#[test]
fn embedded_clears_outputs_from_prior_execution() {
  let config = VmConfig {
    caps: vec![Capability::Observe, Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  vm._outputs.push("stale output".to_string());
  vm.load_internal(r#"[["push",7],["stop"]]"#.to_string())
    .unwrap();
  let result = vm.embedded();
  assert_eq!(result["outputs"], json!([]));
}
#[test]
fn embedded_reports_missing_capability() {
  let mut vm = LightVM::new(VmConfig::default());
  let result = vm.embedded();
  assert_eq!(result["status"], "error");
  assert!(result["message"].as_str().unwrap().contains("Control"));
}
#[test]
fn embedded_reports_halted_vm() {
  let config = VmConfig {
    caps: vec![Capability::Observe, Capability::Control],
    ..Default::default()
  };
  let mut vm = LightVM::new(config);
  vm.load_internal(r#"[["jump",0]]"#.to_string()).unwrap();
  vm.should_halt.store(true, Ordering::Relaxed);
  let result = vm.embedded();
  assert_eq!(result["value"], serde_json::Value::Null);
  assert_eq!(result["halted"], true);
}
#[test]
fn time_budget_cheap_is_configured() {
  let vm = LightVM::new(VmConfig::default()).set_time_budget(TimeBudget::Cheap);
  assert_eq!(vm.time_budget, TimeBudget::Cheap);
}
#[test]
fn time_budget_normal_is_configured() {
  let vm = LightVM::new(VmConfig::default()).set_time_budget(TimeBudget::Normal);
  assert_eq!(vm.time_budget, TimeBudget::Normal);
}
#[test]
fn time_budget_expensive_is_configured() {
  let vm = LightVM::new(VmConfig::default()).set_time_budget(TimeBudget::Expensive);
  assert_eq!(vm.time_budget, TimeBudget::Expensive);
}
#[test]
fn export_creates_function_and_variable_handles_before_calls() {
  let mut vm = LightVM::new(VmConfig {
    caps: vec![Capability::Control, Capability::Observe],
    runtime_config: Some(RuntimeConfig { nightly: true }),
    ..Default::default()
  });
  vm.load(json!([
    ["jump", 7],
    ["func", "add", 2, 2, 6, "a", "b"],
    ["get", "a"],
    ["get", "b"],
    ["add", "int"],
    ["return"],
    ["stop"],
    ["export", "add"],
    ["val", "x"],
    ["push", 5],
    ["set", "x"],
    ["export", "x"],
    ["val", "unset"],
    ["export", "unset"]
  ]));
  vm.run(None);
  let add_func = vm.export("add".to_string());
  let x_var = vm.export("x".to_string());
  let unset_var = vm.export("unset".to_string());
  assert_eq!(
    add_func.call(&mut vm, vec![5.into(), 6.into()]),
    Value::Int64(11)
  );
  assert_eq!(x_var.call(&mut vm, vec![]), Value::Int64(5));
  assert_eq!(unset_var.call(&mut vm, vec![]), Value::Undefined);
}
#[test]
fn export_only_requires_shared_access() {
  let vm = LightVM::new(VmConfig::default());
  let shared_vm = &vm;
  let _handle = shared_vm.export("value".to_string());
}
