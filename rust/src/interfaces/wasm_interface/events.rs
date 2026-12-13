/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::{RcFnWrapper, WasmLightVM};
use wasm_bindgen::prelude::*;

#[wasm_bindgen(js_class = "LightVM")]
impl WasmLightVM {
  #[wasm_bindgen]
  pub fn on(&mut self, event_type: JsValue, callback: js_sys::Function) -> Result<(), JsValue> {
    use crate::interfaces::interface::VmEventData;
    let event = super::parse_event_value(&event_type)?;
    let js_func = RcFnWrapper::new(callback);
    self
      .inner
      .on_internal(event, move |data: &VmEventData| {
        let this = JsValue::null();
        let arg0 = serde_wasm_bindgen::to_value(&serde_json::json!({
          "event": data.event,
          "payload": data.payload,
        }))
        .unwrap_or(JsValue::NULL);
        let _ = js_func.inner.call1(&this, &arg0);
      })
      .map_err(|e| wasm_bindgen::JsValue::from(js_sys::Error::new(&e)))
  }
}
