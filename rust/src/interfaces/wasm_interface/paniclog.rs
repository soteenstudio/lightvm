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
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_class = "LightVM")]
impl WasmLightVM {
  /// Returns the persisted paniclog records as a JSON value.
  ///
  /// # Examples
  /// ```javascript
  /// const vm = new LightVM({ caps: [2] }); // Capability.Debug
  /// const records = vm.paniclog();
  /// ```
  #[wasm_bindgen]
  pub fn paniclog(&self) -> Result<JsValue, JsValue> {
    #[cfg(target_arch = "wasm32")]
    {
      return Err(JsValue::from(js_sys::Error::new(
        "Paniclog is not available in the WASM build",
      )));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
      let records = self
        .inner
        .list_paniclog_internal()
        .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))?;
      let parsed: serde_json::Value = serde_json::from_str(&records).map_err(|e| {
        wasm_bindgen::JsValue::from(js_sys::Error::new(&format!(
          "Failed to parse paniclog: {}",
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
  }
  /// Clears all persisted paniclog records.
  ///
  /// # Examples
  /// ```javascript
  /// const vm = new LightVM({ caps: [2] }); // Capability.Debug
  /// vm.clearPaniclog();
  /// ```
  #[wasm_bindgen(js_name = "clearPaniclog")]
  pub fn clear_paniclog(&self) -> Result<(), JsValue> {
    #[cfg(target_arch = "wasm32")]
    {
      return Err(JsValue::from(js_sys::Error::new(
        "Paniclog is not available in the WASM build",
      )));
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
      self
        .inner
        .clear_paniclog_internal()
        .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e.to_string())))
    }
  }
}
