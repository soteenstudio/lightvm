/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::{LightVM, ValuePayload};
use crate::modules::vmerror::VMError;
use crate::types::{capability::Capability, value::Value, vmstate::VmState};
use smol_str::SmolStr;

impl LightVM {
  pub fn call_exported_internal(
    &mut self,
    name: String,
    args_raw: serde_json::Value,
  ) -> Result<String, VMError> {
    self.require(Capability::Control)?;
    if !self.exported.contains(name.as_str()) {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: SmolStr::new(format!("NOT_EXPORTED:{}", name)),
      });
    }
    let fn_meta = self
      .functions
      .get(name.as_str())
      .ok_or_else(|| VMError::InvalidOpcode {
        ip: 0,
        code: SmolStr::new(format!("NOT_FOUND:{}", name)),
      })?;
    let json_args = args_raw.to_string();
    let args: Vec<Value> = serde_json::from_str(&json_args)
      .map_err(|e| VMError::SystemError(SmolStr::new(format!("Invalid args: {}", e))))?;
    self.state = VmState::Running;
    let result_run = self
      .execute_typed(Some(fn_meta.start), args, true)
      .map(|(result, _)| result);
    self.state = VmState::Idle;
    result_run
  }
  pub fn var_exported_internal(&mut self, name: String) -> Result<String, VMError> {
    self.require(Capability::Observe)?;
    let smol_name = SmolStr::new(name);
    if !self.exported.contains(&smol_name) {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: SmolStr::new(format!("NOT_EXPORTED:{}", smol_name)),
      });
    }
    if self.last_run_options.is_none() {
      self.run_internal(None)?;
    }
    let opts = self
      .last_run_options
      .as_ref()
      .ok_or_else(|| VMError::SystemError(SmolStr::new("No runtime state available")))?;
    let sym_table = opts
      .symbol_table
      .as_ref()
      .ok_or_else(|| VMError::SystemError(SmolStr::new("Symbol table not available")))?;
    let vars = opts
      .vars
      .as_ref()
      .ok_or_else(|| VMError::SystemError(SmolStr::new("Variables state not available")))?;
    let idx = sym_table.get(&smol_name).ok_or_else(|| {
      VMError::SystemError(SmolStr::new(format!(
        "Symbol '{}' not found in symbol table",
        smol_name
      )))
    })?;
    let val = vars.get(*idx).cloned().unwrap_or(Value::Undefined);
    let is_uninitialized = matches!(val, Value::Undefined)
      || matches!(&val, Value::Marker(marker) if marker.as_str() == "NoInitExpression");
    let defined = !is_uninitialized;
    let payload = ValuePayload {
      defined,
      value: if is_uninitialized {
        Value::Undefined
      } else {
        val
      },
    };
    serde_json::to_string(&payload).map_err(|e| {
      VMError::SystemError(SmolStr::new(format!("Failed to stringify variable: {}", e)))
    })
  }
}
