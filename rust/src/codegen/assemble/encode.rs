/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

//! Two-pass AArch64 encoder for the GAS subset used by the code generator
//! and `libs/runtime.s`. Every instruction is exactly four bytes, so pass one
//! only needs label addresses; pass two resolves branches and emits words.

use super::parse::{NumItem, Stmt, parse_int};
use std::collections::HashMap;

pub(crate) struct Program {
  pub bytes: Vec<u8>,
  pub entry: usize,
}

const INSTR_SIZE: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
// Register mnemonics (WSP/XZR/WZR) follow the AArch64 naming.
#[allow(clippy::upper_case_acronyms)]
enum Reg {
  X(u8),
  W(u8),
  D(u8),
  SP,
  WSP,
  XZR,
  WZR,
}

impl Reg {
  fn parse(text: &str) -> Result<Reg, String> {
    let text = text.trim();
    match text {
      "sp" => return Ok(Reg::SP),
      "wsp" => return Ok(Reg::WSP),
      "xzr" => return Ok(Reg::XZR),
      "wzr" => return Ok(Reg::WZR),
      _ => {}
    }
    let (kind, rest) = text.split_at(1);
    let index: u8 = rest
      .parse()
      .map_err(|_| format!("invalid register '{}'", text))?;
    match kind {
      "x" if index < 31 => Ok(Reg::X(index)),
      "w" if index < 31 => Ok(Reg::W(index)),
      "d" if index < 32 => Ok(Reg::D(index)),
      _ => Err(format!("invalid register '{}'", text)),
    }
  }

  fn idx(self) -> u32 {
    match self {
      Reg::X(i) | Reg::W(i) | Reg::D(i) => u32::from(i),
      Reg::SP | Reg::WSP | Reg::XZR | Reg::WZR => 31,
    }
  }

  /// 1 for 64-bit (X / SP / XZR), 0 for 32-bit (W / WSP / WZR).
  fn sf(self) -> u32 {
    match self {
      Reg::W(_) | Reg::WSP | Reg::WZR => 0,
      _ => 1,
    }
  }

  fn is_vec(self) -> bool {
    matches!(self, Reg::D(_))
  }
}

struct Mem {
  base: Reg,
  offset: i64,
  /// `Some(imm)` for the post-index form `[rn], #imm`.
  post: Option<i64>,
}

fn parse_imm(text: &str) -> Result<i64, String> {
  let text = text.trim();
  let body = text.strip_prefix('#').unwrap_or(text);
  parse_int(body)
    .and_then(|v| i64::try_from(v).ok())
    .ok_or_else(|| format!("invalid immediate '{}'", text))
}

fn parse_mem(text: &str) -> Result<Mem, String> {
  let text = text.trim();
  if !text.starts_with('[') {
    return Err(format!("expected memory operand, got '{}'", text));
  }
  let close = text
    .find(']')
    .ok_or_else(|| format!("unterminated memory operand '{}'", text))?;
  let inner = &text[1..close];
  let tail = text[close + 1..].trim();
  let post = if tail.is_empty() {
    None
  } else {
    let rest = tail
      .strip_prefix(',')
      .ok_or_else(|| format!("unexpected text after memory operand '{}'", text))?;
    Some(parse_imm(rest)?)
  };
  let mut parts = inner.split(',').map(str::trim);
  let base = Reg::parse(parts.next().unwrap_or(""))?;
  let offset = match parts.next() {
    Some(text) if !text.is_empty() => parse_imm(text)?,
    _ => 0,
  };
  if parts.next().is_some() {
    return Err(format!("malformed memory operand '{}'", text));
  }
  Ok(Mem { base, offset, post })
}

fn label_target(symbols: &HashMap<String, usize>, name: &str) -> Result<usize, String> {
  symbols
    .get(name)
    .copied()
    .ok_or_else(|| format!("undefined label '{}'", name))
}

fn branch26(mnemonic: &str, base: u32, pc: usize, target: usize) -> Result<u32, String> {
  let delta = target as i64 - pc as i64;
  if delta % 4 != 0 || !(-0x800_0000..0x800_0000).contains(&delta) {
    return Err(format!("{} target out of range", mnemonic));
  }
  Ok(base | (((delta >> 2) as u32) & 0x03FF_FFFF))
}

