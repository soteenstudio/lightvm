/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use std::ffi::{c_char, c_int};

/// Capability ids, same values as `Capability` in the TS interface.
pub const LIGHTVM_CAPABILITY_CONTROL: c_int = 0;
pub const LIGHTVM_CAPABILITY_OBSERVE: c_int = 1;
pub const LIGHTVM_CAPABILITY_DEBUG: c_int = 2;
pub const LIGHTVM_CAPABILITY_UNSAFE: c_int = 3;
/// Event ids, same values as `VMEvent` in the TS interface.
pub const LIGHTVM_EVENT_TICK: c_int = 0;
pub const LIGHTVM_EVENT_HALT: c_int = 1;
pub const LIGHTVM_EVENT_PANIC: c_int = 2;
pub const LIGHTVM_EVENT_START: c_int = 3;
pub const LIGHTVM_EVENT_FINISH: c_int = 4;
/// Time budget ids, same values as `TimeBudget` in the TS interface.
/// `LIGHTVM_TIME_BUDGET_DEFAULT` keeps the default of the VM.
pub const LIGHTVM_TIME_BUDGET_DEFAULT: c_int = -1;
pub const LIGHTVM_TIME_BUDGET_CHEAP: c_int = 0;
pub const LIGHTVM_TIME_BUDGET_NORMAL: c_int = 1;
pub const LIGHTVM_TIME_BUDGET_EXPENSIVE: c_int = 2;
/// Target arch ids, same values as `TargetArch` in the TS interface.
pub const LIGHTVM_TARGET_ARCH_AARCH64: c_int = 0;
/// File type ids, same values as `FileType` in the TS interface.
pub const LIGHTVM_FILE_TYPE_ASSEMBLY: c_int = 0;
pub const LIGHTVM_FILE_TYPE_BINARY: c_int = 1;
/// Status codes returned by functions that do not return a pointer.
pub const LIGHTVM_OK: c_int = 0;
pub const LIGHTVM_ERR: c_int = -1;

#[repr(C)]
pub struct LightVMRuntimeConfig {
  pub nightly: bool,
}
#[repr(C)]
pub struct LightVMErrorOptions {
  pub backtrace: bool,
  pub explain: bool,
  pub hint: bool,
  pub diagnostic_links: bool,
}
#[repr(C)]
pub struct LightVMSecurityConfig {
  pub max_io: usize,
  pub max_import: usize,
  pub max_alloc: usize,
  pub max_call: usize,
  pub max_jump: usize,
  pub max_ticks: u64,
  pub max_stack_size: usize,
  pub allowed_imports: *const *const c_char,
  pub allowed_imports_len: usize,
  pub unsafe_mode: bool,
  pub time_budget: c_int,
}
#[repr(C)]
pub struct LightVMConfig {
  pub caps: *const c_int,
  pub caps_len: usize,
  pub runtime_config: LightVMRuntimeConfig,
  pub error_options: LightVMErrorOptions,
  pub security_config: LightVMSecurityConfig,
}
#[repr(C)]
pub struct LightVMRunOptions {
  pub capture_return: bool,
}
#[repr(C)]
pub struct LightVMCompileConfig {
  pub target_arch: c_int,
  pub file_type: c_int,
  pub path: *const c_char,
}
