/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

//! Line-level parser for the GAS subset emitted by the AArch64 code generator
//! and by `libs/runtime.s`. The parser only structures the text; sizing and
//! encoding happen in the two-pass encoder.

/// A single parsed statement. Instructions keep their operands as raw strings
/// so the encoder can interpret them per mnemonic.
pub(crate) enum Stmt {
  /// `name:`
  Label(String),
  /// `mnemonic op1, op2, ...`
  Instr(String, Vec<String>),
  /// `.ascii "..."` / `.asciz "..."` with escapes already decoded.
  Ascii(Vec<u8>),
  /// `.space N`
  Space(usize),
  /// `.balign N` / `.align N` (power of two): pad with zeros.
  Align(usize),
  /// `.hword` / `.word` / `.quad` / `.octa` items (numeric or symbolic).
  Num { width: usize, items: Vec<NumItem> },
  /// `.text` / `.section .text`: subsequent instructions go to the text
  /// stream (padded to a word boundary like GAS).
  Text,
  /// `.data` / `.bss` / `.section <other>` (`.rodata`, ...): subsequent
  /// data goes to the data stream.
  Data,
  /// Directives that do not affect layout (`.global`, `.type`, ...).
  Ignored,
}

pub(crate) enum NumItem {
  Int(i128),
  Sym(String),
}

#[derive(Debug)]
pub(crate) struct ParseError {
  pub line: usize,
  pub message: String,
}

impl std::fmt::Display for ParseError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    write!(f, "line {}: {}", self.line, self.message)
  }
}

/// Splits `source` into statements, stripping `/* ... */` block comments and
/// `//` line comments (outside string literals) and validating directives.
pub(crate) fn parse(source: &str) -> Result<Vec<Stmt>, ParseError> {
  let source = mask_block_comments(source);
  let mut stmts = Vec::new();
  for (idx, raw_line) in source.lines().enumerate() {
    let line_no = idx + 1;
    let mut rest = strip_comment(raw_line).trim();
    // One line may hold a label plus its directive/instruction
    // (`rt_c_int: .asciz "..."`), so loop until the line is consumed.
    while !rest.is_empty() {
      let (token, tail) = split_first_token(rest);
      let stmt = if let Some(name) = token.strip_suffix(':') {
        if name.is_empty() || !is_label_char(name) {
          return Err(ParseError {
            line: line_no,
            message: format!("invalid label '{}'", name),
          });
        }
        rest = tail.trim();
        Stmt::Label(name.to_string())
      } else if token.starts_with('.') {
        rest = "";
        parse_directive(&rest_of(token, tail), line_no)?
      } else {
        rest = "";
        let ops = if tail.is_empty() {
          Vec::new()
        } else {
          split_operands(tail)
        };
        Stmt::Instr(token.to_ascii_lowercase(), ops)
      };
      stmts.push(stmt);
    }
  }
  Ok(stmts)
}

/// Rejoins a directive token with its operands (`".asciz"` + `"\"a\""`).
fn rest_of(token: &str, tail: &str) -> String {
  if tail.is_empty() {
    token.to_string()
  } else {
    format!("{} {}", token, tail)
  }
}

fn is_label_char(name: &str) -> bool {
  name
    .chars()
    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '.' || c == '$')
}

/// Replaces every `/* ... */` region with spaces so line numbers survive and
/// the content is skipped. String literals are respected.
fn mask_block_comments(source: &str) -> String {
  let bytes = source.as_bytes();
  let mut out = String::with_capacity(source.len());
  let mut i = 0;
  let mut in_string = false;
  let mut escaped = false;
  while i < bytes.len() {
    if in_string {
      if escaped {
        escaped = false;
      } else if bytes[i] == b'\\' {
        escaped = true;
      } else if bytes[i] == b'"' {
        in_string = false;
        out.push('"');
        i += 1;
        continue;
      }
      let ch = source[i..].chars().next().unwrap_or('\0');
      out.push(ch);
      i += ch.len_utf8();
      continue;
    }
    if bytes[i] == b'"' {
      in_string = true;
      out.push('"');
      i += 1;
      continue;
    }
    if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
      let mut j = i + 2;
      while j + 1 < bytes.len() && !(bytes[j] == b'*' && bytes[j + 1] == b'/') {
        // Preserve newlines so diagnostics keep pointing at real lines.
        out.push(if bytes[j] == b'\n' { '\n' } else { ' ' });
        j += 1;
      }
      // Consume the terminator (or the rest of the file if unterminated).
      i = if j + 1 < bytes.len() {
        j + 2
      } else {
        bytes.len()
      };
      continue;
    }
    let ch = source[i..].chars().next().unwrap_or('\0');
    out.push(ch);
    i += ch.len_utf8();
  }
  out
}

