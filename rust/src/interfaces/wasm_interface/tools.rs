/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::WasmLightVM;
use crate::interfaces::interface::LightVM;
use crate::types::{capability::Capability, time_budget::TimeBudget};
use wasm_bindgen::prelude::*;

fn js_error_message(value: &JsValue) -> String {
  if let Some(message) = value.dyn_ref::<js_sys::Error>() {
    return message.message().into();
  }
  value
    .as_string()
    .unwrap_or_else(|| "Unknown JavaScript error".to_string())
}
#[wasm_bindgen(js_class = "LightVM")]
impl WasmLightVM {
  #[wasm_bindgen]
  pub fn tools(&self) -> WasmLightVMTools {
    WasmLightVMTools {
      nightly: self.inner.nightly,
      backtrace: self.inner.backtrace,
      explain: self.inner.explain,
      hint: self.inner.hint,
      diagnostic_links: self.inner.diagnostic_links,
      time_budget: self.inner.time_budget,
      can_observe: self.inner.caps.contains(&Capability::Observe),
      can_control: self.inner.caps.contains(&Capability::Control),
      can_debug: self.inner.caps.contains(&Capability::Debug),
      can_unsafe: self.inner.caps.contains(&Capability::Unsafe),
    }
  }
  #[wasm_bindgen(js_name = "blackBox")]
  pub fn black_box(value: JsValue) -> JsValue {
    LightVM::black_box(value)
  }
  #[wasm_bindgen(js_name = "stringifyLtc")]
  pub fn stringify_ltc(json: JsValue) -> Result<String, JsValue> {
    let serde_json: serde_json::Value = serde_wasm_bindgen::from_value(json).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Invalid json structure: {}",
        e
      )))
    })?;
    LightVM::stringify_ltc_internal(serde_json).map_err(|e| {
      let vm_err = crate::modules::vmerror::VMError::SystemError(smol_str::SmolStr::from(e));
      wasm_bindgen::JsValue::from(js_sys::Error::new(&vm_err.to_string()))
    })
  }
  #[wasm_bindgen(js_name = "parseLtc")]
  pub fn parse_ltc(code: String) -> Result<String, JsValue> {
    LightVM::parse_ltc_internal(code)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen(js_name = "parseLtcArray")]
  pub fn parse_ltc_array(code: String) -> Result<String, JsValue> {
    LightVM::parse_ltc_array_internal(code)
      .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen(js_name = "optimizeBytecode")]
  pub fn optimize_bytecode(
    &self,
    bytecode: JsValue,
    max_io: Option<u32>,
    max_import: Option<u32>,
    max_alloc: Option<u32>,
    max_call: Option<u32>,
    max_jump: Option<u32>,
    max_ticks: Option<u32>,
    max_stack_size: Option<u32>,
    allowed_imports: Option<Vec<String>>,
    unsafe_mode: Option<bool>,
    nightly: Option<bool>,
    backtrace: Option<bool>,
    explain: Option<bool>,
    hint: Option<bool>,
  ) -> Result<JsValue, JsValue> {
    if cfg!(target_arch = "wasm32") {
      return Err(JsValue::from(js_sys::Error::new(
        "optimizeBytecode is not available in the WASM build",
      )));
    }
    let bytecode: serde_json::Value = serde_wasm_bindgen::from_value(bytecode).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Invalid input structure: {}",
        e
      )))
    })?;
    let is_max_io = max_io.unwrap_or(100) as usize;
    let is_max_import = max_import.unwrap_or(3) as usize;
    let is_max_alloc = max_alloc.unwrap_or(50) as usize;
    let is_max_call = max_call.unwrap_or(200) as usize;
    let is_max_jump = max_jump.unwrap_or(100) as usize;
    let is_max_ticks = max_ticks.unwrap_or(1_000_000) as u64;
    let is_max_stack_size = max_stack_size.unwrap_or(128) as usize;
    let is_allowed_imports =
      allowed_imports.unwrap_or_else(|| vec!["math".into(), "time".into(), "utils".into()]);
    let is_unsafe_mode = unsafe_mode.unwrap_or(false);
    let is_nightly = nightly.unwrap_or(false);
    let is_backtrace = backtrace.unwrap_or(false);
    let is_explain = explain.unwrap_or(false);
    let is_hint = hint.unwrap_or(true);
    use crate::types::security_config::SecurityConfig;
    let mut vm_instance = LightVM::new_node(
      SecurityConfig {
        max_io: is_max_io,
        max_import: is_max_import,
        max_alloc: is_max_alloc,
        max_call: is_max_call,
        max_jump: is_max_jump,
        max_ticks: is_max_ticks,
        max_stack_size: is_max_stack_size,
        allowed_imports: is_allowed_imports,
        unsafe_mode: is_unsafe_mode,
        time_budget: self.inner.time_budget,
      },
      is_nightly,
      is_backtrace,
      is_explain,
      is_hint,
      self.inner.diagnostic_links,
    );
    vm_instance.caps = self
      .inner
      .caps
      .iter()
      .filter_map(|cap| match cap {
        Capability::Observe => Some(Capability::Observe),
        Capability::Control => Some(Capability::Control),
        Capability::Debug => Some(Capability::Debug),
        Capability::Unsafe => Some(Capability::Unsafe),
      })
      .collect();
    let res_json = vm_instance
      .optimize_bytecode_typed(bytecode)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    super::to_js(&res_json)
  }
  #[wasm_bindgen]
  pub fn bench(
    &self,
    name: String,
    setup: js_sys::Function,
    f: js_sys::Function,
    bytes: Option<u32>,
    samples: Option<u32>,
    target_time: Option<u32>,
  ) -> Result<(), JsValue> {
    if cfg!(target_arch = "wasm32") {
      return Err(JsValue::from(js_sys::Error::new(
        "bench is not available in the WASM build",
      )));
    }
    if let Some(s) = samples
      && s == 0
    {
      return Err(JsValue::from(js_sys::Error::new(
        "Benchmark samples must be greater than zero",
      )));
    }
    if let Some(t) = target_time
      && t == 0
    {
      return Err(JsValue::from(js_sys::Error::new(
        "Benchmark target_time must be greater than zero",
      )));
    }
    let mut bench_obj = self
      .inner
      .bench(&name)
      .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))?;
    if let Some(b) = bytes {
      bench_obj = bench_obj.bytes(b as usize);
    }
    if let Some(s) = samples {
      bench_obj = bench_obj.samples(s as usize);
    }
    if let Some(t) = target_time {
      bench_obj = bench_obj.target_time(std::time::Duration::from_millis(t as u64));
    }
    let mut setup_error: Option<String> = None;
    let mut f_error: Option<String> = None;
    bench_obj.run(
      || match setup.call0(&JsValue::NULL) {
        Ok(val) => Some(val),
        Err(e) => {
          if setup_error.is_none() {
            setup_error = Some(js_error_message(&e));
          }
          None
        }
      },
      |state| {
        if let Some(value) = state {
          if let Err(e) = f.call1(&JsValue::NULL, value) {
            if f_error.is_none() {
              f_error = Some(js_error_message(&e));
            }
          }
        }
      },
    );
    if let Some(e) = setup_error {
      return Err(JsValue::from(js_sys::Error::new(&e)));
    }
    if let Some(e) = f_error {
      return Err(JsValue::from(js_sys::Error::new(&e)));
    }
    Ok(())
  }
}
#[wasm_bindgen(js_name = "LightVMTools")]
pub struct WasmLightVMTools {
  pub nightly: bool,
  pub backtrace: bool,
  pub explain: bool,
  pub hint: bool,
  pub diagnostic_links: bool,
  time_budget: TimeBudget,
  pub can_observe: bool,
  pub can_control: bool,
  pub can_debug: bool,
  pub can_unsafe: bool,
}
impl WasmLightVMTools {
  pub(super) fn optimizer_vm(&self) -> LightVM {
    use crate::types::security_config::SecurityConfig;
    use std::collections::HashSet;
    let mut vm_instance = LightVM::new_node(
      SecurityConfig {
        time_budget: self.time_budget,
        ..Default::default()
      },
      self.nightly,
      self.backtrace,
      self.explain,
      self.hint,
      self.diagnostic_links,
    );
    vm_instance.caps = {
      let mut caps = HashSet::new();
      if self.can_observe {
        caps.insert(Capability::Observe);
      }
      if self.can_control {
        caps.insert(Capability::Control);
      }
      if self.can_debug {
        caps.insert(Capability::Debug);
      }
      if self.can_unsafe {
        caps.insert(Capability::Unsafe);
      }
      caps
    };
    vm_instance
  }
}
#[wasm_bindgen(js_class = "LightVMTools")]
impl WasmLightVMTools {
  #[wasm_bindgen(js_name = "optimizeBytecode")]
  pub fn optimize_bytecode(&self, bytecode: JsValue) -> Result<JsValue, JsValue> {
    if cfg!(target_arch = "wasm32") {
      return Err(JsValue::from(js_sys::Error::new(
        "optimizeBytecode is not available in the WASM build",
      )));
    }
    let input_json: serde_json::Value = serde_wasm_bindgen::from_value(bytecode).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Invalid input structure: {}",
        e
      )))
    })?;
    let mut vm_instance = self.optimizer_vm();
    let res_json = vm_instance
      .optimize_bytecode_typed(input_json)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    super::to_js(&res_json)
  }
  #[wasm_bindgen(js_name = "stringifyLtc")]
  pub fn stringify_ltc(&self, json: JsValue) -> Result<String, JsValue> {
    use crate::modules::vmerror::VMError;
    let serde_json: serde_json::Value = serde_wasm_bindgen::from_value(json).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Invalid json structure: {}",
        e
      )))
    })?;
    LightVM::stringify_ltc_internal(serde_json).map_err(|e| {
      let vm_err = VMError::SystemError(smol_str::SmolStr::from(e));
      wasm_bindgen::JsValue::from(js_sys::Error::new(&vm_err.to_string()))
    })
  }
  #[wasm_bindgen(js_name = "parseLtc")]
  pub fn parse_ltc(&self, code: String) -> Result<String, JsValue> {
    LightVM::parse_ltc_internal(code)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen(js_name = "parseLtcArray")]
  pub fn parse_ltc_array(&self, code: String) -> Result<String, JsValue> {
    LightVM::parse_ltc_array_internal(code)
      .map_err(|e| JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen(js_name = "blackBox")]
  pub fn black_box(&self, value: JsValue) -> JsValue {
    LightVM::black_box(value)
  }
}
