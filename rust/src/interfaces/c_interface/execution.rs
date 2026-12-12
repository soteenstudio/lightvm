/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::ffi::{chain, fail, guard, into_c_string, read_c_str, read_json, to_vm_event, vm_mut};
use super::types::{
  LIGHTVM_ERR, LIGHTVM_FILE_TYPE_ASSEMBLY, LIGHTVM_FILE_TYPE_BINARY, LIGHTVM_OK,
  LIGHTVM_TARGET_ARCH_AARCH64, LightVMCompileConfig, LightVMRunOptions,
};
use crate::interfaces::interface::{LightVM, VmEventData};
use crate::modules::vmerror::VMError;
use crate::types::{
  compile_config::CompileConfig, file_type::FileType, target_arch::TargetArch, value::RunOptions,
};
use std::ffi::{CString, c_char, c_int, c_void};

struct CallbackContext {
  callback: extern "C" fn(*const c_char, *const c_char, *mut c_void),
  user_data: *mut c_void,
}
unsafe impl Send for CallbackContext {}
unsafe impl Sync for CallbackContext {}
impl CallbackContext {
  /// Calls the C callback. Going through a method keeps the closure capturing
  /// the whole context, so the `Send + Sync` impls above apply.
  fn invoke(&self, event: String, payload: String) {
    let name = CString::new(event).unwrap_or_default();
    let payload = CString::new(payload).unwrap_or_default();
    (self.callback)(name.as_ptr(), payload.as_ptr(), self.user_data);
  }
}

