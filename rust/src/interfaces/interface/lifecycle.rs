/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::LightVM;
use crate::codegen::compile::compile;
use crate::modules::krates::has_nightly_opcodes::has_nightly_opcodes;
#[cfg(not(feature = "wasm"))]
use crate::modules::versions::get_versions;
use crate::modules::vmerror::VMError;
#[cfg(not(feature = "wasm"))]
use crate::types::info_vm::InfoVM;
use crate::types::{
  capability::Capability,
  compile_config::CompileConfig,
  instructions::Instructions,
  value::{RunOptions, Value},
  vmevent::VmEvent,
  vmstate::VmState,
};
use smol_str::SmolStr;
use std::sync::atomic::Ordering;

impl LightVM {
  #[cfg(not(feature = "wasm"))]
  pub fn info_internal(&mut self) -> InfoVM {
    get_versions()
  }
  pub fn load_internal(&mut self, source: String) -> Result<(), VMError> {
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    let trimmed = source.trim();
    let raw_code: String;
    if trimmed.starts_with('[') {
      raw_code = trimmed.to_string();
    } else {
      let path = std::path::Path::new(trimmed);
      if path.exists() {
        raw_code = std::fs::read_to_string(path)
          .map_err(|e| VMError::SystemError(smol_str::SmolStr::new(e.to_string())))?;
      } else {
        return Err(VMError::InvalidOpcode {
          ip: 0,
          code: smol_str::SmolStr::new("INVALID_SOURCE"),
        });
      }
    }
    if !self.nightly && has_nightly_opcodes(&raw_code) {
      let mut nightly_ip = 0;
      if let Ok(list) = serde_json::from_str::<Vec<serde_json::Value>>(&raw_code) {
        for (ip, item) in list.iter().enumerate() {
          if has_nightly_opcodes(&item.to_string()) {
            nightly_ip = ip;
            break;
          }
        }
      }
      return Err(VMError::FeatureRestricted {
        ip: nightly_ip,
        feature: "Nightly Opcodes (Experimental)",
      });
    }
    if raw_code.starts_with('[') {
      let raw_list: Vec<serde_json::Value> = serde_json::from_str(&raw_code).map_err(|e| {
        VMError::SystemError(smol_str::SmolStr::new(format!(
          "Failed to parse JSON: {}",
          e
        )))
      })?;
      self.bytecode = raw_list
        .iter()
        .enumerate()
        .map(|(ip, item)| Instructions::from_json_array(item, ip))
        .collect::<Result<Vec<Instructions>, VMError>>()?;
    } else {
      self.bytecode = crate::utils::loader::parse_ltc(&raw_code);
    }
    self.index_metadata();
    self.last_run_options = None;
    Ok(())
  }
  pub fn run_internal(&mut self, options: Option<RunOptions>) -> Result<String, VMError> {
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    self.require(Capability::Control)?;
    if self.bytecode.is_empty() {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: smol_str::SmolStr::new("EMPTY_BYTECODE"),
      });
    }
    self.state = VmState::Running;
    self.emit(VmEvent::Start, serde_json::json!({ "operation": "run" }));
    self.emit(VmEvent::Tick, serde_json::json!({ "state": "start" }));
    let executed = self.execute_typed(
      None,
      Vec::new(),
      options.is_some_and(|options| options.capture_return),
    );
    self.state = VmState::Idle;
    let (result, options) = executed?;
    self.last_run_options = options;
    self.emit(VmEvent::Finish, serde_json::json!({ "operation": "run" }));
    Ok(result)
  }
  #[inline]
  pub fn compile_internal(&mut self, config: CompileConfig) -> Result<(), VMError> {
    self.set_mode(
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    crate::modules::vmerror::get_backtrace::clear_backtrace();
    if self.backtrace {
      crate::modules::vmerror::get_backtrace::capture_backtrace();
    }
    self.require(Capability::Control)?;
    if self.bytecode.is_empty() {
      return Err(VMError::InvalidOpcode {
        ip: 0,
        code: smol_str::SmolStr::new("EMPTY_BYTECODE"),
      });
    }
    self.state = VmState::Running;
    let emit_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      self.emit(
        VmEvent::Start,
        serde_json::json!({ "operation": "compile" }),
      );
      self.emit(
        VmEvent::Tick,
        serde_json::json!({ "state": "compile_start" }),
      );
    }));
    if emit_result.is_err() {
      #[cfg(not(target_arch = "wasm32"))]
      self.capture_panic("listener_panic", "compile_start");
      self.state = VmState::Idle;
      return Err(VMError::SystemError(
        "Compile lifecycle listener panicked during compile_start".into(),
      ));
    }
    let compile_result = compile(
      &self.bytecode,
      config.target_arch,
      config.path,
      config.file_type,
    );
    self.state = VmState::Idle;
    compile_result?;
    let emit_result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
      self.emit(
        VmEvent::Tick,
        serde_json::json!({ "state": "compile_success" }),
      );
      self.emit(
        VmEvent::Finish,
        serde_json::json!({ "operation": "compile" }),
      );
    }));
    if emit_result.is_err() {
      #[cfg(not(target_arch = "wasm32"))]
      self.capture_panic("listener_panic", "compile_success");
      return Err(VMError::SystemError(
        "Compile lifecycle listener panicked during compile_success".into(),
      ));
    }
    Ok(())
  }
  pub fn provide_internal(
    &mut self,
    name: SmolStr,
    value: serde_json::Value,
  ) -> Result<(), VMError> {
    self.require(Capability::Control)?;
    let val: Value = value.into();
    self._imports.insert(name, val);
    Ok(())
  }
  #[inline]
  pub fn inspect_internal(&self) -> Result<String, VMError> {
    self.require(Capability::Observe)?;
    let info = serde_json::json!({
        "state": format!("{:?}", self.state),
        "instructions": self.bytecode.len(),
        "capabilities": self.caps.iter().collect::<Vec<_>>(),
        "functions": self.functions.len(),
        "exported": self.exported.iter().collect::<Vec<_>>()
    });
    Ok(info.to_string())
  }
  #[inline]
  pub fn halt_internal(&mut self) -> Result<(), VMError> {
    self.require(Capability::Unsafe)?;
    self.should_halt.store(true, Ordering::Relaxed);
    self.state = VmState::Halted;
    self.emit(VmEvent::Halt, serde_json::Value::Null);
    Ok(())
  }
  #[inline]
  pub fn get_outputs_internal(&mut self) -> Result<Vec<String>, VMError> {
    self.require(Capability::Observe)?;
    Ok(std::mem::take(&mut self._outputs))
  }
  #[inline]
  pub fn clear_outputs_internal(&mut self) -> Result<(), VMError> {
    self.require(Capability::Control)?;
    self._outputs.clear();
    Ok(())
  }
}
