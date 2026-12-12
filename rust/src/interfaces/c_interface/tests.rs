/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::{execution::*, export::*, ffi::read_c_str, lifecycle::*, types::*};
use crate::interfaces::interface::LightVM;
use crate::types::time_budget::TimeBudget;
use std::ffi::{CStr, CString, c_char, c_int};

fn c(text: &str) -> CString {
  CString::new(text).unwrap()
}
fn take(ptr: *mut c_char) -> String {
  assert!(!ptr.is_null());
  let text = unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string();
  lightvm_string_free(ptr);
  text
}
fn vm_with(caps: &[c_int]) -> *mut LightVM {
  let mut config = lightvm_config_default();
  config.caps = caps.as_ptr();
  config.caps_len = caps.len();
  lightvm_new(&config)
}
fn last_error() -> String {
  let ptr = lightvm_last_error();
  assert!(!ptr.is_null());
  unsafe { CStr::from_ptr(ptr) }.to_str().unwrap().to_string()
}
#[test]
fn default_config_matches_ts_defaults() {
  let config = lightvm_config_default();
  assert_eq!(config.caps_len, 1);
  assert_eq!(config.security_config.max_io, 100);
  assert_eq!(config.security_config.max_import, 3);
  assert_eq!(config.security_config.max_ticks, 1_000_000);
  assert!(config.error_options.hint);
  assert!(!config.runtime_config.nightly);
}
#[test]
fn default_compile_config_matches_rust_defaults() {
  let config = lightvm_compile_config_default();
  assert_eq!(config.target_arch, LIGHTVM_TARGET_ARCH_AARCH64);
  assert_eq!(config.file_type, LIGHTVM_FILE_TYPE_BINARY);
  assert_eq!(read_c_str(config.path).unwrap(), "./bin/lightvm");
}
#[test]
fn compile_rejects_unknown_file_type() {
  let vm = lightvm_new(std::ptr::null());
  let mut config = lightvm_compile_config_default();
  config.file_type = 99;
  assert!(lightvm_compile(vm, &config).is_null());
  lightvm_free(vm);
}
#[test]
fn new_with_null_config_uses_defaults() {
  let vm = lightvm_new(std::ptr::null());
  assert!(!vm.is_null());
  assert_eq!(unsafe { &*vm }.max_ticks, 1_000_000);
  lightvm_free(vm);
  lightvm_free(std::ptr::null_mut());
}
#[test]
fn new_rejects_unknown_capability() {
  assert!(vm_with(&[99]).is_null());
  assert!(!lightvm_last_error().is_null());
}
#[test]
fn setters_chain_and_update_limits() {
  let vm = lightvm_new(std::ptr::null());
  let chained = lightvm_set_max_io(lightvm_set_max_ticks(vm, 10), 7);
  assert_eq!(chained, vm);
  assert_eq!(unsafe { &*vm }.max_ticks, 10);
  assert_eq!(unsafe { &*vm }.max_io, 7);
  assert!(lightvm_set_time_budget(vm, 99).is_null());
  lightvm_free(vm);
}
#[test]
fn null_handle_stays_null_through_chain() {
  let vm = lightvm_set_max_io(std::ptr::null_mut(), 1);
  assert!(vm.is_null());
  assert!(lightvm_load(vm, c("[]").as_ptr()).is_null());
}
#[test]
fn load_and_run_returns_json() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_CAPABILITY_CONTROL]);
  assert_eq!(
    lightvm_load(vm, c(r#"[["push",42],["stop"]]"#).as_ptr()),
    vm
  );
  let options = LightVMRunOptions {
    capture_return: true,
  };
  let raw = take(lightvm_run(vm, &options));
  assert!(raw.contains("42"));
  lightvm_free(vm);
}
#[test]
fn export_calls_function_immediately_after_load() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_CAPABILITY_CONTROL]);
  let vm = lightvm_with_nightly(vm, true);
  let source = r#"[
      ["jump", 7],
      ["func", "add", 2, 2, 6, "a", "b"],
      ["get", "a"],
      ["get", "b"],
      ["add", "int"],
      ["return"],
      ["stop"],
      ["export", "add"]
    ]"#;
  assert_eq!(lightvm_load(vm, c(source).as_ptr()), vm);
  let add = lightvm_export(vm, c("add").as_ptr());
  assert_eq!(lightvm_export_is_function(vm, add), 1);
  let raw = take(lightvm_export_call(vm, add, c("[5, 6]").as_ptr()));
  assert!(raw.contains("11"));
  lightvm_export_free(add);
  lightvm_free(vm);
}
#[test]
fn export_is_function_rejects_null_arguments() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_CAPABILITY_CONTROL]);
  let add = lightvm_export(vm, c("add").as_ptr());
  assert_eq!(
    lightvm_export_is_function(vm, std::ptr::null()),
    LIGHTVM_ERR
  );
  let error = last_error();
  assert!(error.contains("LVM500"), "{error}");
  assert!(error.contains("export handle"), "{error}");

  assert!(lightvm_export(vm, std::ptr::null()).is_null());
  let original = last_error();
  assert!(original.contains("null string"), "{original}");
  assert_eq!(
    lightvm_export_is_function(vm, std::ptr::null()),
    LIGHTVM_ERR
  );
  assert_eq!(last_error(), original);

  assert_eq!(
    lightvm_export_is_function(std::ptr::null_mut(), add),
    LIGHTVM_ERR
  );
  lightvm_export_free(add);
  lightvm_free(vm);
}
#[test]
fn provide_variants_validate_json() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_CONTROL]);
  assert!(lightvm_provide(vm, c("name").as_ptr(), c("not json").as_ptr()).is_null());
  assert_eq!(
    lightvm_provide(vm, c("name").as_ptr(), c("\"John\"").as_ptr()),
    vm
  );
  assert_eq!(lightvm_provide_object(vm, c(r#"{"foo":1}"#).as_ptr()), vm);
  lightvm_free(vm);
}
#[test]
fn provide_object_rejects_non_object_json() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_CONTROL]);
  assert!(lightvm_provide_object(vm, c("[1, 2]").as_ptr()).is_null());
  let error = last_error();
  assert!(error.contains("JSON object"), "{error}");
  lightvm_free(vm);
}
#[test]
fn halt_reports_the_capability_error() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE]);
  lightvm_halt(vm);
  let error = last_error();
  assert!(error.contains("Unsafe"), "{error}");
  lightvm_free(vm);
}
#[test]
fn embedded_returns_null_when_execution_fails() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE]);
  assert!(lightvm_embedded(vm).is_null());
  let error = last_error();
  assert!(error.contains("Control"), "{error}");
  lightvm_free(vm);
}
#[test]
fn set_time_budget_default_keeps_the_current_budget() {
  let vm = lightvm_new(std::ptr::null());
  assert_eq!(
    lightvm_set_time_budget(vm, LIGHTVM_TIME_BUDGET_DEFAULT),
    vm,
    "DEFAULT must be accepted by the chainable setter"
  );
  assert_eq!(lightvm_set_time_budget(vm, LIGHTVM_TIME_BUDGET_NORMAL), vm);
  assert_eq!(lightvm_set_time_budget(vm, LIGHTVM_TIME_BUDGET_DEFAULT), vm);
  assert_eq!(unsafe { &*vm }.time_budget, TimeBudget::Normal);
  lightvm_free(vm);
}
#[test]
fn follow_up_failure_keeps_the_original_error() {
  assert!(lightvm_run(std::ptr::null_mut(), std::ptr::null()).is_null());
  let original = last_error();
  assert!(original.contains("null LightVM handle"), "{original}");
  assert!(lightvm_inspect(std::ptr::null_mut()).is_null());
  assert_eq!(last_error(), original);
}
#[test]
fn failed_run_reports_idle_state_through_inspect() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_CAPABILITY_CONTROL]);
  assert_eq!(
    lightvm_load(vm, c(r#"[["add","int"],["stop"]]"#).as_ptr()),
    vm
  );
  assert!(lightvm_run(vm, std::ptr::null()).is_null());
  let inspected = take(lightvm_inspect(vm));
  assert!(inspected.contains(r#""state":"Idle""#), "{inspected}");
  lightvm_free(vm);
}
#[test]
fn paniclog_requires_debug_capability() {
  let vm = vm_with(&[LIGHTVM_CAPABILITY_OBSERVE]);
  assert!(lightvm_paniclog(vm).is_null());
  assert_eq!(lightvm_clear_paniclog(vm), LIGHTVM_ERR);
  lightvm_free(vm);
}
