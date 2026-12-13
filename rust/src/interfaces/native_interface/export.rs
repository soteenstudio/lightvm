/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::interfaces::interface::LightVM;
use crate::modules::vmerror::VMError;
use crate::types::value::Value;

pub struct ExportedHandle {
  pub(super) name: String,
  pub(super) is_function: bool,
}
impl ExportedHandle {
  pub fn call(&self, vm: &mut LightVM, args: Vec<Value>) -> Value {
    if self.is_function {
      let json_args: Result<Vec<serde_json::Value>, VMError> = args
        .iter()
        .map(|v| serde_json::to_value(v).map_err(|e| VMError::SystemError(e.to_string().into())))
        .collect();
      let json_args = match json_args {
        Ok(values) => values,
        Err(e) => {
          eprintln!("{}", e);
          return Value::Undefined;
        }
      };
      let args_value = serde_json::Value::Array(json_args);
      match vm.call_exported_internal(self.name.clone(), args_value) {
        Ok(raw_result) => {
          let parsed: serde_json::Value =
            serde_json::from_str(&raw_result).unwrap_or(serde_json::Value::Null);
          if parsed["status"] == "success" {
            export_value(
              parsed
                .get("result")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
            )
          } else {
            let err_msg = parsed["message"].as_str().unwrap_or("Unknown error");
            let vm_err = VMError::SystemError(err_msg.into());
            eprintln!("{}", vm_err);
            Value::Undefined
          }
        }
        Err(e) => {
          let vm_err = VMError::SystemError(e.to_string().into());
          eprintln!("{}", vm_err);
          Value::Undefined
        }
      }
    } else {
      match vm.var_exported_internal(self.name.clone()) {
        Ok(raw_result) => {
          let parsed: serde_json::Value =
            serde_json::from_str(&raw_result).unwrap_or(serde_json::Value::Null);
          export_value(parsed)
        }
        Err(e) => {
          let vm_err = VMError::SystemError(e.to_string().into());
          eprintln!("{}", vm_err);
          Value::Undefined
        }
      }
    }
  }
}
fn export_value(value: serde_json::Value) -> Value {
  if let Some(payload) = value.as_object() {
    if payload.get("defined").and_then(|value| value.as_bool()) == Some(false) {
      return Value::Undefined;
    }
    let value = payload
      .get("value")
      .cloned()
      .unwrap_or(serde_json::Value::Null);
    if value.is_null() {
      return Value::Undefined;
    }
    return Value::from(value);
  }
  if value.is_null() || value == serde_json::Value::String("Undefined".to_string()) {
    Value::Undefined
  } else {
    Value::from(value)
  }
}
