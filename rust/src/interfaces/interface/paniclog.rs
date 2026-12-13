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
use super::LightVM;
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::krates::paniclog;
#[cfg(not(target_arch = "wasm32"))]
use crate::modules::vmerror::VMError;
#[cfg(not(target_arch = "wasm32"))]
use crate::types::capability::Capability;

#[cfg(not(target_arch = "wasm32"))]
impl LightVM {
  pub fn list_paniclog_internal(&self) -> Result<String, VMError> {
    self.list_paniclog_with(paniclog::export)
  }
  pub(super) fn list_paniclog_with(
    &self,
    export: impl FnOnce() -> std::io::Result<String>,
  ) -> Result<String, VMError> {
    self.require(Capability::Debug)?;
    export().map_err(|_| VMError::SystemError("Paniclog unavailable".into()))
  }
  pub fn clear_paniclog_internal(&self) -> Result<(), VMError> {
    self.require(Capability::Debug)?;
    paniclog::clear().map_err(|_| VMError::SystemError("Paniclog unavailable".into()))
  }
}
