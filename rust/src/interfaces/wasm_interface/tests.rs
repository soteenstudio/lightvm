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
use crate::types::capability::Capability;
use crate::types::security_config::SecurityConfig;
use crate::types::vmconfig::VmWasmConfig;
fn vm_with_control_capability() -> WasmLightVM {
  let mut inner = LightVM::new_node(SecurityConfig::default(), false, false, false, true, true);
  inner.caps.insert(Capability::Control);
  WasmLightVM { inner }
}
#[test]
fn test_config_parsing() {
  let json_data = serde_json::json!({
      "caps": [0, 2],
      "runtimeConfig": { "nightly": true },
      "errorOptions": { "hint": true, "diagnosticLinks": false }
  });
  let config: VmWasmConfig = serde_json::from_value(json_data).unwrap();
  assert_eq!(config.caps, vec![0, 2]);
  assert_eq!(
    config.error_options.as_ref().unwrap().diagnostic_links,
    Some(false)
  );
  #[cfg(target_arch = "wasm32")]
  {
    let mut vm = WasmLightVM::new(serde_wasm_bindgen::to_value(&config).unwrap()).unwrap();
    vm.with_nightly(true);
    assert_eq!(vm.inner.nightly, true);
    vm.with_hint(false);
    assert_eq!(vm.inner.hint, false);
  }
  assert_eq!(config.runtime_config.unwrap().nightly, Some(true));
}
#[test]
fn diagnostic_links_can_be_updated() {
  let mut vm = vm_with_control_capability();
  vm.with_diagnostic_links(false);
  assert!(!vm.inner.diagnostic_links);
}
#[test]
fn start_and_finish_event_names_are_supported() {
  assert_eq!(parse_event("start"), Some(VmEvent::Start));
  assert_eq!(parse_event("finish"), Some(VmEvent::Finish));
}
#[test]
fn exported_enum_values_match_the_shared_constants() {
  assert_eq!(enums::Capability::Control as u32, 0);
  assert_eq!(enums::Capability::Observe as u32, 1);
  assert_eq!(enums::Capability::Debug as u32, 2);
  assert_eq!(enums::Capability::Unsafe as u32, 3);
  assert_eq!(enums::VMEvent::Tick as u32, 0);
  assert_eq!(enums::VMEvent::Halt as u32, 1);
  assert_eq!(enums::VMEvent::Panic as u32, 2);
  assert_eq!(enums::VMEvent::Start as u32, 3);
  assert_eq!(enums::VMEvent::Finish as u32, 4);
  assert_eq!(enums::TimeBudget::Cheap as u32, 0);
  assert_eq!(enums::TimeBudget::Normal as u32, 1);
  assert_eq!(enums::TimeBudget::Expensive as u32, 2);
}
#[test]
fn numeric_event_codes_are_supported() {
  assert_eq!(parse_event_code(0), Some(VmEvent::Tick));
  assert_eq!(parse_event_code(1), Some(VmEvent::Halt));
  assert_eq!(parse_event_code(2), Some(VmEvent::Panic));
  assert_eq!(parse_event_code(3), Some(VmEvent::Start));
  assert_eq!(parse_event_code(4), Some(VmEvent::Finish));
  assert_eq!(parse_event_code(5), None);
}
#[test]
fn invalid_numeric_event_codes_are_rejected() {
  assert!(is_valid_event_code(0.0));
  assert!(is_valid_event_code(4.0));
  assert!(!is_valid_event_code(2.9));
  assert!(!is_valid_event_code(-1.0));
  assert!(!is_valid_event_code(5.0));
  assert!(!is_valid_event_code(f64::NAN));
  assert!(!is_valid_event_code(f64::INFINITY));
}
#[test]
fn tools_optimizer_typed_output_matches_string_boundary() {
  let bytecode = serde_json::json!([["stop"]]);
  let vm = vm_with_control_capability();
  let typed = vm
    .tools()
    .optimizer_vm()
    .optimize_bytecode_typed(bytecode.clone())
    .expect("expected optimized bytecode");
  let string = vm
    .tools()
    .optimizer_vm()
    .optimize_bytecode_internal(bytecode)
    .expect("expected optimized bytecode");
  assert_eq!(
    typed,
    serde_json::from_str::<serde_json::Value>(&string).unwrap()
  );
}
#[test]
fn tools_optimizer_normal_budget_optimizes_at_least_as_much_as_cheap() {
  let bytecode = serde_json::Value::Array(
    (0..500_000)
      .map(|_| serde_json::json!(["push", 0]))
      .collect(),
  );
  let mut cheap_vm = vm_with_control_capability();
  cheap_vm
    .set_time_budget(0)
    .expect("expected a valid cheap budget");
  let cheaply_optimized = cheap_vm
    .tools()
    .optimizer_vm()
    .optimize_bytecode_internal(bytecode.clone())
    .expect("expected cheap optimization to succeed");
  let mut normal_vm = vm_with_control_capability();
  normal_vm
    .set_time_budget(1)
    .expect("expected a valid normal budget");
  let normally_optimized = normal_vm
    .tools()
    .optimizer_vm()
    .optimize_bytecode_internal(bytecode)
    .expect("expected normal optimization to succeed");
  let cheap_len = serde_json::from_str::<Vec<serde_json::Value>>(&cheaply_optimized)
    .expect("expected cheap output to be valid bytecode")
    .len();
  let normal_len = serde_json::from_str::<Vec<serde_json::Value>>(&normally_optimized)
    .expect("expected normal output to be valid bytecode")
    .len();
  assert!(
    normal_len <= cheap_len,
    "expected normal optimization to remove at least as many instructions (normal: {normal_len}, cheap: {cheap_len})"
  );
}
