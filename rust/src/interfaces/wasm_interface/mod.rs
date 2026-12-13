/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

#![cfg(feature = "wasm")]
use crate::interfaces::interface::LightVM;
use crate::types::vmevent::VmEvent;
use wasm_bindgen::prelude::*;

mod enums;
mod events;
mod exports;
mod lifecycle;
mod paniclog;
#[cfg(test)]
mod tests;
mod tools;

fn parse_event(event_type: &str) -> Option<VmEvent> {
  match event_type {
    "tick" => Some(VmEvent::Tick),
    "halt" => Some(VmEvent::Halt),
    "panic" => Some(VmEvent::Panic),
    "start" => Some(VmEvent::Start),
    "finish" => Some(VmEvent::Finish),
    _ => None,
  }
}
fn parse_event_code(code: u32) -> Option<VmEvent> {
  match code {
    0 => Some(VmEvent::Tick),
    1 => Some(VmEvent::Halt),
    2 => Some(VmEvent::Panic),
    3 => Some(VmEvent::Start),
    4 => Some(VmEvent::Finish),
    _ => None,
  }
}
fn is_valid_event_code(code: f64) -> bool {
  code.is_finite() && code.fract() == 0.0 && (0.0..=4.0).contains(&code)
}
fn parse_event_value(event_type: &JsValue) -> Result<VmEvent, JsValue> {
  if let Some(code) = event_type.as_f64() {
    return is_valid_event_code(code)
      .then_some(code as u32)
      .and_then(parse_event_code)
      .ok_or_else(|| JsValue::from(js_sys::Error::new(&format!("Unknown event: {}", code))));
  }
  if let Some(name) = event_type.as_string() {
    return parse_event(&name)
      .ok_or_else(|| JsValue::from(js_sys::Error::new(&format!("Unknown event: {}", name))));
  }
  Err(JsValue::from(js_sys::Error::new(
    "Unknown event: expected a number (0-4) or an event name",
  )))
}
/// Serializes to plain JavaScript objects instead of ES `Map`s so payloads
/// support napi-style property access (`result.value`, `data.event`, ...).
fn to_js<T: serde::Serialize>(value: &T) -> Result<JsValue, JsValue> {
  value
    .serialize(&serde_wasm_bindgen::Serializer::json_compatible())
    .map_err(|e| {
      JsValue::from(js_sys::Error::new(&format!(
        "Wasm serialization failed: {}",
        e
      )))
    })
}
#[wasm_bindgen(js_name = "LightVM")]
pub struct WasmLightVM {
  inner: LightVM,
}
struct RcFnWrapper {
  inner: js_sys::Function,
}
impl RcFnWrapper {
  fn new(inner: js_sys::Function) -> Self {
    Self { inner }
  }
}
unsafe impl Send for RcFnWrapper {}
unsafe impl Sync for RcFnWrapper {}
