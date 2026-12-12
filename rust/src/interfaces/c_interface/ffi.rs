/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::types::{
  LIGHTVM_CAPABILITY_CONTROL, LIGHTVM_CAPABILITY_DEBUG, LIGHTVM_CAPABILITY_OBSERVE,
  LIGHTVM_CAPABILITY_UNSAFE, LIGHTVM_EVENT_FINISH, LIGHTVM_EVENT_HALT, LIGHTVM_EVENT_PANIC,
  LIGHTVM_EVENT_START, LIGHTVM_EVENT_TICK, LIGHTVM_TIME_BUDGET_CHEAP, LIGHTVM_TIME_BUDGET_DEFAULT,
  LIGHTVM_TIME_BUDGET_EXPENSIVE, LIGHTVM_TIME_BUDGET_NORMAL, LightVMConfig,
};
use crate::interfaces::interface::LightVM;
use crate::modules::vmerror::VMError;
use crate::types::{
  capability::Capability, error_options::ErrorOptions, runtime_config::RuntimeConfig,
  security_config::SecurityConfig, time_budget::TimeBudget, value::Value, vmconfig::VmConfig,
  vmevent::VmEvent,
};
use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_int};
use std::panic::{AssertUnwindSafe, catch_unwind};

thread_local! {
  static LAST_ERROR: RefCell<Option<CString>> = const { RefCell::new(None) };
}