fn branch19(base: u32, pc: usize, target: usize) -> Result<u32, String> {
  let delta = target as i64 - pc as i64;
  if delta % 4 != 0 || !(-0x10_0000..0x10_0000).contains(&delta) {
    return Err("branch target out of range".to_string());
  }
  Ok(base | ((((delta >> 2) as u32) & 0x7FFFF) << 5))
}

fn cond_code(name: &str) -> Result<u32, String> {
  let code = match name {
    "eq" => 0,
    "ne" => 1,
    "cs" | "hs" => 2,
    "cc" | "lo" => 3,
    "mi" => 4,
    "pl" => 5,
    "vs" => 6,
    "vc" => 7,
    "hi" => 8,
    "ls" => 9,
    "ge" => 10,
    "lt" => 11,
    "gt" => 12,
    "le" => 13,
    "al" => 14,
    "nv" => 15,
    other => return Err(format!("unknown condition '.{}'", other)),
  };
  Ok(code)
}

fn add_sub_imm(sf: u32, op: u32, s: u32, rd: u32, rn: u32, imm: i64) -> Result<u32, String> {
  if imm < 0 {
    // `add rd, rn, #-N` is exactly `sub rd, rn, #N` (and vice versa), which
    // also keeps the immediate inside the 12-bit unsigned field.
    if imm == i64::MIN {
      return Err("immediate out of range for this instruction".to_string());
    }
    return add_sub_imm(sf, 1 - op, s, rd, rn, -imm);
  }
  if imm > 0xFFF {
    return Err(format!("immediate {} does not fit in 12 bits", imm));
  }
  Ok((sf << 31) | (op << 30) | (s << 29) | (0b100010 << 23) | ((imm as u32) << 10) | (rn << 5) | rd)
}

fn add_sub_reg(sf: u32, op: u32, s: u32, rd: u32, rn: u32, rm: u32) -> u32 {
  (sf << 31) | (op << 30) | (s << 29) | (0b01011 << 24) | (rm << 16) | (rn << 5) | rd
}

/// Encodes `mov rd, #imm` as MOVZ, MOVN or a logical (bitmask) immediate.
fn mov_imm(rd: Reg, imm: i64) -> Result<u32, String> {
  let sf = rd.sf();
  let bits = if sf == 1 {
    imm as u64
  } else {
    (imm as u32) as u64
  };
  // MOVZ when only one 16-bit chunk is non-zero.
  for hw in 0..4u32 {
    let shift = 16 * hw;
    let chunk = (bits >> shift) & 0xFFFF;
    if bits == (chunk << shift) && chunk <= 0xFFFF {
      if sf == 0 && shift > 32 {
        break;
      }
      return Ok(mov_wide(sf, 0b10, hw, chunk as u32, rd.idx()));
    }
  }
  // MOVN when the inverted value fits one chunk.
  let inverted = !bits;
  for hw in 0..4u32 {
    let shift = 16 * hw;
    let chunk = (inverted >> shift) & 0xFFFF;
    if inverted == (chunk << shift) {
      if sf == 0 && shift > 32 {
        break;
      }
      return Ok(mov_wide(sf, 0b00, hw, chunk as u32, rd.idx()));
    }
  }
  // Otherwise fall back to a bitmask immediate if the value is encodable.
  encode_logical_imm(bits, sf == 1)
    .map(|(n, immr, imms)| {
      (sf << 31)
        | (0b100100 << 23)
        | (n << 22)
        | (immr << 16)
        | (imms << 10)
        | (rd.idx() << 5)
        | rd.idx()
    })
    .ok_or_else(|| format!("immediate {} cannot be encoded in a single mov", imm))
}

fn mov_wide(sf: u32, opc: u32, hw: u32, imm16: u32, rd: u32) -> u32 {
  (sf << 31) | (opc << 29) | (0b100101 << 23) | (hw << 21) | (imm16 << 5) | rd
}

