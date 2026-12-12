/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::ffi::{chain, fail, guard, last_error_ptr, read_json, to_time_budget, to_vm_config};
use super::types::{
  LIGHTVM_CAPABILITY_OBSERVE, LIGHTVM_TIME_BUDGET_DEFAULT, LightVMConfig, LightVMErrorOptions,
  LightVMRuntimeConfig, LightVMSecurityConfig,
};
use crate::interfaces::interface::LightVM;
use crate::modules::vmerror::VMError;
use std::ffi::{CString, c_char, c_int};

static DEFAULT_CAPS: [c_int; 1] = [LIGHTVM_CAPABILITY_OBSERVE];

/// Returns the last error message of the calling thread, or null.
/// The pointer stays valid until the next failing call on this thread.
/// Do not free it.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_last_error() -> *const c_char {
  last_error_ptr()
}
/// Frees a string returned by any `lightvm_*` function.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_string_free(text: *mut c_char) {
  if !text.is_null() {
    drop(unsafe { CString::from_raw(text) });
  }
}
/// Returns the default config, same values as `DEFAULTS` in the TS interface.
/// Change the fields you need, like passing a partial config in TS.
///
/// # Examples
/// ```c
/// LightVMConfig config = lightvm_config_default();
/// config.security_config.max_ticks = 500000;
/// LightVM *vm = lightvm_new(&config);
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_config_default() -> LightVMConfig {
  LightVMConfig {
    caps: DEFAULT_CAPS.as_ptr(),
    caps_len: DEFAULT_CAPS.len(),
    runtime_config: LightVMRuntimeConfig { nightly: false },
    error_options: LightVMErrorOptions {
      backtrace: false,
      explain: false,
      hint: true,
      diagnostic_links: true,
    },
    security_config: LightVMSecurityConfig {
      max_io: 100,
      max_import: 3,
      max_alloc: 50,
      max_call: 200,
      max_jump: 100,
      max_ticks: 1_000_000,
      max_stack_size: 128,
      allowed_imports: std::ptr::null(),
      allowed_imports_len: 0,
      unsafe_mode: false,
      time_budget: LIGHTVM_TIME_BUDGET_DEFAULT,
    },
  }
}
/// Creates a VM. A null `config` uses `lightvm_config_default()`.
/// Returns null on error.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_new(config: *const LightVMConfig) -> *mut LightVM {
  guard(std::ptr::null_mut(), || {
    let defaults = lightvm_config_default();
    let config = if config.is_null() {
      &defaults
    } else {
      unsafe { &*config }
    };
    match to_vm_config(config) {
      Ok(config) => Box::into_raw(Box::new(LightVM::new(config))),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Destroys a VM created by `lightvm_new`.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_free(vm: *mut LightVM) {
  if !vm.is_null() {
    drop(unsafe { Box::from_raw(vm) });
  }
}
macro_rules! c_setter {
  ($name:ident, $field:ident, $ty:ty) => {
    #[unsafe(no_mangle)]
    pub extern "C" fn $name(vm: *mut LightVM, value: $ty) -> *mut LightVM {
      chain(vm, |vm| {
        vm.$field = value;
        Ok(())
      })
    }
  };
}
c_setter!(lightvm_set_max_io, max_io, usize);
c_setter!(lightvm_set_max_import, max_import, usize);
c_setter!(lightvm_set_max_alloc, max_alloc, usize);
c_setter!(lightvm_set_max_call, max_call, usize);
c_setter!(lightvm_set_max_jump, max_jump, usize);
c_setter!(lightvm_set_max_ticks, max_ticks, u64);
c_setter!(lightvm_set_max_stack_size, max_stack_size, usize);
c_setter!(lightvm_with_unsafe_mode, unsafe_mode, bool);
c_setter!(lightvm_with_nightly, nightly, bool);
c_setter!(lightvm_with_backtrace, backtrace, bool);
c_setter!(lightvm_with_explain, explain, bool);
c_setter!(lightvm_with_hint, hint, bool);
c_setter!(lightvm_with_diagnostic_links, diagnostic_links, bool);

/// Sets the allowed imports from a JSON array of strings.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_set_allowed_imports(
  vm: *mut LightVM,
  json: *const c_char,
) -> *mut LightVM {
  chain(vm, |vm| {
    let list = serde_json::from_value::<Vec<String>>(read_json(json)?).map_err(|error| {
      VMError::SystemError(format!("Expected an array of strings: {}", error).into())
    })?;
    vm.allowed_imports = list;
    Ok(())
  })
}
/// Sets the time budget using one of `LIGHTVM_TIME_BUDGET_*`.
/// `LIGHTVM_TIME_BUDGET_DEFAULT` keeps the budget the VM already has.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_set_time_budget(vm: *mut LightVM, budget: c_int) -> *mut LightVM {
  chain(vm, |vm| {
    if budget != LIGHTVM_TIME_BUDGET_DEFAULT {
      vm.time_budget = to_time_budget(budget)?;
    }
    Ok(())
  })
}