fn set_last_error(message: String) {
  eprintln!("{}", message);
  let message = CString::new(message.replace('\0', " ")).unwrap_or_default();
  LAST_ERROR.with(|slot| *slot.borrow_mut() = Some(message));
}
/// Records the message only while the slot is empty, so a call that fails
/// because an earlier call already returned NULL keeps the original error
/// instead of overwriting it with a generic one.
pub(super) fn set_last_error_if_empty(message: String) {
  let printable = message.replace('\0', " ");
  let stored = LAST_ERROR.with(|slot| {
    let mut slot = slot.borrow_mut();
    if slot.is_some() {
      return false;
    }
    *slot = Some(CString::new(printable.clone()).unwrap_or_default());
    true
  });
  if stored {
    eprintln!("{}", printable);
  }
}
/// Returns the pointer stored in the thread-local error slot of this thread.
pub(super) fn last_error_ptr() -> *const c_char {
  LAST_ERROR.with(|slot| {
    slot
      .borrow()
      .as_ref()
      .map(|message| message.as_ptr())
      .unwrap_or(std::ptr::null())
  })
}
pub(super) fn fail<T>(error: VMError, fallback: T) -> T {
  set_last_error(error.to_string());
  fallback
}
pub(super) fn into_c_string(text: String) -> *mut c_char {
  CString::new(text.replace('\0', " "))
    .map(CString::into_raw)
    .unwrap_or(std::ptr::null_mut())
}
pub(super) fn read_c_str(ptr: *const c_char) -> Result<String, VMError> {
  if ptr.is_null() {
    return Err(VMError::SystemError("Received a null string".into()));
  }
  unsafe { CStr::from_ptr(ptr) }
    .to_str()
    .map(|text| text.to_string())
    .map_err(|error| VMError::SystemError(format!("Invalid UTF-8 input: {}", error).into()))
}
pub(super) fn read_json(ptr: *const c_char) -> Result<serde_json::Value, VMError> {
  let text = read_c_str(ptr)?;
  serde_json::from_str(&text)
    .map_err(|error| VMError::SystemError(format!("Failed to parse JSON input: {}", error).into()))
}
pub(super) fn read_args(ptr: *const c_char) -> Result<serde_json::Value, VMError> {
  if ptr.is_null() {
    return Ok(serde_json::Value::Array(Vec::new()));
  }
  let items = match read_json(ptr)? {
    serde_json::Value::Array(items) => items,
    _ => {
      return Err(VMError::SystemError(
        "Arguments must be a JSON array".into(),
      ));
    }
  };
  let json_args: Result<Vec<serde_json::Value>, VMError> = items
    .into_iter()
    .map(Value::from)
    .map(|v| serde_json::to_value(&v).map_err(|e| VMError::SystemError(e.to_string().into())))
    .collect();
  Ok(serde_json::Value::Array(json_args?))
}
pub(super) fn guard<T>(fallback: T, body: impl FnOnce() -> T) -> T {
  catch_unwind(AssertUnwindSafe(body)).unwrap_or_else(|_| {
    set_last_error("Panic caught at the C ABI boundary".to_string());
    fallback
  })
}
pub(super) fn vm_mut<'a>(vm: *mut LightVM) -> Option<&'a mut LightVM> {
  if vm.is_null() {
    set_last_error_if_empty("Received a null LightVM handle".to_string());
    return None;
  }
  Some(unsafe { &mut *vm })
}
/// Runs `body` on the VM and returns the same handle so calls can be chained,
/// like `return this` in the TS interface. A null handle stays null without
/// replacing the error that made it null.
pub(super) fn chain(
  vm: *mut LightVM,
  body: impl FnOnce(&mut LightVM) -> Result<(), VMError>,
) -> *mut LightVM {
  if vm.is_null() {
    return std::ptr::null_mut();
  }
  guard(std::ptr::null_mut(), || match body(unsafe { &mut *vm }) {
    Ok(_) => vm,
    Err(error) => fail(error, std::ptr::null_mut()),
  })
}
pub(super) fn to_capability(id: c_int) -> Result<Capability, VMError> {
  match id {
    LIGHTVM_CAPABILITY_CONTROL => Ok(Capability::Control),
    LIGHTVM_CAPABILITY_OBSERVE => Ok(Capability::Observe),
    LIGHTVM_CAPABILITY_DEBUG => Ok(Capability::Debug),
    LIGHTVM_CAPABILITY_UNSAFE => Ok(Capability::Unsafe),
    _ => Err(VMError::SystemError("Unknown capability".into())),
  }
}
pub(super) fn to_time_budget(id: c_int) -> Result<TimeBudget, VMError> {
  match id {
    LIGHTVM_TIME_BUDGET_CHEAP => Ok(TimeBudget::Cheap),
    LIGHTVM_TIME_BUDGET_NORMAL => Ok(TimeBudget::Normal),
    LIGHTVM_TIME_BUDGET_EXPENSIVE => Ok(TimeBudget::Expensive),
    _ => Err(VMError::SystemError("Unknown time budget".into())),
  }
}
pub(super) fn to_vm_event(id: c_int) -> Result<VmEvent, VMError> {
  match id {
    LIGHTVM_EVENT_TICK => Ok(VmEvent::Tick),
    LIGHTVM_EVENT_HALT => Ok(VmEvent::Halt),
    LIGHTVM_EVENT_PANIC => Ok(VmEvent::Panic),
    LIGHTVM_EVENT_START => Ok(VmEvent::Start),
    LIGHTVM_EVENT_FINISH => Ok(VmEvent::Finish),
    _ => Err(VMError::SystemError("Unknown event".into())),
  }
}
pub(super) fn to_vm_config(config: &LightVMConfig) -> Result<VmConfig, VMError> {
  let mut caps = Vec::new();
  if !config.caps.is_null() && config.caps_len > 0 {
    for id in unsafe { std::slice::from_raw_parts(config.caps, config.caps_len) } {
      caps.push(to_capability(*id)?);
    }
  }
  let security = &config.security_config;
  let mut allowed_imports = Vec::new();
  if !security.allowed_imports.is_null() && security.allowed_imports_len > 0 {
    for ptr in
      unsafe { std::slice::from_raw_parts(security.allowed_imports, security.allowed_imports_len) }
    {
      allowed_imports.push(read_c_str(*ptr)?);
    }
  }
  let mut security_config = SecurityConfig {
    max_io: security.max_io,
    max_import: security.max_import,
    max_alloc: security.max_alloc,
    max_call: security.max_call,
    max_jump: security.max_jump,
    max_ticks: security.max_ticks,
    max_stack_size: security.max_stack_size,
    allowed_imports,
    unsafe_mode: security.unsafe_mode,
    ..Default::default()
  };
  if security.time_budget != LIGHTVM_TIME_BUDGET_DEFAULT {
    security_config.time_budget = to_time_budget(security.time_budget)?;
  }
  Ok(VmConfig {
    caps,
    security_config: Some(security_config),
    runtime_config: Some(RuntimeConfig {
      nightly: config.runtime_config.nightly,
    }),
    error_options: Some(ErrorOptions {
      backtrace: config.error_options.backtrace,
      explain: config.error_options.explain,
      hint: config.error_options.hint,
      diagnostic_links: config.error_options.diagnostic_links,
    }),
  })
}
