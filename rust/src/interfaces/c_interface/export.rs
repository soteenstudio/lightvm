/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::ffi::{fail, guard, into_c_string, read_args, read_c_str, vm_mut};
use super::types::LIGHTVM_ERR;
use crate::interfaces::interface::LightVM;
use crate::modules::vmerror::VMError;
use std::ffi::{c_char, c_int};

/// Handle returned by `lightvm_export`. Free it with `lightvm_export_free`.
pub struct LightVMExport {
  name: String,
  is_function: bool,
}

/// Creates a handle for an exported function or variable.
/// Free it with `lightvm_export_free` before freeing the VM.
///
/// # Examples
/// ```c
/// LightVMExport *add = lightvm_export(vm, "add");
/// char *out = lightvm_export_call(vm, add, "[5, 6]");
/// lightvm_string_free(out);
/// lightvm_export_free(add);
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_export(vm: *mut LightVM, name: *const c_char) -> *mut LightVMExport {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    match read_c_str(name) {
      Ok(name) => Box::into_raw(Box::new(LightVMExport {
        is_function: vm.functions.contains_key(name.as_str()),
        name,
      })),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Returns 1 when the handle points to a function, 0 for a variable.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_export_is_function(handle: *const LightVMExport) -> c_int {
  if handle.is_null() {
    return LIGHTVM_ERR;
  }
  unsafe { &*handle }.is_function as c_int
}
/// Calls an exported function (`args_json` is a JSON array, null means no
/// arguments) or reads an exported variable (`args_json` is ignored).
/// Returns the raw JSON result or null on error.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_export_call(
  vm: *mut LightVM,
  handle: *const LightVMExport,
  args_json: *const c_char,
) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    if handle.is_null() {
      return fail(
        VMError::SystemError("Received a null export handle".into()),
        std::ptr::null_mut(),
      );
    }
    let handle = unsafe { &*handle };
    let result = if handle.is_function {
      read_args(args_json).and_then(|args| vm.call_exported_internal(handle.name.clone(), args))
    } else {
      vm.var_exported_internal(handle.name.clone())
    };
    match result {
      Ok(raw) => into_c_string(raw),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Frees a handle returned by `lightvm_export`.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_export_free(handle: *mut LightVMExport) {
  if !handle.is_null() {
    drop(unsafe { Box::from_raw(handle) });
  }
}
