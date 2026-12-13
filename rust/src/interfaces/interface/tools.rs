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
use crate::modules::gazle::optimize_bytecode::optimize_bytecode;
use crate::modules::itme::benchmark::Benchmark;
use crate::modules::krates::has_nightly_opcodes::has_nightly_opcodes;
use crate::modules::vmerror::VMError;
use crate::types::capability::Capability;
use crate::types::instructions::Instructions;

impl LightVM {
  #[inline]
  pub fn black_box<T>(value: T) -> T {
    std::hint::black_box(value)
  }
  #[inline]
  pub fn bench(&self, name: &str) -> Result<Benchmark, VMError> {
    self.require(Capability::Debug)?;
    Ok(Benchmark::new(name))
  }
  #[allow(dead_code)]
  pub fn optimize_bytecode_internal(
    &mut self,
    bytecode_raw: serde_json::Value,
  ) -> Result<String, VMError> {
    let optimized = self.optimize_bytecode_typed(bytecode_raw)?;
    serde_json::to_string(&optimized)
      .map_err(|e| VMError::SystemError(format!("Failed to stringify: {}", e).into()))
  }
  pub(crate) fn optimize_bytecode_typed(
    &mut self,
    bytecode_raw: serde_json::Value,
  ) -> Result<serde_json::Value, VMError> {
    self.require(Capability::Control)?;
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
    let json_str = bytecode_raw.to_string();
    if !self.nightly && has_nightly_opcodes(&json_str) {
      let mut nightly_ip = 0;
      if let Ok(raw_list) = serde_json::from_value::<Vec<serde_json::Value>>(bytecode_raw.clone()) {
        for (ip, item) in raw_list.iter().enumerate() {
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
    let raw_list = match bytecode_raw {
      serde_json::Value::Array(raw_list) => raw_list,
      value => serde_json::from_str::<Vec<serde_json::Value>>(&value.to_string())
        .map_err(|e| VMError::SystemError(format!("Invalid JSON format: {}", e).into()))?,
    };
    let bytecode: Result<Vec<Instructions>, VMError> = raw_list
      .iter()
      .enumerate()
      .map(|(ip, item)| Instructions::from_json_array(item, ip))
      .collect();
    let optimized = optimize_bytecode(bytecode?, self.time_budget);
    serde_json::to_value(optimized)
      .map_err(|e| VMError::SystemError(format!("Failed to stringify: {}", e).into()))
  }
  pub fn parse_ltc_internal(code: String) -> Result<String, VMError> {
    let tokens = crate::utils::loader::parse_ltc_tokens(&code);
    serde_json::to_string(&tokens).map_err(|e| {
      VMError::SystemError(smol_str::SmolStr::from(format!(
        "Failed to stringify parsed LTC: {}",
        e
      )))
    })
  }
  pub fn parse_ltc_array_internal(code: String) -> Result<String, VMError> {
    let instructions = crate::utils::loader::parse_ltc_to_vec(&code);
    serde_json::to_string(&instructions).map_err(|e| {
      VMError::SystemError(smol_str::SmolStr::from(format!(
        "Failed to stringify parsed instructions: {}",
        e
      )))
    })
  }
  pub fn stringify_ltc_internal(bytecode_raw: serde_json::Value) -> Result<String, VMError> {
    let json_str = bytecode_raw.to_string();
    let raw_list: Vec<serde_json::Value> = serde_json::from_str(&json_str)
      .map_err(|e| VMError::SystemError(format!("Invalid JSON format: {}", e).into()))?;
    let instructions: Result<Vec<Instructions>, VMError> = Ok(
      raw_list
        .iter()
        .enumerate()
        .map(|(ip, item)| Instructions::from_json_array(item, ip))
        .collect::<Result<Vec<Instructions>, _>>(),
    )?;
    Ok(crate::utils::loader::stringify_ltc(instructions?))
  }
}