/// Loads bytecode (JSON array text) before execution.
///
/// # Examples
/// ```c
/// lightvm_load(vm, "[[\"push\", 5], [\"val\", \"x\"], [\"set\", \"x\"]]");
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_load(vm: *mut LightVM, source: *const c_char) -> *mut LightVM {
  chain(vm, |vm| {
    let payload = read_c_str(source)?;
    vm.load_internal(payload).map(|_| ())
  })
}
/// Starts bytecode execution. A null `options` runs with the defaults.
/// Returns a JSON string (free it with `lightvm_string_free`) or null on error.
///
/// # Examples
/// ```c
/// LightVMRunOptions options = { .capture_return = true };
/// char *result = lightvm_run(vm, &options);
/// lightvm_string_free(result);
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_run(vm: *mut LightVM, options: *const LightVMRunOptions) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    let options = if options.is_null() {
      None
    } else {
      Some(RunOptions {
        capture_return: unsafe { &*options }.capture_return,
        ..Default::default()
      })
    };
    match vm.run_internal(options) {
      Ok(raw) => into_c_string(raw),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Injects one variable. `value_json` is the value as JSON text.
///
/// # Examples
/// ```c
/// lightvm_provide(vm, "name", "\"John Doe\"");
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_provide(
  vm: *mut LightVM,
  name: *const c_char,
  value_json: *const c_char,
) -> *mut LightVM {
  chain(vm, |vm| {
    let name = read_c_str(name)?;
    let value = read_json(value_json)?;
    vm.provide_internal(name.into(), value).map(|_| ())
  })
}
/// Injects every key of a JSON object as a variable.
///
/// # Examples
/// ```c
/// lightvm_provide_object(vm, "{\"name\": \"John Doe\", \"force\": 2021}");
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_provide_object(vm: *mut LightVM, json: *const c_char) -> *mut LightVM {
  chain(vm, |vm| match read_json(json)? {
    serde_json::Value::Object(map) => {
      for (name, val) in map {
        vm.provide_internal(name.into(), val)?;
      }
      Ok(())
    }
    _ => Err(VMError::SystemError(
      "provide_object expects a JSON object".into(),
    )),
  })
}
/// Forces the VM to stop.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_halt(vm: *mut LightVM) {
  guard((), || {
    if let Some(vm) = vm_mut(vm) {
      if let Err(error) = vm.halt_internal() {
        fail(error, ());
      }
    }
  })
}
/// Registers an event listener using one of `LIGHTVM_EVENT_*`. The callback
/// receives the event name, the payload as JSON text (valid only during the
/// call) and `user_data`.
///
/// # Examples
/// ```c
/// lightvm_on(vm, LIGHTVM_EVENT_TICK, on_tick, NULL);
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_on(
  vm: *mut LightVM,
  event: c_int,
  callback: extern "C" fn(*const c_char, *const c_char, *mut c_void),
  user_data: *mut c_void,
) -> *mut LightVM {
  chain(vm, |vm| {
    let vm_event = to_vm_event(event)?;
    let context = CallbackContext {
      callback,
      user_data,
    };
    vm.on_internal(vm_event, move |data: &VmEventData| {
      context.invoke(format!("{:?}", data.event), data.payload.to_string());
    })
    .map_err(|error| VMError::SystemError(error.into()))?;
    Ok(())
  })
}
/// Returns state, number of instructions and capabilities as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_inspect(vm: *mut LightVM) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    match vm.inspect_internal() {
      Ok(json) => into_c_string(json),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Returns the persisted paniclog records as JSON (requires Debug).
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_paniclog(vm: *mut LightVM) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    match vm.list_paniclog_internal() {
      Ok(records) => into_c_string(records),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Clears all persisted paniclog records (requires Debug).
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_clear_paniclog(vm: *mut LightVM) -> c_int {
  guard(LIGHTVM_ERR, || {
    let Some(vm) = vm_mut(vm) else {
      return LIGHTVM_ERR;
    };
    match vm.clear_paniclog_internal() {
      Ok(_) => LIGHTVM_OK,
      Err(error) => fail(error, LIGHTVM_ERR),
    }
  })
}
/// Runs the loaded bytecode and returns `{ value, outputs, halted }` as JSON.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_embedded(vm: *mut LightVM) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    let result = vm.embedded();
    if result.get("status").and_then(serde_json::Value::as_str) == Some("error") {
      let message = result
        .get("message")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("Embedded execution failed")
        .to_string();
      return fail(VMError::SystemError(message.into()), std::ptr::null_mut());
    }
    into_c_string(result.to_string())
  })
}
/// Returns the default compile config, same values as `CompileConfig::default()`.
///
/// # Examples
/// ```c
/// LightVMCompileConfig config = lightvm_compile_config_default();
/// config.file_type = LIGHTVM_FILE_TYPE_ASSEMBLY;
/// char *path = lightvm_compile(vm, &config);
/// lightvm_string_free(path);
/// ```
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_compile_config_default() -> LightVMCompileConfig {
  LightVMCompileConfig {
    target_arch: LIGHTVM_TARGET_ARCH_AARCH64,
    file_type: LIGHTVM_FILE_TYPE_BINARY,
    path: c"./bin/lightvm".as_ptr(),
  }
}
/// Compiles the loaded bytecode. A null `config` uses the defaults.
/// Returns the output path (free it with `lightvm_string_free`) or null on error.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_compile(
  vm: *mut LightVM,
  config: *const LightVMCompileConfig,
) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    let defaults = lightvm_compile_config_default();
    let config = if config.is_null() {
      &defaults
    } else {
      unsafe { &*config }
    };
    let result = read_c_str(config.path).and_then(|path| {
      let target_arch = match config.target_arch {
        LIGHTVM_TARGET_ARCH_AARCH64 => TargetArch::AArch64,
        _ => return Err(VMError::SystemError("Unknown target arch".into())),
      };
      let file_type = match config.file_type {
        LIGHTVM_FILE_TYPE_ASSEMBLY => FileType::Assembly,
        LIGHTVM_FILE_TYPE_BINARY => FileType::Binary,
        _ => return Err(VMError::SystemError("Unknown file type".into())),
      };
      let output_path = if matches!(file_type, FileType::Assembly) && !path.ends_with(".s") {
        format!("{}.s", path)
      } else {
        path.clone()
      };
      vm.compile_internal(CompileConfig {
        target_arch,
        file_type,
        path: path.as_str(),
      })
      .map_err(|error| VMError::SystemError(error.to_string().into()))?;
      Ok(output_path)
    });
    match result {
      Ok(path) => into_c_string(path),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Returns name, version, latest version and modules of the VM as JSON.
/// `modules` is the debug text of `ModuleVersions`.
#[cfg(not(feature = "wasm"))]
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_info(vm: *mut LightVM) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    let info = vm.info_internal();
    into_c_string(
      serde_json::json!({
        "name": info.name,
        "version": info.version,
        "latest_version": info.latest_version,
        "modules": format!("{:?}", info.modules),
      })
      .to_string(),
    )
  })
}