/// Encodes a 64/32-bit value as ARM bitmask immediate `(N, immr, imms)`.
/// The search mirrors the architectural decode: an element size `esz` whose
/// repeated run of ones (rotated right) reproduces the value.
fn encode_logical_imm(bits: u64, is64: bool) -> Option<(u32, u32, u32)> {
  let max_esz = if is64 { 64 } else { 32 };
  let mut esz = 4usize;
  while esz <= max_esz {
    let mask = if esz == 64 {
      u64::MAX
    } else {
      (1u64 << esz) - 1
    };
    let chunk = bits & mask;
    // The value must be the element repeated across the register.
    let mut repeated = 0u64;
    let reps = 64 / esz;
    for i in 0..reps {
      repeated |= chunk << (esz * i);
    }
    if repeated == bits {
      // Find rotation r and run length k with rotl(chunk, r) == (1 << k) - 1.
      for r in 0..esz {
        let rotated = if r == 0 {
          chunk
        } else {
          (chunk << r) | (chunk >> (esz - r))
        };
        if rotated == 0 {
          continue;
        }
        let k = rotated.count_ones() as usize;
        if rotated == (1u64 << k) - 1 && k <= esz {
          let (n, imms_base) = match esz {
            64 => (1u32, 0u32),
            32 => (0, 0),
            16 => (0, 32),
            8 => (0, 48),
            _ => (0, 56),
          };
          let imms = imms_base + (k as u32 - 1);
          return Some((n, r as u32, imms));
        }
      }
    }
    esz *= 2;
  }
  None
}

fn logical_imm_or_reg(sf: u32, opc: u32, rd: u32, rn: u32, rhs: &str) -> Result<u32, String> {
  if rhs.trim_start().starts_with('#') {
    let imm = parse_imm(rhs)?;
    let bits = if sf == 1 {
      imm as u64
    } else {
      (imm as u32) as u64
    };
    let (n, immr, imms) = encode_logical_imm(bits, sf == 1)
      .ok_or_else(|| format!("immediate '{}' is not a valid bitmask immediate", rhs))?;
    Ok(
      (sf << 31)
        | (opc << 29)
        | (0b100100 << 23)
        | (n << 22)
        | (immr << 16)
        | (imms << 10)
        | (rn << 5)
        | rd,
    )
  } else {
    let rm = Reg::parse(rhs)?;
    if rm.sf() != sf || rm.is_vec() {
      return Err(format!("register class mismatch in '{}'", rhs));
    }
    Ok((sf << 31) | (opc << 29) | (0b01010 << 24) | (rm.idx() << 16) | (rn << 5) | rd)
  }
}

fn shift_imm(sf: u32, kind: &str, amount: u32, rd: u32, rn: u32) -> Result<u32, String> {
  let bound = if sf == 1 { 64 } else { 32 };
  if amount >= bound {
    return Err(format!("shift amount {} out of range", amount));
  }
  let (immr, imms) = match kind {
    "lsl" => ((bound - amount) % bound, bound - 1 - amount),
    "lsr" => (amount, bound - 1),
    "asr" => (amount, bound - 1),
    other => return Err(format!("unknown shift '{}'", other)),
  };
  // UBFM for lsl/lsr, SBFM for asr.
  let opc = if kind == "asr" { 0b00 } else { 0b10 };
  let base = (sf << 31) | (opc << 29) | (0b100110 << 23) | (sf << 22);
  Ok(base | (immr << 16) | (imms << 10) | (rn << 5) | rd)
}

fn load_store_size(rt: Reg, byte: bool) -> Result<(u32, u32, u32), String> {
  // Returns (size, opc, element bytes) for the GPR/byte unsigned encodings.
  if byte {
    return Ok((0b00, 0b01, 1));
  }
  match rt {
    Reg::X(_) => Ok((0b11, 0b01, 8)),
    Reg::W(_) => Ok((0b10, 0b01, 4)),
    Reg::D(_) => Ok((0b11, 0b01, 8)),
    _ => Err(format!("invalid load/store register '{:?}'", rt)),
  }
}