fn split_first_token(line: &str) -> (&str, &str) {
  match line.find(char::is_whitespace) {
    Some(pos) => (&line[..pos], line[pos..].trim()),
    None => (line, ""),
  }
}

/// Splits operands on top-level commas (commas inside `[...]` group with the
/// memory operand they belong to, and a post-index `, #imm` after `]` stays
/// attached to the memory operand it modifies).
fn split_operands(rest: &str) -> Vec<String> {
  let mut ops = Vec::new();
  let mut depth = 0usize;
  let mut start = 0usize;
  for (i, c) in rest.char_indices() {
    match c {
      '[' => depth += 1,
      ']' => depth = depth.saturating_sub(1),
      ',' if depth == 0 => {
        if rest[..i].trim_end().ends_with(']') {
          continue;
        }
        ops.push(rest[start..i].trim().to_string());
        start = i + 1;
      }
      _ => {}
    }
  }
  ops.push(rest[start..].trim().to_string());
  ops
}

/// Removes a trailing `//` comment while respecting string literals.
fn strip_comment(line: &str) -> &str {
  let bytes = line.as_bytes();
  let mut in_string = false;
  let mut escaped = false;
  let mut i = 0;
  while i < bytes.len() {
    let c = bytes[i];
    if in_string {
      if escaped {
        escaped = false;
      } else if c == b'\\' {
        escaped = true;
      } else if c == b'"' {
        in_string = false;
      }
    } else if c == b'"' {
      in_string = true;
    } else if c == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
      return &line[..i];
    }
    i += 1;
  }
  line
}

fn parse_directive(line: &str, line_no: usize) -> Result<Stmt, ParseError> {
  let err = |message: &str| ParseError {
    line: line_no,
    message: message.to_string(),
  };
  let (name, rest) = split_first_token(line);
  match name {
    ".ascii" | ".asciz" => {
      let mut bytes = decode_string(rest).ok_or_else(|| err("malformed string literal"))?;
      if name == ".asciz" {
        bytes.push(0);
      }
      Ok(Stmt::Ascii(bytes))
    }
    ".space" | ".zero" => {
      let size: usize = rest
        .trim()
        .parse()
        .map_err(|_| err("invalid .space size"))?;
      Ok(Stmt::Space(size))
    }
    ".balign" => {
      let align: usize = rest
        .trim()
        .parse()
        .map_err(|_| err("invalid .balign value"))?;
      if align == 0 || !align.is_power_of_two() {
        return Err(err(".balign value must be a power of two"));
      }
      Ok(Stmt::Align(align))
    }
    ".align" | ".p2align" => {
      // On AArch64 GAS, `.align n` means alignment of 2^n bytes.
      let exp: u32 = rest
        .trim()
        .split(',')
        .next()
        .unwrap_or("")
        .trim()
        .parse()
        .map_err(|_| err("invalid .align value"))?;
      if exp > 16 {
        return Err(err(".align value out of range"));
      }
      Ok(Stmt::Align(1usize << exp))
    }
    ".hword" | ".word" | ".quad" | ".octa" => {
      let width = match name {
        ".hword" => 2,
        ".word" => 4,
        ".quad" => 8,
        _ => 16,
      };
      let mut items = Vec::new();
      for item in split_operands(rest) {
        let item = item.trim();
        if item.is_empty() {
          return Err(err("empty numeric directive item"));
        }
        if let Some(value) = parse_int(item) {
          items.push(NumItem::Int(value));
        } else if is_label_char(item) {
          items.push(NumItem::Sym(item.to_string()));
        } else {
          return Err(err(&format!("invalid numeric directive item '{}'", item)));
        }
      }
      Ok(Stmt::Num { width, items })
    }
    ".global" | ".globl" | ".type" => Ok(Stmt::Ignored),
    ".data" | ".bss" => Ok(Stmt::Data),
    // Instruction streams must stay word-aligned and contiguous: switching
    // back to text pads like GAS does, everything that is not text is
    // collected in the data stream so it can never interrupt execution.
    ".text" => Ok(Stmt::Text),
    ".section" => {
      if rest.split(',').next().unwrap_or("").trim() == ".text" {
        Ok(Stmt::Text)
      } else {
        Ok(Stmt::Data)
      }
    }
    _ => Err(err(&format!("unknown directive '{}'", name))),
  }
}

