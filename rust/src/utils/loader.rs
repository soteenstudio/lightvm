/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::types::instructions::Instructions;
use regex::Regex;
use serde_json::Value;
use std::fmt::Write;
use std::sync::OnceLock;
static RE_IP: OnceLock<Regex> = OnceLock::new();
static RE_TOKEN: OnceLock<Regex> = OnceLock::new();
fn get_re() -> &'static Regex {
  RE_IP.get_or_init(|| Regex::new(r"\s;; IP=(\d+)").unwrap())
}
fn token_re() -> &'static Regex {
  RE_TOKEN.get_or_init(|| Regex::new(r#""([^"\\]|\\.)*"|\S+"#).unwrap())
}
/// Splits statements on `;` and newlines that sit outside a quoted string, so
/// a string argument keeps any separator it contains.
fn split_statements(code: &str) -> Vec<&str> {
  let mut statements = Vec::new();
  let mut start = 0;
  let mut in_quotes = false;
  let mut escaped = false;
  for (index, character) in code.char_indices() {
    if escaped {
      escaped = false;
      continue;
    }
    match character {
      '\\' if in_quotes => escaped = true,
      '"' => in_quotes = !in_quotes,
      ';' | '\n' | '\r' if !in_quotes => {
        statements.push(&code[start..index]);
        start = index + character.len_utf8();
      }
      _ => {}
    }
  }
  statements.push(&code[start..]);
  statements
}
/// Reads one argument token: a quoted token is unescaped like the JSON string
/// `stringify_ltc` emitted, a bare token stays literal.
fn to_value(token: &str) -> Value {
  if token.starts_with('"') && token.ends_with('"') && token.len() >= 2 {
    serde_json::from_str::<String>(token)
      .map(Value::from)
      .unwrap_or_else(|_| Value::from(&token[1..token.len() - 1]))
  } else if let Ok(num) = token.parse::<f64>() {
    Value::from(num)
  } else {
    Value::from(token)
  }
}
pub fn parse_ltc(code: &str) -> Vec<Instructions> {
  let cleaned_code = get_re().replace_all(code, "");
  split_statements(cleaned_code.as_ref())
    .into_iter()
    .map(|s: &str| s.trim())
    .filter(|s: &&str| !s.is_empty())
    .map(|line: &str| {
      let mut tokens = token_re().find_iter(line).map(|m| m.as_str());
      let op = tokens.next().unwrap_or("").to_string();
      let mut args: Vec<Value> = tokens.map(to_value).collect();
      if args.len() < 4 {
        args.resize(4, Value::from(""));
      }
      Instructions::from_parts(op, args)
    })
    .collect()
}
pub fn parse_ltc_to_vec(code: &str) -> Vec<Instructions> {
  let cleaned_code = get_re().replace_all(code, "");
  split_statements(cleaned_code.as_ref())
    .into_iter()
    .map(|s: &str| s.trim())
    .filter(|s: &&str| !s.is_empty())
    .map(|line: &str| {
      let mut tokens = token_re().find_iter(line).map(|m| m.as_str());
      let op = tokens.next().unwrap_or("").to_string();
      let args: Vec<Value> = tokens.map(to_value).collect();
      Instructions::from_parts(op, args)
    })
    .collect()
}
/// Parses LTC into raw token arrays without mapping them to instructions, the
/// shape the toolchain bindings serialize through `parse_ltc_internal`.
pub fn parse_ltc_tokens(code: &str) -> Vec<Vec<Value>> {
  let cleaned_code = get_re().replace_all(code, "");
  split_statements(cleaned_code.as_ref())
    .into_iter()
    .map(|s: &str| s.trim())
    .filter(|s: &&str| !s.is_empty())
    .map(|line: &str| {
      token_re()
        .find_iter(line)
        .map(|m| to_value(m.as_str()))
        .collect()
    })
    .collect()
}
pub fn stringify_ltc(instructions: Vec<Instructions>) -> String {
  let mut result = String::with_capacity(instructions.len() * 40);
  for (i, instr) in instructions.iter().enumerate() {
    if i > 0 {
      result.push('\n');
    }
    let parts = instr.to_parts();
    for (p_idx, part) in parts.iter().enumerate() {
      if p_idx > 0 {
        result.push(' ');
      }
      result.push_str(part);
    }
    let _ = write!(result, "; ;; IP={}", i);
  }
  result
}
#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn parse_ltc_preserves_quoted_escaped_numeric_and_padded_arguments() {
    let parsed = parse_ltc(r#"push "hello world"; push "escaped \"quote\""; push 12.5; stop;"#);
    assert_eq!(parsed.len(), 4);
    assert_eq!(
      parsed[0],
      Instructions::from_parts(
        "push".to_string(),
        vec![
          Value::from("hello world"),
          Value::from(""),
          Value::from(""),
          Value::from(""),
        ],
      )
    );
    assert_eq!(
      parsed[1],
      Instructions::from_parts(
        "push".to_string(),
        vec![
          Value::from(r#"escaped "quote""#),
          Value::from(""),
          Value::from(""),
          Value::from(""),
        ],
      )
    );
    assert_eq!(
      parsed[2],
      Instructions::from_parts(
        "push".to_string(),
        vec![
          Value::from(12.5),
          Value::from(""),
          Value::from(""),
          Value::from(""),
        ],
      )
    );
  }
  #[test]
  fn stringify_ltc_emits_string_arguments_that_parse_ltc_reads_back() {
    let push = |value: &str| {
      Instructions::from_parts(
        "push".to_string(),
        vec![
          Value::from(value),
          Value::from(""),
          Value::from(""),
          Value::from(""),
        ],
      )
    };
    let instructions = vec![
      push("hello world"),
      push("a;b"),
      push(r#"say "hi""#),
      push(r"C:\temp"),
      Instructions::from_parts("println".to_string(), Vec::new()),
      Instructions::from_parts("stop".to_string(), Vec::new()),
    ];
    let text = stringify_ltc(instructions);
    assert!(text.starts_with(r#"push "hello world""#), "{text}");
    assert!(
      text.contains("\nprintln;"),
      "unit opcodes stay unquoted: {text}"
    );
    let parsed = parse_ltc(&text);
    assert_eq!(parsed.len(), 6);
    assert_eq!(parsed[0], push("hello world"));
    assert_eq!(parsed[1], push("a;b"));
    assert_eq!(parsed[2], push(r#"say "hi""#));
    assert_eq!(parsed[3], push(r"C:\temp"));
    let parsed_vec = parse_ltc_to_vec(&text);
    assert_eq!(
      parsed_vec[4],
      Instructions::from_parts("println".to_string(), Vec::new()),
      "a unit opcode must round-trip unquoted"
    );
    assert_eq!(parsed_vec[5], Instructions::Stop);
  }
}