fn encode_instr(
  mnemonic: &str,
  ops: &[String],
  symbols: &HashMap<String, usize>,
  pc: usize,
) -> Result<u32, String> {
  let need = |n: usize| -> Result<(), String> {
    if ops.len() != n {
      return Err(format!(
        "'{}' expects {} operand(s), got {}",
        mnemonic,
        n,
        ops.len()
      ));
    }
    Ok(())
  };
  let reg_at = |i: usize| Reg::parse(&ops[i]);
  let imm_at = |i: usize| parse_imm(&ops[i]);

  match mnemonic {
    "mov" => {
      need(2)?;
      let rd = reg_at(0)?;
      let rhs = ops[1].trim();
      if rhs.starts_with('#') {
        return mov_imm(rd, imm_at(1)?);
      }
      let rm = Reg::parse(rhs)?;
      if rm.is_vec() || rd.is_vec() {
        return Err("vector mov is not supported".to_string());
      }
      if matches!(rd, Reg::SP | Reg::WSP) || matches!(rm, Reg::SP | Reg::WSP) {
        // MOV to/from SP is an ADD with a zero immediate.
        let sf = if rd == Reg::WSP || rm == Reg::WSP {
          0
        } else {
          1
        };
        return add_sub_imm(sf, 0, 0, rd.idx(), rm.idx(), 0);
      }
      if rd.sf() != rm.sf() {
        return Err(format!(
          "register class mismatch in mov '{}', '{}'",
          ops[0], rhs
        ));
      }
      Ok((rd.sf() << 31) | (0b01 << 29) | (0b01010 << 24) | (rm.idx() << 16) | (31 << 5) | rd.idx())
    }
    "movz" | "movk" | "movn" => {
      if !(2..=3).contains(&ops.len()) {
        return Err(format!("'{}' expects 2 or 3 operands", mnemonic));
      }
      let rd = reg_at(0)?;
      let imm = imm_at(1)?;
      if !(0..=0xFFFF).contains(&imm) {
        return Err(format!("immediate {} does not fit in 16 bits", imm));
      }
      let mut hw = 0u32;
      if ops.len() == 3 {
        let shift = ops[2].trim();
        let amount: u32 = shift
          .trim_start_matches("lsl")
          .trim()
          .trim_start_matches('#')
          .parse()
          .map_err(|_| format!("invalid shift '{}'", shift))?;
        if !amount.is_multiple_of(16) || amount > 48 {
          return Err(format!("invalid mov wide shift '{}'", shift));
        }
        hw = amount / 16;
      }
      let opc = match mnemonic {
        "movz" => 0b10,
        "movk" => 0b11,
        _ => 0b00,
      };
      Ok(mov_wide(rd.sf(), opc, hw, imm as u32, rd.idx()))
    }
    "add" | "sub" | "adds" | "subs" => {
      need(3)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      let (op, s) = match mnemonic {
        "add" => (0, 0),
        "sub" => (1, 0),
        "adds" => (0, 1),
        _ => (1, 1),
      };
      let rhs = ops[2].trim();
      if rhs.starts_with('#') {
        if rd.is_vec() || rn.is_vec() {
          return Err("vector arithmetic is not supported".to_string());
        }
        if rn.sf() != rd.sf() {
          return Err("register class mismatch".to_string());
        }
        add_sub_imm(rd.sf(), op, s, rd.idx(), rn.idx(), imm_at(2)?)
      } else {
        let rm = Reg::parse(rhs)?;
        if rm.sf() != rd.sf() || rn.sf() != rd.sf() || rd.is_vec() {
          return Err("register class mismatch".to_string());
        }
        Ok(add_sub_reg(rd.sf(), op, s, rd.idx(), rn.idx(), rm.idx()))
      }
    }
    "neg" => {
      need(2)?;
      let rd = reg_at(0)?;
      let rm = reg_at(1)?;
      if rd.sf() != rm.sf() {
        return Err("register class mismatch".to_string());
      }
      Ok(add_sub_reg(rd.sf(), 1, 0, rd.idx(), 31, rm.idx()))
    }
    "adc" | "adcs" | "sbc" | "sbcs" => {
      need(3)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      let rm = Reg::parse(&ops[2])?;
      if rd.sf() != rn.sf() || rd.sf() != rm.sf() {
        return Err("register class mismatch".to_string());
      }
      let (op, s) = match mnemonic {
        "adc" => (0, 0),
        "adcs" => (0, 1),
        "sbc" => (1, 0),
        _ => (1, 1),
      };
      Ok(
        (rd.sf() << 31)
          | (op << 30)
          | (s << 29)
          | (0b11010000 << 21)
          | (rm.idx() << 16)
          | (rn.idx() << 5)
          | rd.idx(),
      )
    }
    "mul" | "madd" | "msub" => {
      let expected = if mnemonic == "mul" { 3 } else { 4 };
      need(expected)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      let rm = reg_at(2)?;
      if rd.sf() != rn.sf() || rd.sf() != rm.sf() || rd.is_vec() {
        return Err("register class mismatch".to_string());
      }
      let (ra, o0) = if mnemonic == "msub" {
        let ra = reg_at(3)?;
        if ra.sf() != rd.sf() {
          return Err("register class mismatch".to_string());
        }
        (ra.idx(), 1u32)
      } else if mnemonic == "madd" {
        let ra = reg_at(3)?;
        if ra.sf() != rd.sf() {
          return Err("register class mismatch".to_string());
        }
        (ra.idx(), 0u32)
      } else {
        (31, 0u32)
      };
      Ok(
        (rd.sf() << 31)
          | (0b0011011 << 24)
          | (rm.idx() << 16)
          | (o0 << 15)
          | (ra << 10)
          | (rn.idx() << 5)
          | rd.idx(),
      )
    }
    "sdiv" | "udiv" => {
      need(3)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      let rm = reg_at(2)?;
      if rd.sf() != rn.sf() || rd.sf() != rm.sf() {
        return Err("register class mismatch".to_string());
      }
      let opc = if mnemonic == "sdiv" {
        0b000011
      } else {
        0b000010
      };
      Ok(
        (rd.sf() << 31)
          | (0b0011010110 << 21)
          | (rm.idx() << 16)
          | (opc << 10)
          | (rn.idx() << 5)
          | rd.idx(),
      )
    }
    "sxtw" => {
      need(2)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      match (rd, rn) {
        (Reg::X(_), Reg::W(_)) => Ok(0x9340_7C00 | (rn.idx() << 5) | rd.idx()),
        _ => Err("sxtw expects an X destination and W source".to_string()),
      }
    }
    "and" | "orr" => {
      need(3)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      if rd.is_vec() || rn.is_vec() || rd.sf() != rn.sf() {
        return Err("register class mismatch".to_string());
      }
      let opc = if mnemonic == "and" { 0b00 } else { 0b01 };
      logical_imm_or_reg(rd.sf(), opc, rd.idx(), rn.idx(), &ops[2])
    }
    "lsl" | "lsr" | "asr" => {
      need(3)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      if rd.sf() != rn.sf() || rd.is_vec() {
        return Err("register class mismatch".to_string());
      }
      let rhs = ops[2].trim();
      if !rhs.starts_with('#') {
        return Err("register-shifted forms are not supported".to_string());
      }
      let amount = imm_at(2)?;
      if amount < 0 {
        return Err("negative shift amount".to_string());
      }
      shift_imm(rd.sf(), mnemonic, amount as u32, rd.idx(), rn.idx())
    }
    "cmp" => {
      need(2)?;
      let rn = reg_at(0)?;
      let rhs = ops[1].trim();
      if rhs.starts_with('#') {
        add_sub_imm(rn.sf(), 1, 1, 31, rn.idx(), imm_at(1)?)
      } else {
        let rm = Reg::parse(rhs)?;
        if rm.sf() != rn.sf() {
          return Err("register class mismatch".to_string());
        }
        Ok(add_sub_reg(rn.sf(), 1, 1, 31, rn.idx(), rm.idx()))
      }
    }
    "ldr" | "str" | "ldrb" | "strb" => {
      need(2)?;
      let rt = reg_at(0)?;
      let mem = parse_mem(&ops[1])?;
      if mem.base.is_vec() {
        return Err("vector base registers are not supported".to_string());
      }
      let byte = matches!(mnemonic, "ldrb" | "strb");
      if byte && !matches!(rt, Reg::W(_)) {
        return Err(format!("{} requires a W destination", mnemonic));
      }
      let store = matches!(mnemonic, "str" | "strb");
      if rt.is_vec() {
        // SIMD&FP 64-bit unsigned offset: base 0xFD400000 (ldr d) /
        // 0xFD000000 (str d), imm12 = offset/8 in bits 21-10.
        let base = if store {
          0xFD00_0000u32
        } else {
          0xFD40_0000u32
        };
        if mem.post.is_some() {
          return Err("post-index vector loads are not supported".to_string());
        }
        if mem.offset < 0 {
          return Err("negative vector offsets are not supported".to_string());
        }
        if mem.offset % 8 != 0 || (mem.offset / 8) > 0xFFF {
          return Err(format!("offset {} out of range", mem.offset));
        }
        return Ok(base | (((mem.offset / 8) as u32) << 10) | (mem.base.idx() << 5) | rt.idx());
      }
      let (size, opc, elem) = load_store_size(rt, byte)?;
      let store_opc = if store { 0 } else { opc };
      if let Some(post) = mem.post {
        // Post-index unscaled: `size 111 V 00 opc 00 imm9 01 Rn Rt`.
        if !(-256..=255).contains(&post) {
          return Err(format!("post-index offset {} out of range", post));
        }
        let mode = 0b01;
        return Ok(
          (size << 30)
            | (0b111 << 27)
            | (store_opc << 22)
            | (((post as u32) & 0x1FF) << 12)
            | (mode << 10)
            | (mem.base.idx() << 5)
            | rt.idx(),
        );
      }
      if mem.offset < 0 {
        // Unscaled LDUR/STUR: `size 111 V 00 opc 00 imm9 00 Rn Rt`.
        if !(-256..=255).contains(&mem.offset) {
          return Err(format!(
            "offset {} out of range for unscaled access",
            mem.offset
          ));
        }
        return Ok(
          (size << 30)
            | (0b111 << 27)
            | (store_opc << 22)
            | (((mem.offset as u32) & 0x1FF) << 12)
            | (mem.base.idx() << 5)
            | rt.idx(),
        );
      }
      if mem.offset % elem as i64 != 0 || (mem.offset / elem as i64) > 0xFFF {
        return Err(format!("offset {} out of range", mem.offset));
      }
      Ok(
        (size << 30)
          | (0b111 << 27)
          | (0b01 << 24)
          | (store_opc << 22)
          | (((mem.offset / elem as i64) as u32) << 10)
          | (mem.base.idx() << 5)
          | rt.idx(),
      )
    }
    "stp" | "ldp" => {
      if ops.len() != 3 {
        return Err(format!("'{}' expects 3 operands", mnemonic));
      }
      let rt1 = reg_at(0)?;
      let rt2 = reg_at(1)?;
      let mem = parse_mem(&ops[2])?;
      if rt1.is_vec() || rt2.is_vec() || mem.base.is_vec() {
        return Err("vector pair transfers are not supported".to_string());
      }
      if rt1.sf() != rt2.sf() || mem.base.sf() != rt1.sf() {
        return Err("register class mismatch".to_string());
      }
      let store = mnemonic == "stp";
      // `opc @31-30` encodes only the element size (10 = 64-bit, 00 =
      // 32-bit); load vs store lives in L @22. Layout: opc 101 V mode L
      // imm7 Rt2 Rn Rt with mode @24-23 (post=01, offset=10, pre=11).
      let opc: u32 = if rt1.sf() == 1 { 0b10 } else { 0b00 };
      let l: u32 = u32::from(!store);
      let mode: u32 = if mem.post.is_some() { 0b01 } else { 0b10 };
      let offset = mem.post.unwrap_or(mem.offset);
      let scale: i64 = if rt1.sf() == 1 { 8 } else { 4 };
      if offset % scale != 0 || !(-64 * scale..=63 * scale).contains(&offset) {
        return Err(format!("pair offset {} out of range", offset));
      }
      let imm7 = ((offset / scale) as u32) & 0x7F;
      Ok(
        (opc << 30)
          | (0b101 << 27)
          | (mode << 23)
          | (l << 22)
          | (imm7 << 15)
          | (rt2.idx() << 10)
          | (mem.base.idx() << 5)
          | rt1.idx(),
      )
    }
    "cbz" | "cbnz" => {
      need(2)?;
      let rt = reg_at(0)?;
      let target = label_target(symbols, ops[1].trim())?;
      let sf = rt.sf();
      let op = u32::from(mnemonic == "cbnz");
      let base = (sf << 31) | (0b011010 << 25) | (op << 24) | rt.idx();
      branch19(base, pc, target)
    }
    "b" | "bl" => {
      need(1)?;
      let target = label_target(symbols, ops[0].trim())?;
      let base = if mnemonic == "b" {
        0x1400_0000
      } else {
        0x9400_0000
      };
      branch26(mnemonic, base, pc, target)
    }
    m if m.starts_with("b.") => {
      need(1)?;
      let cond = cond_code(&m[2..])?;
      let target = label_target(symbols, ops[0].trim())?;
      // B.cond: `0101010 0 imm19 0 cond`.
      branch19(0x5400_0000 | cond, pc, target)
    }
    "ret" => {
      if ops.is_empty() {
        return Ok(0xD65F_03C0);
      }
      need(1)?;
      let rn = reg_at(0)?;
      match rn {
        Reg::X(_) => Ok(0xD65F_0000 | (rn.idx() << 5)),
        _ => Err("ret expects an X register".to_string()),
      }
    }
    "adr" => {
      need(2)?;
      let rd = reg_at(0)?;
      if !matches!(rd, Reg::X(_)) {
        return Err("adr expects an X destination".to_string());
      }
      let target = label_target(symbols, ops[1].trim())?;
      let delta = target as i64 - pc as i64;
      if !(-0x10_0000..0x10_0000).contains(&delta) {
        return Err("adr target out of range".to_string());
      }
      let imm = delta as u32;
      Ok(0x1000_0000 | ((imm & 0x3) << 29) | (((imm >> 2) & 0x7FFFF) << 5) | rd.idx())
    }
    "svc" => {
      need(1)?;
      let imm = imm_at(0)?;
      if !(0..=0xFFFF).contains(&imm) {
        return Err(format!("svc immediate {} out of range", imm));
      }
      Ok(0xD400_0001 | ((imm as u32) << 5))
    }
    "fmov" => {
      need(2)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      match (rd, rn) {
        (Reg::D(_), Reg::X(_)) => Ok(0x9E67_0000 | (rn.idx() << 5) | rd.idx()),
        (Reg::X(_), Reg::D(_)) => Ok(0x9E66_0000 | (rn.idx() << 5) | rd.idx()),
        (Reg::D(_), Reg::D(_)) => Ok(0x1E60_4000 | (rn.idx() << 5) | rd.idx()),
        _ => Err("unsupported fmov form".to_string()),
      }
    }
    "fadd" | "fsub" | "fmul" | "fdiv" => {
      need(3)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      let rm = reg_at(2)?;
      if !matches!((rd, rn, rm), (Reg::D(_), Reg::D(_), Reg::D(_))) {
        return Err("scalar float math expects D registers".to_string());
      }
      let opcode = match mnemonic {
        "fmul" => 0b0000,
        "fdiv" => 0b0001,
        "fadd" => 0b0010,
        _ => 0b0011,
      };
      // Three-register FP: `00011110 type 1 Rm opcode 10 Rn Rd`.
      Ok(
        0x1E60_0000
          | (1 << 21)
          | (rm.idx() << 16)
          | (opcode << 12)
          | (0b10 << 10)
          | (rn.idx() << 5)
          | rd.idx(),
      )
    }
    "fcvtzu" => {
      need(2)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      match (rd, rn) {
        (Reg::X(_), Reg::D(_)) => Ok(0x9E79_0000 | (rn.idx() << 5) | rd.idx()),
        (Reg::W(_), Reg::D(_)) => Ok(0x1E79_0000 | (rn.idx() << 5) | rd.idx()),
        _ => Err("fcvtzu expects an integer destination and D source".to_string()),
      }
    }
    "scvtf" => {
      need(2)?;
      let rd = reg_at(0)?;
      let rn = reg_at(1)?;
      match (rd, rn) {
        (Reg::D(_), Reg::X(_)) => Ok(0x9E62_0000 | (rn.idx() << 5) | rd.idx()),
        (Reg::D(_), Reg::W(_)) => Ok(0x1E62_0000 | (rn.idx() << 5) | rd.idx()),
        _ => Err("scvtf expects a D destination and integer source".to_string()),
      }
    }
    other => Err(format!("unknown instruction '{}'", other)),
  }
}

