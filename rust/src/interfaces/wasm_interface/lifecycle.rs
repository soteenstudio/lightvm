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
use crate::modules::vmerror::VMError;
use crate::types::{capability::Capability, time_budget::TimeBudget, vmconfig::VmWasmConfig};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_class = "LightVM")]
impl WasmLightVM {
  #[wasm_bindgen(constructor)]
  pub fn new(config: JsValue) -> Result<WasmLightVM, JsValue> {
    let config: VmWasmConfig = serde_wasm_bindgen::from_value(config)
      .map_err(|e| js_sys::Error::new(&format!("Failed to parse config: {}", e)))?;
    let runtime_config = config.runtime_config.unwrap_or_default();
    let error_options = config.error_options.unwrap_or_default();
    use crate::types::value::Value;
    use crate::types::vmstate::VmState;
    use ahash::AHashMap;
    use std::collections::HashSet;
    use std::sync::Arc;
    use std::sync::atomic::AtomicBool;
    let mut caps_set = HashSet::new();
    if config.caps.is_empty() {
      caps_set.insert(Capability::Observe);
    } else {
      for cap_num in config.caps.iter() {
        match cap_num {
          0 => {
            caps_set.insert(Capability::Control);
          }
          1 => {
            caps_set.insert(Capability::Observe);
          }
          2 => {
            caps_set.insert(Capability::Debug);
          }
          3 => {
            caps_set.insert(Capability::Unsafe);
          }
          _ => {
            let vm_err = VMError::InvalidOpcode {
              ip: 0,
              code: smol_str::SmolStr::from(format!("UNKNOWN_CAPABILITY:{}", cap_num)),
            };
            return Err(wasm_bindgen::JsValue::from(js_sys::Error::new(
              &vm_err.to_string(),
            )));
          }
        }
      }
    }
    use crate::types::security_config::SecurityConfig;
    let default_security = SecurityConfig::default();
    Ok(Self {
      inner: LightVM {
        bytecode: Vec::new(),
        listeners: AHashMap::new(),
        caps: caps_set,
        should_halt: Arc::new(AtomicBool::new(false)),
        state: VmState::Idle,
        _outputs: Vec::new(),
        _last_value: Value::Undefined,
        functions: AHashMap::new(),
        exported: HashSet::new(),
        _imports: AHashMap::new(),
        last_run_options: None,
        max_io: default_security.max_io,
        max_import: default_security.max_import,
        max_alloc: default_security.max_alloc,
        max_call: default_security.max_call,
        max_jump: default_security.max_jump,
        max_ticks: default_security.max_ticks,
        max_stack_size: default_security.max_stack_size,
        allowed_imports: default_security.allowed_imports,
        unsafe_mode: default_security.unsafe_mode,
        time_budget: default_security.time_budget,
        nightly: runtime_config.nightly.unwrap_or(false),
        backtrace: error_options.backtrace.unwrap_or(false),
        explain: error_options.explain.unwrap_or(false),
        hint: error_options.hint.unwrap_or(true),
        diagnostic_links: error_options.diagnostic_links.unwrap_or(true),
      },
    })
  }
  #[wasm_bindgen(js_name = "setMaxIo")]
  pub fn set_max_io(&mut self, value: usize) {
    self.inner.max_io = value;
  }
  #[wasm_bindgen(js_name = "setMaxImport")]
  pub fn set_max_import(&mut self, value: usize) {
    self.inner.max_import = value;
  }
  #[wasm_bindgen(js_name = "setMaxAlloc")]
  pub fn set_max_alloc(&mut self, value: usize) {
    self.inner.max_alloc = value;
  }
  #[wasm_bindgen(js_name = "setMaxCall")]
  pub fn set_max_call(&mut self, value: usize) {
    self.inner.max_call = value;
  }
  #[wasm_bindgen(js_name = "setMaxJump")]
  pub fn set_max_jump(&mut self, value: usize) {
    self.inner.max_jump = value;
  }
  #[wasm_bindgen(js_name = "setMaxTicks")]
  pub fn set_max_ticks(&mut self, value: f64) {
    self.inner.max_ticks = value as u64;
  }
  #[wasm_bindgen(js_name = "setMaxStackSize")]
  pub fn set_max_stack_size(&mut self, value: usize) {
    self.inner.max_stack_size = value;
  }
  #[wasm_bindgen(js_name = "setAllowedImports")]
  pub fn set_allowed_imports(&mut self, value: Vec<String>) {
    self.inner.allowed_imports = value;
  }
  #[wasm_bindgen(js_name = "setTimeBudget")]
  pub fn set_time_budget(&mut self, value: u32) -> Result<(), JsValue> {
    let budget = match value {
      0 => TimeBudget::Cheap,
      1 => TimeBudget::Normal,
      2 => TimeBudget::Expensive,
      _ => {
        return Err(JsValue::from(js_sys::Error::new(&format!(
          "Unknown time budget: {}",
          value
        ))));
      }
    };
    self.inner.time_budget = budget;
    Ok(())
  }
  #[wasm_bindgen(js_name = "withUnsafeMode")]
  pub fn with_unsafe_mode(&mut self, enabled: bool) {
    self.inner.unsafe_mode = enabled;
  }
  #[wasm_bindgen(js_name = "withNightly")]
  pub fn with_nightly(&mut self, enabled: bool) {
    self.inner.nightly = enabled;
  }
  #[wasm_bindgen(js_name = "withBacktrace")]
  pub fn with_backtrace(&mut self, enabled: bool) {
    self.inner.backtrace = enabled;
  }
  #[wasm_bindgen(js_name = "withExplain")]
  pub fn with_explain(&mut self, enabled: bool) {
    self.inner.explain = enabled;
  }
  #[wasm_bindgen(js_name = "withHint")]
  pub fn with_hint(&mut self, enabled: bool) {
    self.inner.hint = enabled;
  }
  #[wasm_bindgen(js_name = "withDiagnosticLinks")]
  pub fn with_diagnostic_links(&mut self, enabled: bool) {
    self.inner.diagnostic_links = enabled;
  }
  #[wasm_bindgen]
  pub fn info(&mut self) -> Result<JsValue, JsValue> {
    let info = self.inner.info_internal();
    let payload = serde_json::json!({
      "name": info.name,
      "version": info.version,
      "latest_version": info.latest_version,
      "modules": {
        "carzy": info.modules.carzy,
        "gazle": info.modules.gazle,
        "itme": info.modules.itme,
        "krates": info.modules.krates,
        "torja": info.modules.torja,
        "bluel": info.modules.bluel,
        "dying": info.modules.dying,
        "vmerror": info.modules.vmerror,
      },
    });
    serde_wasm_bindgen::to_value(&payload).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Wasm serialization failed: {}",
        e
      )))
    })
  }
  #[wasm_bindgen]
  pub fn load(&mut self, source: String) -> Result<(), JsValue> {
    self
      .inner
      .load_internal(source)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen]
  pub fn run(&mut self) -> Result<JsValue, JsValue> {
    let raw_json = self
      .inner
      .run_internal(None)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    let parsed: serde_json::Value = serde_json::from_str(&raw_json).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Failed to parse VM result: {}",
        e
      )))
    })?;
    serde_wasm_bindgen::to_value(&parsed).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Wasm serialization failed: {}",
        e
      )))
    })
  }
  #[wasm_bindgen]
  pub fn provide(&mut self, name: String, value: JsValue) -> Result<(), JsValue> {
    let serde_val: serde_json::Value = serde_wasm_bindgen::from_value(value).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Invalid JS object for provide: {}",
        e
      )))
    })?;
    self
      .inner
      .provide_internal(name.into(), serde_val)
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen]
  pub fn inspect(&self) -> Result<JsValue, JsValue> {
    let json_str = self
      .inner
      .inspect_internal()
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    let serde_val: serde_json::Value = serde_json::from_str(&json_str).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Failed to parse inspect object: {}",
        e
      )))
    })?;
    serde_wasm_bindgen::to_value(&serde_val).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Wasm serialization failed: {}",
        e
      )))
    })
  }
  #[wasm_bindgen]
  pub fn halt(&mut self) -> Result<(), JsValue> {
    self
      .inner
      .halt_internal()
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))
  }
  #[wasm_bindgen]
  pub fn embedded(&mut self) -> Result<JsValue, JsValue> {
    self
      .inner
      .clear_outputs_internal()
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    let raw_result = self
      .inner
      .run_internal(Some(crate::types::value::RunOptions {
        capture_return: true,
        ..Default::default()
      }))
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    let outputs = self
      .inner
      .get_outputs_internal()
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
    let result: serde_json::Value = serde_json::from_str(&raw_result).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Failed to parse embedded result: {}",
        e
      )))
    })?;
    let value = result
      .get("result")
      .filter(|result| result.get("defined").and_then(|defined| defined.as_bool()) == Some(true))
      .and_then(|result| result.get("value"))
      .cloned()
      .unwrap_or(serde_json::Value::Null);
    let res_json = serde_json::json!({
      "value": value,
      "outputs": outputs,
      "halted": self.inner.should_halt.load(std::sync::atomic::Ordering::Relaxed)
    });
    serde_wasm_bindgen::to_value(&res_json).map_err(|e| {
      wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
        "Wasm serialization failed: {}",
        e
      )))
    })
  }
}
