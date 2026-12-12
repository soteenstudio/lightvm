/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::modules::vmerror::VMError;
use crate::types::instructions::Instructions;
use crate::types::{primitive_types::PrimitiveTypes, value::Value};
use crate::utils::map_primitive::map_primitive;
use ahash::AHashMap;
use serde::Deserialize;
use serde_json::Value as JsonValue;
use smol_str::SmolStr;
use std::sync::Arc;
#[inline]
fn map_num_type(arg: Option<&str>, default: PrimitiveTypes) -> PrimitiveTypes {
  match arg {
    Some("int") => PrimitiveTypes::Int,
    Some("flt") => PrimitiveTypes::Flt,
    Some("lng") => PrimitiveTypes::Lng,
    Some("dbl") => PrimitiveTypes::Dbl,
    Some("oct") => PrimitiveTypes::Oct,
    _ => default,
  }
}
/// Emits a string argument as a quoted LTC token. The value is JSON-escaped so
/// `parse_ltc` reads back exactly what was written, spaces and separators
/// included.
#[inline]
fn quote_string(value: &str) -> String {
  serde_json::to_string(value).unwrap_or_else(|_| format!("\"{}\"", value))
}
impl Instructions {
  #[inline]
  pub fn from_parts(op: String, args: Vec<serde_json::Value>) -> Self {
    let mut op_lower = op;
    op_lower.make_ascii_lowercase();
    if args.is_empty() {
      return serde_json::from_value(serde_json::Value::String(op_lower))
        .unwrap_or(Instructions::Stop);
    }
    let json_payload = if args.len() == 1 {
      serde_json::json!({ &op_lower: args[0] })
    } else {
      serde_json::json!({ &op_lower: args })
    };
    serde_json::from_value(json_payload).unwrap_or_else(|_| {
      if op_lower == "push" {
        let val = &args[0];
        let value_internal = if let Some(i) = val.as_i64() {
          Value::Int64(i)
        } else if let Some(f) = val.as_f64() {
          Value::Float64(f)
        } else if let Some(b) = val.as_bool() {
          Value::Bool(b)
        } else if let Some(s) = val.as_str() {
          Value::String(SmolStr::new(s))
        } else {
          Value::Null
        };
        Instructions::Push(value_internal)
      } else {
        Instructions::Stop
      }
    })
  }
  #[inline]
  pub fn to_parts(&self) -> Vec<String> {
    let json = serde_json::to_value(self).unwrap_or(serde_json::Value::Null);
    if let Some(s) = json.as_str() {
      // A bare string is a unit opcode such as `stop`; it is not an argument.
      return vec![s.to_string()];
    }
    if let Some(obj) = json.as_object()
      && let Some((key, val)) = obj.iter().next()
    {
      let mut parts = vec![key.clone()];
      match val {
        JsonValue::Array(arr) => {
          for v in arr {
            if let Some(inner_arr) = v.as_array() {
              for inner_v in inner_arr {
                if let Some(s) = inner_v.as_str() {
                  parts.push(quote_string(s));
                } else {
                  parts.push(inner_v.to_string());
                }
              }
            } else if let Some(s) = v.as_str() {
              parts.push(quote_string(s));
            } else {
              parts.push(v.to_string());
            }
          }
        }
        _ => {
          if let Some(s) = val.as_str() {
            parts.push(quote_string(s));
          } else {
            parts.push(val.to_string());
          }
        }
      }
      return parts;
    }
    vec!["Unknown".into()]
  }
  #[inline]
  pub fn from_json_array(item: &JsonValue, ip: usize) -> Result<Instructions, VMError> {
    if item.is_null() {
      return Ok(Instructions::Stop);
    }
    if let Some(s) = item.as_str() {
      return match s {
        "stop" => Ok(Instructions::Stop),
        "return" => Ok(Instructions::Return),
        "and" => Ok(Instructions::And),
        "or" => Ok(Instructions::Or),
        "xor" => Ok(Instructions::Xor),
        "not" => Ok(Instructions::Not),
        "print" => Ok(Instructions::Print),
        "println" => Ok(Instructions::Println),
        "stdout" => Ok(Instructions::Stdout),
        "stdoutln" => Ok(Instructions::Stdoutln),
        "stdin" => Ok(Instructions::Stdin),
        "clear_screen" => Ok(Instructions::ClearScreen),
        "break" => Ok(Instructions::Break(0)),
        "access_index" => Ok(Instructions::AccessIndex),
        "to_string" => Ok(Instructions::ToString),
        "to_short" => Ok(Instructions::ToShort),
        "to_integer" => Ok(Instructions::ToInteger),
        "to_long" => Ok(Instructions::ToLong),
        "to_octa" => Ok(Instructions::ToOcta),
        "to_half" => Ok(Instructions::ToHalf),
        "to_float" => Ok(Instructions::ToFloat),
        "to_double" => Ok(Instructions::ToDouble),
        "typeof" => Ok(Instructions::TypeOf),
        "inspect_obj" => Ok(Instructions::InspectObj),
        "inspect_arr" => Ok(Instructions::InspectArr),
        "length" => Ok(Instructions::Length),
        "concat" => Ok(Instructions::Concat),
        "dup" => Ok(Instructions::Dup),
        "swap" => Ok(Instructions::Swap),
        "truncate" => Ok(Instructions::Truncate),
        "shrink" => Ok(Instructions::Shrink),
        "make_obj" => Ok(Instructions::MakeObj(0)),
        "make_array" => Ok(Instructions::MakeArray(0)),
        _ => Err(VMError::InvalidOpcode {
          ip,
          code: "UNKNOWN_OPCODE".into(),
        }),
      };
    }
    if item.is_object() {
      return Instructions::deserialize(item).map_err(|_| VMError::InvalidOpcode {
        ip,
        code: "DESERIALIZE_FAILED".into(),
      });
    }
    let arr = match item.as_array() {
      Some(a) => a,
      None => return Ok(Instructions::Stop),
    };
    let op = arr
      .first()
      .and_then(|v| v.as_str())
      .ok_or_else(|| VMError::InvalidOpcode {
        ip,
        code: "OPCODE_NOT_STRING".into(),
      })?;
    let op_bytes = op.as_bytes();
    let arg1 = arr.get(1);
    let arg2 = arr.get(2);
    match op_bytes {
      b"push" => {
        let val = match arg1 {
          Some(v) => v,
          None => return Ok(Instructions::Stop),
        };
        let value_internal = if let Some(n) = val.as_i64() {
          if n >= i16::MIN as i64 && n <= i16::MAX as i64 {
            Value::Int16(n as i16)
          } else if n >= i32::MIN as i64 && n <= i32::MAX as i64 {
            Value::Int32(n as i32)
          } else {
            Value::Int64(n)
          }
        } else if let Some(f) = val.as_f64() {
          if f.is_nan() {
            Value::NaN
          } else if f == (f as f32) as f64 {
            if f == half::f16::from_f64(f).to_f64() {
              Value::Float16(half::f16::from_f64(f))
            } else {
              Value::Float32(f as f32)
            }
          } else {
            Value::Float64(f)
          }
        } else if let Some(b) = val.as_bool() {
          Value::Bool(b)
        } else if let Some(s) = val.as_str() {
          Value::String(SmolStr::new(s))
        } else if let Some(obj) = val.as_object() {
          let mut map = AHashMap::with_capacity(obj.len());
          for (k, v) in obj {
            map.insert(SmolStr::new(k), Value::from(v.clone()));
          }
          Value::Object(Arc::new(map))
        } else if let Some(arr) = val.as_array() {
          let converted: Vec<Value> = arr.iter().map(|v| Value::from(v.clone())).collect();
          Value::Array(Arc::new(converted))
        } else if val.is_null() {
          Value::Null
        } else {
          Value::Undefined
        };
        Ok(Instructions::Push(value_internal))
      }
      b"add" => Ok(Instructions::Add(map_primitive(arg1))),
      b"addv" => Ok(Instructions::Addv(map_primitive(arg1))),
      b"sub" => Ok(Instructions::Sub(map_primitive(arg1))),
      b"subv" => Ok(Instructions::Subv(map_primitive(arg1))),
      b"mul" => Ok(Instructions::Mul(map_primitive(arg1))),
      b"mulv" => Ok(Instructions::Mulv(map_primitive(arg1))),
      b"div" => Ok(Instructions::Div(map_primitive(arg1))),
      b"divv" => Ok(Instructions::Divv(map_primitive(arg1))),
      b"mod" => Ok(Instructions::Mod(map_primitive(arg1))),
      b"modv" => Ok(Instructions::Modv(map_primitive(arg1))),
      b"shl" => Ok(Instructions::Shl(map_primitive(arg1))),
      b"shlv" => Ok(Instructions::Shlv(map_primitive(arg1))),
      b"shr" => Ok(Instructions::Shr(map_primitive(arg1))),
      b"shrv" => Ok(Instructions::Shrv(map_primitive(arg1))),
      b"ror" => Ok(Instructions::Ror(map_primitive(arg1))),
      b"rorv" => Ok(Instructions::Rorv(map_primitive(arg1))),
      b"rol" => Ok(Instructions::Rol(map_primitive(arg1))),
      b"rolv" => Ok(Instructions::Rolv(map_primitive(arg1))),
      b"sin" => Ok(Instructions::Sin(map_primitive(arg1))),
      b"cos" => Ok(Instructions::Cos(map_primitive(arg1))),
      b"tan" => Ok(Instructions::Tan(map_primitive(arg1))),
      b"sinv" => Ok(Instructions::Sinv(map_primitive(arg1))),
      b"cosv" => Ok(Instructions::Cosv(map_primitive(arg1))),
      b"tanv" => Ok(Instructions::Tanv(map_primitive(arg1))),
      b"asin" => Ok(Instructions::Asin(map_primitive(arg1))),
      b"acos" => Ok(Instructions::Acos(map_primitive(arg1))),
      b"atan" => Ok(Instructions::Atan(map_primitive(arg1))),
      b"atan2" => Ok(Instructions::Atan2(map_primitive(arg1))),
      b"asinv" => Ok(Instructions::Asinv(map_primitive(arg1))),
      b"acosv" => Ok(Instructions::Acosv(map_primitive(arg1))),
      b"atanv" => Ok(Instructions::Atanv(map_primitive(arg1))),
      b"atan2v" => Ok(Instructions::Atan2v(map_primitive(arg1))),
      b"sinh" => Ok(Instructions::Sinh(map_primitive(arg1))),
      b"cosh" => Ok(Instructions::Cosh(map_primitive(arg1))),
      b"tanh" => Ok(Instructions::Tanh(map_primitive(arg1))),
      b"sinhv" => Ok(Instructions::Sinhv(map_primitive(arg1))),
      b"coshv" => Ok(Instructions::Coshv(map_primitive(arg1))),
      b"tanhv" => Ok(Instructions::Tanhv(map_primitive(arg1))),
      b"asinh" => Ok(Instructions::Asinh(map_primitive(arg1))),
      b"acosh" => Ok(Instructions::Acosh(map_primitive(arg1))),
      b"atanh" => Ok(Instructions::Atanh(map_primitive(arg1))),
      b"sqrt" => Ok(Instructions::Sqrt(map_primitive(arg1))),
      b"sqrtv" => Ok(Instructions::Sqrtv(map_primitive(arg1))),
      b"cbrt" => Ok(Instructions::Cbrt(map_primitive(arg1))),
      b"cbrtv" => Ok(Instructions::Cbrtv(map_primitive(arg1))),
      b"neg" => Ok(Instructions::Neg(map_primitive(arg1))),
      b"negv" => Ok(Instructions::Negv(map_primitive(arg1))),
      b"ln" => Ok(Instructions::Ln(map_primitive(arg1))),
      b"lnv" => Ok(Instructions::Lnv(map_primitive(arg1))),
      b"exp" => Ok(Instructions::Exp(map_primitive(arg1))),
      b"expv" => Ok(Instructions::Expv(map_primitive(arg1))),
      b"log2" => Ok(Instructions::Log2(map_primitive(arg1))),
      b"log2v" => Ok(Instructions::Log2v(map_primitive(arg1))),
      b"log10" => Ok(Instructions::Log10(map_primitive(arg1))),
      b"log10v" => Ok(Instructions::Log10v(map_primitive(arg1))),
      b"pow" => Ok(Instructions::Pow(map_primitive(arg1))),
      b"powi" => Ok(Instructions::Powi(map_primitive(arg1))),
      b"powf" => Ok(Instructions::Powf(map_primitive(arg1))),
      b"powv" => Ok(Instructions::Powv(map_primitive(arg1))),
      b"powiv" => Ok(Instructions::Powiv(map_primitive(arg1))),
      b"powfv" => Ok(Instructions::Powfv(map_primitive(arg1))),
      b"gt" => Ok(Instructions::Gt(map_primitive(arg1))),
      b"lt" => Ok(Instructions::Lt(map_primitive(arg1))),
      b"ge" => Ok(Instructions::Ge(map_primitive(arg1))),
      b"le" => Ok(Instructions::Le(map_primitive(arg1))),
      b"eq" => Ok(Instructions::Eq(map_primitive(arg1))),
      b"neq" => Ok(Instructions::Neq(map_primitive(arg1))),
      b"dot" => Ok(Instructions::Dot(map_primitive(arg1))),
      b"cross" => Ok(Instructions::Cross(map_primitive(arg1))),
      b"normalize" => Ok(Instructions::Normalize(map_primitive(arg1))),
      b"and" => Ok(Instructions::And),
      b"or" => Ok(Instructions::Or),
      b"xor" => Ok(Instructions::Xor),
      b"not" => Ok(Instructions::Not),
      b"set" => {
        let s = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "SET_MISSING_ARG".into(),
          })?;
        Ok(Instructions::Set(SmolStr::new(s)))
      }
      b"get" => {
        let s = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "GET_MISSING_ARG".into(),
          })?;
        Ok(Instructions::Get(SmolStr::new(s)))
      }
      b"val" => {
        let s = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "VAL_MISSING_ARG".into(),
          })?;
        Ok(Instructions::Val(SmolStr::new(s)))
      }
      b"access" => {
        let prop = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "ACCESS_MISSING_ARG".into(),
          })?;
        Ok(Instructions::Access(SmolStr::new(prop)))
      }
      b"print" => Ok(Instructions::Print),
      b"println" => Ok(Instructions::Println),
      b"stdout" => Ok(Instructions::Stdout),
      b"stdoutln" => Ok(Instructions::Stdoutln),
      b"stdin" => Ok(Instructions::Stdin),
      b"clear_screen" => Ok(Instructions::ClearScreen),
      b"if_false" => {
        let target = arg1
          .and_then(|v| v.as_u64())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "IF_FALSE_MISSING_TARGET".into(),
          })? as usize;
        Ok(Instructions::IfFalse(target))
      }
      b"jump" => {
        let target = arg1
          .and_then(|v| v.as_u64())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "JUMP_MISSING_TARGET".into(),
          })? as usize;
        Ok(Instructions::Jump(target))
      }
      b"inc" => {
        let s = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "INC_MISSING_VAR".into(),
          })?;
        let num_type = map_num_type(arg2.and_then(|v| v.as_str()), PrimitiveTypes::Dbl);
        Ok(Instructions::Inc(SmolStr::new(s), num_type))
      }
      b"dec" => {
        let s = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "DEC_MISSING_VAR".into(),
          })?;
        let num_type = map_num_type(arg2.and_then(|v| v.as_str()), PrimitiveTypes::Int);
        Ok(Instructions::Dec(SmolStr::new(s), num_type))
      }
      b"func" => {
        let name = SmolStr::new(arg1.and_then(|v| v.as_str()).unwrap_or(""));
        let params = arg2.and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        let start = arr.get(3).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let end = arr.get(4).and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        let mut names: Vec<SmolStr> = Vec::new();
        if let Some(v5) = arr.get(5) {
          if let Some(names_arr) = v5.as_array() {
            for n in names_arr {
              if let Some(s) = n.as_str() {
                names.push(SmolStr::new(s));
              }
            }
          } else if let Some(s) = v5.as_str() {
            names.push(SmolStr::new(s));
          }
        }
        for item in arr.iter().skip(6) {
          if let Some(s) = item.as_str() {
            names.push(SmolStr::new(s));
          }
        }
        Ok(Instructions::Func(name, params, start, end, names))
      }
      b"make_obj" => {
        let count = arg1
          .and_then(|v| v.as_u64())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "COUNT_MISSING_OR_INVALID".into(),
          })? as u32;
        Ok(Instructions::MakeObj(count))
      }
      b"make_array" => {
        let count = arg1
          .and_then(|v| v.as_u64())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "COUNT_MISSING_OR_INVALID".into(),
          })? as u32;
        Ok(Instructions::MakeArray(count))
      }
      b"to_string" => Ok(Instructions::ToString),
      b"to_short" => Ok(Instructions::ToShort),
      b"to_integer" => Ok(Instructions::ToInteger),
      b"to_long" => Ok(Instructions::ToLong),
      b"to_octa" => Ok(Instructions::ToOcta),
      b"to_half" => Ok(Instructions::ToHalf),
      b"to_float" => Ok(Instructions::ToFloat),
      b"to_double" => Ok(Instructions::ToDouble),
      b"dup" => Ok(Instructions::Dup),
      b"swap" => Ok(Instructions::Swap),
      b"truncate" => Ok(Instructions::Truncate),
      b"shrink" => Ok(Instructions::Shrink),
      b"length" => Ok(Instructions::Length),
      b"typeof" => Ok(Instructions::TypeOf),
      b"inspect_obj" => Ok(Instructions::InspectObj),
      b"inspect_arr" => Ok(Instructions::InspectArr),
      b"instantiate" => {
        let class_name = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "INSTANTIATE_MISSING_NAME".into(),
          })?;
        let argc = arg2.and_then(|v| v.as_u64()).unwrap_or(0) as u32;
        Ok(Instructions::Instantiate(SmolStr::new(class_name), argc))
      }
      b"set_prop" => {
        let prop = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "SET_PROP_MISSING_NAME".into(),
          })?;
        Ok(Instructions::SetProp(SmolStr::new(prop)))
      }
      b"import" => {
        let module_name = arg1
          .and_then(|v| v.as_str())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "IMPORT_MISSING_MODULE_NAME".into(),
          })?;
        let idx = arg2
          .and_then(|v| v.as_u64())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "IMPORT_MISSING_INDEX".into(),
          })? as usize;
        Ok(Instructions::Import(SmolStr::new(module_name), idx))
      }
      b"break" => {
        let target = arg1.and_then(|v| v.as_u64()).unwrap_or(0) as usize;
        Ok(Instructions::Jump(target))
      }
      b"access_index" => Ok(Instructions::AccessIndex),
      b"export" => Ok(Instructions::Export(
        arg1.and_then(|v| v.as_str()).unwrap_or("stop").into(),
      )),
      b"return" => Ok(Instructions::Return),
      b"call" => {
        let s = arg1.and_then(|v| v.as_str()).unwrap_or("stop");
        let argc = arg2
          .and_then(|v| v.as_u64())
          .ok_or(VMError::InvalidOpcode {
            ip,
            code: "CALL_MISSING_ARGC".into(),
          })? as u32;
        Ok(Instructions::Call(SmolStr::new(s), argc))
      }
      b"concat" => Ok(Instructions::Concat),
      b"stop" => Ok(Instructions::Stop),
      _ => Err(VMError::InvalidOpcode {
        ip,
        code: "UNKNOWN_OPCODE".into(),
      }),
    }
  }
}
#[cfg(test)]
mod tests {
  use super::*;
  use serde_json::json;
  #[test]
  fn object_form_nested_values_match_owned_deserialization() {
    for input in [
      json!({"push": {"Object": {"nested": {"Array": [{"Int32": 7}, {"String": "hi"}]}}}}),
      json!({"push_object": {"nested": {"Array": [{"Int32": 7}, {"Bool": true}]}}}),
      json!({"push_array": [{"Int32": 3}, {"Array": [{"Bool": false}]}]}),
    ] {
      let expected: Instructions = serde_json::from_value(input.clone()).unwrap();
      assert_eq!(Instructions::from_json_array(&input, 12).unwrap(), expected);
    }
  }
  #[test]
  fn object_form_nested_invalid_values_keep_error_and_index() {
    for input in [
      json!({"push_array": {"nested": [{"value": 7}]}}),
      json!({"push_object": [{"nested": 7}]}),
      json!({"unknown": {"nested": [1, 2]}}),
    ] {
      assert!(
        serde_json::from_value::<Instructions>(input.clone()).is_err(),
        "{input}"
      );
      assert!(matches!(
        Instructions::from_json_array(&input, 12),
        Err(VMError::InvalidOpcode { ip: 12, code }) if code == "DESERIALIZE_FAILED"
      ));
    }
  }
  #[test]
  #[ignore]
  fn bench_object_form_borrowed_against_owned() {
    use std::hint::black_box;
    use std::time::Instant;
    let input =
      json!({"push": {"Object": {"nested": {"Array": [{"Int32": 7}, {"String": "hello"}]}}}});
    let iterations = 100_000;
    let start = Instant::now();
    for _ in 0..iterations {
      black_box(serde_json::from_value::<Instructions>(black_box(input.clone())).unwrap());
    }
    let before = start.elapsed();
    let start = Instant::now();
    for _ in 0..iterations {
      black_box(Instructions::from_json_array(black_box(&input), 0).unwrap());
    }
    eprintln!(
      "object form clone: {before:?}, borrowed: {:?} ({iterations} runs, debug_assertions={})",
      start.elapsed(),
      cfg!(debug_assertions)
    );
  }
  #[test]
  fn test_instruction_round_trip() {
    let json_input = json!(["push", 123]);
    let instr = Instructions::from_json_array(&json_input, 0).unwrap();
    match instr {
      Instructions::Push(Value::Int16(_)) => assert!(true),
      _ => panic!("Wrong data type!"),
    }
  }
  #[test]
  fn test_unknown_opcode_handling() {
    let json_input = json!(["random_nonsense", 1]);
    let result = Instructions::from_json_array(&json_input, 0);
    assert!(result.is_err());
  }
  #[test]
  fn test_subv_instruction() {
    let json_input = json!(["subv", "int"]);
    let instr = Instructions::from_json_array(&json_input, 0).unwrap();
    assert_eq!(instr, Instructions::Subv(PrimitiveTypes::Int));
  }
  #[test]
  fn test_powv_instruction() {
    let json_input = json!(["powv", "lng"]);
    let instr = Instructions::from_json_array(&json_input, 0).unwrap();
    assert_eq!(instr, Instructions::Powv(PrimitiveTypes::Lng));
  }
  #[test]
  fn test_vector_float_power_instructions() {
    for (json_input, expected) in [
      (
        json!(["powiv", "flt"]),
        Instructions::Powiv(PrimitiveTypes::Flt),
      ),
      (
        json!(["powfv", "dbl"]),
        Instructions::Powfv(PrimitiveTypes::Dbl),
      ),
    ] {
      let instr = Instructions::from_json_array(&json_input, 0).unwrap();
      assert_eq!(instr, expected);
    }
  }
  #[test]
  fn test_mulv_and_divv_instructions() {
    for (json_input, expected) in [
      (
        json!(["mulv", "oct"]),
        Instructions::Mulv(PrimitiveTypes::Oct),
      ),
      (
        json!(["divv", "flt"]),
        Instructions::Divv(PrimitiveTypes::Flt),
      ),
    ] {
      assert_eq!(
        Instructions::from_json_array(&json_input, 0).unwrap(),
        expected
      );
    }
  }
  #[test]
  fn test_modv_and_negv_instructions() {
    for (json_input, expected) in [
      (
        json!(["modv", "int"]),
        Instructions::Modv(PrimitiveTypes::Int),
      ),
      (
        json!(["negv", "dbl"]),
        Instructions::Negv(PrimitiveTypes::Dbl),
      ),
    ] {
      assert_eq!(
        Instructions::from_json_array(&json_input, 0).unwrap(),
        expected
      );
    }
  }
}