fn write_int(out: &mut Vec<u8>, value: i128, width: usize) {
  let bytes = (value as u128).to_le_bytes();
  out.extend_from_slice(&bytes[..width]);
}

pub(crate) fn encode(stmts: &[Stmt]) -> Result<Program, String> {
  // Pass 1: size the two streams and record labels against them. The final
  // image is text followed by data, so a label's absolute offset only
  // becomes known once the text size is final.
  let mut labels: HashMap<String, (bool, usize)> = HashMap::new();
  let mut text_size = 0usize;
  let mut data_size = 0usize;
  let mut in_text = true;
  for stmt in stmts {
    match stmt {
      Stmt::Text => {
        in_text = true;
        text_size = text_size.div_ceil(4) * 4;
      }
      Stmt::Data => in_text = false,
      Stmt::Label(name) => {
        let offset = if in_text { text_size } else { data_size };
        if labels.insert(name.clone(), (in_text, offset)).is_some() {
          return Err(format!("duplicate label '{}'", name));
        }
      }
      Stmt::Instr(..) => text_size += INSTR_SIZE,
      Stmt::Ascii(bytes) => {
        if in_text {
          text_size += bytes.len();
        } else {
          data_size += bytes.len();
        }
      }
      Stmt::Space(count) => {
        if in_text {
          text_size += count;
        } else {
          data_size += count;
        }
      }
      Stmt::Align(align) => {
        if in_text {
          text_size = text_size.div_ceil(*align) * align;
        } else {
          data_size = data_size.div_ceil(*align) * align;
        }
      }
      Stmt::Num { width, items } => {
        let size = width * items.len();
        if in_text {
          text_size += size;
        } else {
          data_size += size;
        }
      }
      Stmt::Ignored => {}
    }
  }

  let data_base = text_size;
  let symbols: HashMap<String, usize> = labels
    .into_iter()
    .map(|(name, (in_text, offset))| (name, if in_text { offset } else { data_base + offset }))
    .collect();

  let mut text_bytes = Vec::with_capacity(text_size);
  let mut data_bytes = Vec::with_capacity(data_size);
  let mut in_text = true;
  for stmt in stmts {
    match stmt {
      Stmt::Text => {
        in_text = true;
        text_bytes.resize(text_bytes.len().div_ceil(4) * 4, 0);
      }
      Stmt::Data => in_text = false,
      Stmt::Label(_) | Stmt::Ignored => {}
      Stmt::Ascii(data) => {
        let stream = if in_text {
          &mut text_bytes
        } else {
          &mut data_bytes
        };
        stream.extend_from_slice(data);
      }
      Stmt::Space(count) => {
        let stream = if in_text {
          &mut text_bytes
        } else {
          &mut data_bytes
        };
        stream.resize(stream.len() + count, 0);
      }
      Stmt::Align(align) => {
        let stream = if in_text {
          &mut text_bytes
        } else {
          &mut data_bytes
        };
        stream.resize(stream.len().div_ceil(*align) * *align, 0);
      }
      Stmt::Num { width, items } => {
        for item in items {
          let value: i128 = match item {
            NumItem::Int(value) => *value,
            NumItem::Sym(name) => label_target(&symbols, name)? as i128,
          };
          let stream = if in_text {
            &mut text_bytes
          } else {
            &mut data_bytes
          };
          write_int(stream, value, *width);
        }
      }
      Stmt::Instr(mnemonic, ops) => {
        let pc = text_bytes.len();
        let word = encode_instr(mnemonic, ops, &symbols, pc)
          .map_err(|err| format!("at offset {:#x} ('{}'): {}", pc, mnemonic, err))?;
        text_bytes.extend_from_slice(&word.to_le_bytes());
      }
    }
  }

  // Text first so the entry point sits at the start of the payload and
  // execution can never fall through into data.
  text_bytes.extend(data_bytes);
  let bytes = text_bytes;

  let entry = symbols
    .get("_start")
    .or_else(|| symbols.get("main"))
    .copied()
    .ok_or_else(|| "no entry point: expected '_start' or 'main'".to_string())?;
  Ok(Program { bytes, entry })
}