/// Parses a decimal / `0x` / negative integer literal.
pub(crate) fn parse_int(text: &str) -> Option<i128> {
  let text = text.trim();
  let (negative, body) = match text.strip_prefix('-') {
    Some(body) => (true, body),
    None => (false, text.strip_prefix('+').unwrap_or(text)),
  };
  let value = if let Some(hex) = body.strip_prefix("0x").or_else(|| body.strip_prefix("0X")) {
    i128::from_str_radix(hex, 16).ok()?
  } else if let Some(bin) = body.strip_prefix("0b").or_else(|| body.strip_prefix("0B")) {
    i128::from_str_radix(bin, 2).ok()?
  } else {
    body.parse::<i128>().ok()?
  };
  Some(if negative { -value } else { value })
}

/// Decodes a GAS string literal including `\\`, `\"`, `\n`, `\r`, `\t` and
/// octal escapes such as `\033`.
fn decode_string(text: &str) -> Option<Vec<u8>> {
  let text = text.trim();
  if text.len() < 2 || !text.starts_with('"') || !text.ends_with('"') {
    return None;
  }
  let inner = &text[1..text.len() - 1];
  let bytes = inner.as_bytes();
  let mut out = Vec::with_capacity(bytes.len());
  let mut i = 0;
  while i < bytes.len() {
    let c = bytes[i];
    if c != b'\\' {
      out.push(c);
      i += 1;
      continue;
    }
    i += 1;
    if i >= bytes.len() {
      return None;
    }
    let esc = bytes[i];
    i += 1;
    match esc {
      b'n' => out.push(b'\n'),
      b'r' => out.push(b'\r'),
      b't' => out.push(b'\t'),
      b'0'..=b'7' => {
        let mut value = u32::from(esc - b'0');
        let mut digits = 1;
        while digits < 3 && i < bytes.len() && (b'0'..=b'7').contains(&bytes[i]) {
          value = value * 8 + u32::from(bytes[i] - b'0');
          i += 1;
          digits += 1;
        }
        if value > 0xFF {
          return None;
        }
        out.push(value as u8);
      }
      other => out.push(other),
    }
  }
  Some(out)
}

#[cfg(test)]
mod tests {
  use super::*;

  #[test]
  fn strips_comments_outside_string_literals() {
    assert_eq!(strip_comment("    ret // done"), "    ret ");
    assert_eq!(
      strip_comment("    .asciz \"http://x\" // trailing"),
      "    .asciz \"http://x\" "
    );
  }

  #[test]
  fn splits_memory_operands_with_inner_commas() {
    let ops = split_operands("x9, [sp, #8]");
    assert_eq!(ops, vec!["x9", "[sp, #8]"]);
    // Post-index immediate stays attached to its memory operand.
    let ops = split_operands("x9, [x19, #-16], #16");
    assert_eq!(ops, vec!["x9", "[x19, #-16], #16"]);
    let ops = split_operands("xzr, xzr, [x9], #16");
    assert_eq!(ops, vec!["xzr", "xzr", "[x9], #16"]);
  }

  #[test]
  fn decodes_octal_and_plain_escapes() {
    assert_eq!(decode_string("\"\\033[H\""), Some(vec![0x1b, b'[', b'H']));
    assert_eq!(decode_string("\"a\\nb\""), Some(vec![b'a', b'\n', b'b']));
    assert_eq!(decode_string("\"q\\\"q\""), Some(vec![b'q', b'"', b'q']));
  }

  #[test]
  fn parses_numeric_directive_items() {
    assert_eq!(parse_int("-12"), Some(-12));
    assert_eq!(parse_int("0x10"), Some(16));
    assert_eq!(parse_int("65535"), Some(65535));
  }

  #[test]
  fn parses_label_and_directive_on_one_line() {
    let stmts = parse("rt_c_int:  .asciz \"\\033[32m\"\nmain:\n    ret\n").unwrap();
    assert!(matches!(&stmts[0], Stmt::Label(name) if name == "rt_c_int"));
    assert!(matches!(&stmts[1], Stmt::Ascii(bytes) if bytes == &[0x1b, b'[', b'3', b'2', b'm', 0]));
    assert!(matches!(&stmts[2], Stmt::Label(name) if name == "main"));
    assert!(matches!(&stmts[3], Stmt::Instr(m, _) if m == "ret"));
  }

  #[test]
  fn masks_block_comments_while_preserving_lines() {
    let source = "/*\n * http://license\n */\nret\n";
    let stmts = parse(source).unwrap();
    assert_eq!(stmts.len(), 1);
  }
}
