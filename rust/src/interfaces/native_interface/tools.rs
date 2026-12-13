/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::escape::unescape;
use crate::interfaces::interface::LightVM;
use crate::modules::itme::benchmark::Benchmark;
use crate::modules::vmerror::VMError;
use crate::traits::json_value_trait::IntoJsonValue;
use crate::types::{
  capability::Capability, error_options::ErrorOptions, runtime_config::RuntimeConfig,
  security_config::SecurityConfig, time_budget::TimeBudget,
};

pub struct LightVMTools {
  pub nightly: bool,
  pub backtrace: bool,
  pub explain: bool,
  pub hint: bool,
  pub diagnostic_links: bool,
  pub time_budget: TimeBudget,
  pub can_control: bool,
  pub can_debug: bool,
}
#[cfg(not(feature = "node"))]
impl LightVMTools {
  pub fn black_box<T>(&self, value: T) -> T {
    LightVM::black_box(value)
  }
  pub fn bench(&self, name: &str) -> Result<Benchmark, VMError> {
    if !self.can_debug {
      return Err(VMError::SystemError("Capability Debug not granted".into()));
    }
    Ok(Benchmark::new(name))
  }
  /// Optimizes raw JSON bytecode and serializes it to a string
  ///
  /// # Examples
  /// ```rust,ignore
  /// let tools = vm.tools();
  /// let optimized = tools.optimize_bytecode(raw);
  /// println!("{}", optimized);
  /// ```
  pub fn optimize_bytecode<T: IntoJsonValue>(&self, input: T) -> serde_json::Value {
    let mut bytecode: serde_json::Value = input.into_json_value().unwrap_or_else(|err| {
      let vm_err = VMError::SystemError(format!("Failed to parse JSON input: {}", err).into());
      eprintln!("\n{}", vm_err);
      std::process::exit(1);
    });
    if bytecode.is_string() {
      let raw_str = bytecode.as_str().unwrap_or("");
      bytecode = serde_json::from_str(raw_str).unwrap_or_else(|err| {
        let vm_err = VMError::SystemError(format!("Failed to parse JSON string: {}", err).into());
        eprintln!("\n{}", vm_err);
        std::process::exit(1);
      });
    }
    let config = crate::types::vmconfig::VmConfig {
      caps: {
        let mut caps = Vec::new();
        if self.can_control {
          caps.push(Capability::Control);
        }
        if self.can_debug {
          caps.push(Capability::Debug);
        }
        caps
      },
      security_config: Some(SecurityConfig {
        time_budget: self.time_budget,
        ..Default::default()
      }),
      runtime_config: Some(RuntimeConfig {
        nightly: self.nightly,
      }),
      error_options: Some(ErrorOptions {
        backtrace: self.backtrace,
        explain: self.explain,
        hint: self.hint,
        diagnostic_links: self.diagnostic_links,
      }),
    };
    let opt_str = LightVM::new(config)
      .optimize_bytecode_internal(bytecode)
      .unwrap_or_else(|err| {
        let vm_err = VMError::SystemError(err.to_string().into());
        eprintln!("\n{}", vm_err);
        std::process::exit(1);
      });
    serde_json::from_str::<serde_json::Value>(&opt_str).unwrap_or_else(|e| {
      let format_err = VMError::SystemError(format!("Internal JSON Parsing Failed: {}", e).into());
      eprintln!("\n{}", format_err);
      std::process::exit(1);
    })
  }
  /// Converts raw JSON bytecode into a readable LTC assembly string
  ///
  /// # Examples
  /// ```rust,ignore
  /// let tools = vm.tools();
  /// let stringify = tools.stringify_ltc(raw);
  /// println!("{:#}", stringify.clone());
  /// ```
  pub fn stringify_ltc<T: IntoJsonValue>(&self, input: T) -> String {
    let json = match input.into_json_value() {
      Ok(v) => v,
      Err(e) => {
        eprintln!("Failed to parse/convert input: {}", e);
        std::process::exit(1);
      }
    };
    match LightVM::stringify_ltc_internal(json) {
      Ok(text) => unescape(&text).unwrap_or(text),
      Err(e) => {
        eprintln!("{}", e);
        std::process::exit(1);
      }
    }
  }
  /// Parses LTC code and serializes the instructions to a JSON string
  ///
  /// # Examples
  /// ```rust,ignore
  /// let tools = vm.tools();
  /// let parsed = tools.parse_ltc(raw);
  /// println!("{:#}", parsed.clone());
  /// ```
  pub fn parse_ltc(&self, code: &str) -> String {
    match LightVM::parse_ltc_internal(code.to_string()) {
      Ok(text) => text,
      Err(e) => {
        eprintln!("{}", e);
        std::process::exit(1);
      }
    }
  }
  /// Parses an LTC string into a JSON array
  ///
  /// # Examples
  /// ```rust,ignore
  /// let tools = vm.tools();
  /// let json = tools.parse_ltc_array(raw);
  /// println!("{:#}", json.clone());
  /// ```
  pub fn parse_ltc_array(&self, code: &str) -> String {
    match LightVM::parse_ltc_array_internal(code.to_string()) {
      Ok(text) => text,
      Err(e) => {
        eprintln!("{}", e);
        std::process::exit(1);
      }
    }
  }
}
