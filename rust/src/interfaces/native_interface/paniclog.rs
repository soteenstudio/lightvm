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
use crate::modules::vmerror::VMError;

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn parse_paniclog(records: &str) -> Result<serde_json::Value, VMError> {
  serde_json::from_str(records)
    .map_err(|error| VMError::SystemError(format!("Failed to parse paniclog: {}", error).into()))
}
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn report_paniclog_error<T>(result: Result<T, VMError>) -> Result<T, VMError> {
  result.map_err(|error| {
    eprintln!("{}", error);
    error
  })
}
