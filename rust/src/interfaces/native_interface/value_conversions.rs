/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::types::value::Value;
use ahash::AHashMap;
use half::f16;
use smol_str::SmolStr;
use std::sync::Arc;

impl From<i16> for Value {
  fn from(v: i16) -> Self {
    Value::Int16(v)
  }
}
impl From<i32> for Value {
  fn from(v: i32) -> Self {
    Value::Int32(v)
  }
}
impl From<i64> for Value {
  fn from(v: i64) -> Self {
    Value::Int64(v)
  }
}
impl From<i128> for Value {
  fn from(v: i128) -> Self {
    Value::Int128(v)
  }
}
impl From<f32> for Value {
  fn from(v: f32) -> Self {
    Value::Float32(v)
  }
}
impl From<f64> for Value {
  fn from(v: f64) -> Self {
    Value::Float64(v)
  }
}
impl From<f16> for Value {
  fn from(v: f16) -> Self {
    Value::Float16(v)
  }
}
impl From<&str> for Value {
  fn from(v: &str) -> Self {
    Value::String(SmolStr::new(v))
  }
}
impl From<String> for Value {
  fn from(v: String) -> Self {
    Value::String(SmolStr::new(v))
  }
}
impl From<SmolStr> for Value {
  fn from(v: SmolStr) -> Self {
    Value::String(v)
  }
}
impl From<bool> for Value {
  fn from(v: bool) -> Self {
    Value::Bool(v)
  }
}
impl From<Vec<Value>> for Value {
  fn from(v: Vec<Value>) -> Self {
    Value::Array(Arc::new(v))
  }
}
impl From<AHashMap<SmolStr, Value>> for Value {
  fn from(v: AHashMap<SmolStr, Value>) -> Self {
    Value::Object(Arc::new(v))
  }
}
impl From<()> for Value {
  fn from(_: ()) -> Self {
    Value::Null
  }
}
