/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use super::ffi::{fail, guard, into_c_string, read_c_str, read_json, vm_mut};
use crate::interfaces::interface::LightVM;
use crate::modules::vmerror::VMError;
use crate::types::{
  capability::Capability, error_options::ErrorOptions, runtime_config::RuntimeConfig,
  security_config::SecurityConfig, vmconfig::VmConfig,
};
use std::collections::VecDeque;
use std::ffi::c_char;

/// Unescapes a JSON string body, same behavior as the `stringifyLtc` helper
/// of the native interface.
fn unescape(s: &str) -> Option<String> {
  let mut queue: VecDeque<_> = String::from(s).chars().collect();
  let mut out = String::new();
  while let Some(c) = queue.pop_front() {
    if c != '\\' {
      out.push(c);
      continue;
    }
    match queue.pop_front() {
      Some('b') => out.push('\u{0008}'),
      Some('f') => out.push('\u{000C}'),
      Some('n') => out.push('\n'),
      Some('r') => out.push('\r'),
      Some('t') => out.push('\t'),
      Some('\'') => out.push('\''),
      Some('\"') => out.push('\"'),
      Some('\\') => out.push('\\'),
      Some('u') => out.push(unescape_unicode(&mut queue)?),
      Some('x') => out.push(unescape_byte(&mut queue)?),
      Some(c) if c.is_ascii_digit() && c != '8' && c != '9' => {
        out.push(unescape_octal(c, &mut queue)?)
      }
      _ => return None,
    }
  }
  Some(out)
}
fn unescape_unicode(queue: &mut VecDeque<char>) -> Option<char> {
  let mut s = String::new();
  for _ in 0..4 {
    s.push(queue.pop_front()?);
  }
  let u = u32::from_str_radix(&s, 16).ok()?;
  char::from_u32(u)
}
fn unescape_byte(queue: &mut VecDeque<char>) -> Option<char> {
  let mut s = String::new();
  for _ in 0..2 {
    s.push(queue.pop_front()?);
  }
  let u = u32::from_str_radix(&s, 16).ok()?;
  char::from_u32(u)
}
fn unescape_octal(c: char, queue: &mut VecDeque<char>) -> Option<char> {
  if c <= '3'
    && let Some(a) = queue.front().copied()
    && let Some(b) = queue.get(1).copied()
    && a.is_digit(8)
    && b.is_digit(8)
  {
    let mut s = String::new();
    s.push(c);
    s.push(a);
    s.push(b);
    if let Ok(u) = u32::from_str_radix(&s, 8)
      && let Some(ch) = char::from_u32(u)
    {
      queue.pop_front();
      queue.pop_front();
      return Some(ch);
    }
  }
  let mut s = String::new();
  s.push(c);
  s.push(queue.pop_front()?);
  let u = u32::from_str_radix(&s, 8).ok()?;
  char::from_u32(u)
}

/// Optimizes raw JSON bytecode using the settings of the VM and returns it as
/// JSON text. Same as `tools().optimizeBytecode` in the TS interface.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_tools_optimize_bytecode(
  vm: *mut LightVM,
  input: *const c_char,
) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let Some(vm) = vm_mut(vm) else {
      return std::ptr::null_mut();
    };
    let result = read_json(input).and_then(|mut bytecode| {
      if let Some(raw) = bytecode.as_str() {
        bytecode = serde_json::from_str(raw).map_err(|error| {
          VMError::SystemError(format!("Failed to parse JSON string: {}", error).into())
        })?;
      }
      let tools = vm.tools();
      let mut caps = Vec::new();
      if tools.can_control {
        caps.push(Capability::Control);
      }
      if tools.can_debug {
        caps.push(Capability::Debug);
      }
      let config = VmConfig {
        caps,
        security_config: Some(SecurityConfig {
          time_budget: tools.time_budget,
          ..Default::default()
        }),
        runtime_config: Some(RuntimeConfig {
          nightly: tools.nightly,
        }),
        error_options: Some(ErrorOptions {
          backtrace: tools.backtrace,
          explain: tools.explain,
          hint: tools.hint,
          diagnostic_links: tools.diagnostic_links,
        }),
      };
      let mut optimizer = LightVM::new(config);
      optimizer
        .optimize_bytecode_internal(bytecode)
        .map_err(|error| VMError::SystemError(error.to_string().into()))
    });
    match result {
      Ok(text) => into_c_string(text),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Converts raw JSON bytecode into a readable LTC assembly string.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_tools_stringify_ltc(input: *const c_char) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    let result = read_json(input).and_then(LightVM::stringify_ltc_internal);
    match result {
      Ok(text) => into_c_string(unescape(&text).unwrap_or(text)),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Parses LTC code and returns the instructions as a JSON string.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_tools_parse_ltc(code: *const c_char) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    match read_c_str(code).and_then(LightVM::parse_ltc_internal) {
      Ok(text) => into_c_string(text),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
/// Parses an LTC string into a JSON array.
#[unsafe(no_mangle)]
pub extern "C" fn lightvm_tools_parse_ltc_array(code: *const c_char) -> *mut c_char {
  guard(std::ptr::null_mut(), || {
    match read_c_str(code).and_then(LightVM::parse_ltc_array_internal) {
      Ok(text) => into_c_string(text),
      Err(error) => fail(error, std::ptr::null_mut()),
    }
  })
}
