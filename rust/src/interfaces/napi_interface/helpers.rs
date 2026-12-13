/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::modules::vmerror::VMError;
use napi::bindgen_prelude::{Error, Result};

pub(super) fn into_napi_error(vm_error: VMError) -> Error {
  Error::from_reason(vm_error.to_string())
}
pub(super) fn system_error(message: impl Into<smol_str::SmolStr>) -> VMError {
  VMError::SystemError(message.into())
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn parse_paniclog(records: &str) -> Result<serde_json::Value> {
  serde_json::from_str(records)
    .map_err(|error| into_napi_error(system_error(format!("Failed to parse paniclog: {}", error))))
}
