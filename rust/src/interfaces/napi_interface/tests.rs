/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::NodeLightVM;
#[cfg(not(target_arch = "wasm32"))]
use super::helpers::parse_paniclog;
use super::helpers::system_error;
use crate::interfaces::interface::LightVM;
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::krates::paniclog::{self, SafeState};
use crate::types::js::js_error_options::JSErrorOptions;
use crate::types::time_budget::TimeBudget;
use crate::types::vmconfig::VmNapiConfig;

#[test]
fn unknown_capability_uses_vm_error_display() {
  let config = VmNapiConfig {
    caps_raw: vec![99],
    ..Default::default()
  };
  let error = NodeLightVM::napi_new(config)
    .err()
    .expect("expected an error");
  assert_eq!(
    error.reason,
    system_error("Unknown capability: 99").to_string()
  );
}
#[test]
fn invalid_time_budget_uses_vm_error_display() {
  let mut vm = NodeLightVM::napi_new(VmNapiConfig::default()).expect("expected a VM");
  let error = vm.set_time_budget(99).expect_err("expected an error");
  assert_eq!(
    error.reason,
    system_error("Unknown time budget: 99").to_string()
  );
}
#[test]
fn optimizer_normal_budget_optimizes_at_least_as_much_as_cheap() {
  let bytecode = serde_json::Value::Array(
    (0..500_000)
      .map(|_| serde_json::json!(["push", 0]))
      .collect(),
  );
  let mut cheap_vm = NodeLightVM::napi_new(VmNapiConfig {
    caps_raw: vec![0],
    ..Default::default()
  })
  .expect("expected a VM");
  cheap_vm
    .set_time_budget(0)
    .expect("expected a valid budget");
  let cheaply_optimized = cheap_vm
    .napi_optimize_bytecode(
      bytecode.clone(),
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
    )
    .expect("expected optimized bytecode");
  let mut vm = NodeLightVM::napi_new(VmNapiConfig {
    caps_raw: vec![0],
    ..Default::default()
  })
  .expect("expected a VM");
  vm.set_time_budget(1).expect("expected a valid budget");
  let normally_optimized = vm
    .napi_optimize_bytecode(
      bytecode, None, None, None, None, None, None, None, None, None, None, None, None, None,
    )
    .expect("expected optimized bytecode");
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
fn optimizer_binding_returns_typed_json_value() {
  let bytecode = serde_json::json!([["stop"]]);
  let vm = NodeLightVM::napi_new(VmNapiConfig {
    caps_raw: vec![0],
    ..Default::default()
  })
  .expect("expected a VM");
  let optimized = vm
    .napi_optimize_bytecode(
      bytecode.clone(),
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
      None,
    )
    .expect("expected optimized bytecode");
  let mut expected_vm = NodeLightVM::napi_new(VmNapiConfig {
    caps_raw: vec![0],
    ..Default::default()
  })
  .expect("expected a VM");
  let expected = expected_vm
    .inner
    .borrow_mut()
    .optimize_bytecode_internal(bytecode)
    .expect("expected optimized bytecode");
  assert_eq!(
    optimized,
    serde_json::from_str::<serde_json::Value>(&expected).unwrap()
  );
}
#[test]
fn invalid_compile_options_use_vm_error_display() {
  let vm = NodeLightVM::napi_new(VmNapiConfig::default()).expect("expected a VM");
  let arch_error = vm
    .compile(99, 0, "output".to_string())
    .expect_err("expected an architecture error");
  assert_eq!(
    arch_error.reason,
    system_error("Unknown target architecture: 99").to_string()
  );
  let file_type_error = vm
    .compile(0, 99, "output".to_string())
    .expect_err("expected a file type error");
  assert_eq!(
    file_type_error.reason,
    system_error("Unknown file type: 99").to_string()
  );
}
#[test]
fn invalid_ltc_uses_vm_error_display() {
  let bytecode = serde_json::json!([["totally_bogus_opcode", 1, 2]]);
  let expected = LightVM::stringify_ltc_internal(bytecode.clone())
    .expect_err("expected a VM error")
    .to_string();
  let error = NodeLightVM::napi_stringify_ltc(bytecode).expect_err("expected an N-API error");
  assert_eq!(error.reason, expected);
}
#[test]
fn valid_calls_keep_existing_return_values() {
  let mut vm = NodeLightVM::napi_new(VmNapiConfig::default()).expect("expected a VM");
  vm.set_time_budget(1).expect("expected a valid budget");
  assert_eq!(vm.inner.borrow().time_budget, TimeBudget::Normal);
  assert_eq!(vm.inner.borrow().max_ticks, 1_000_000);
  assert_eq!(
    NodeLightVM::napi_parse_ltc("stop;".to_string()).expect("expected valid LTC"),
    r#"[["stop"]]"#
  );
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn paniclog_requires_debug_capability() {
  let vm = NodeLightVM::napi_new(VmNapiConfig::default()).expect("expected a VM");
  let error = vm.paniclog().expect_err("expected a capability error");
  assert!(error.reason.contains("Debug"));
  let error = vm
    .clear_paniclog()
    .expect_err("expected a capability error");
  assert!(error.reason.contains("Debug"));
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn malformed_paniclog_json_returns_napi_error() {
  let error = parse_paniclog("invalid").expect_err("expected a decoding error");
  assert!(error.reason.contains("Failed to parse paniclog"));
}
#[cfg(not(target_arch = "wasm32"))]
#[test]
fn paniclog_returns_records_and_clears_them() {
  let _guard = paniclog::TEST_SERIAL_LOCK
    .lock()
    .unwrap_or_else(|poisoned| poisoned.into_inner());
  let vm = NodeLightVM::napi_new(VmNapiConfig {
    caps_raw: vec![2],
    ..Default::default()
  })
  .expect("expected a VM");
  vm.clear_paniclog().unwrap();
  paniclog::capture(
    "interface_test",
    "node",
    SafeState::new("Idle".into(), 0, 0, 0, 0),
  );
  let records = vm.paniclog().unwrap();
  assert!(records.is_array());
  assert_eq!(records.as_array().unwrap().len(), 1);
  assert_eq!(records[0]["context"], "node");
  vm.clear_paniclog().unwrap();
  assert_eq!(vm.paniclog().unwrap(), serde_json::json!([]));
}
#[test]
fn diagnostic_links_can_be_configured_and_updated() {
  let mut vm = NodeLightVM::napi_new(VmNapiConfig {
    error_options: Some(JSErrorOptions {
      diagnostic_links: Some(false),
      ..Default::default()
    }),
    ..Default::default()
  })
  .expect("expected a VM");
  assert!(!vm.inner.borrow().diagnostic_links);
  vm.with_diagnostic_links(true)
    .expect("expected the setting to update");
  assert!(vm.inner.borrow().diagnostic_links);
  vm.with_diagnostic_links(false)
    .expect("expected the setting to update");
  assert!(!vm.inner.borrow().diagnostic_links);
}
