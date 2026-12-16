/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::modules::carzy::arch::aarch64::AArch64Builder;
use crate::types::{instructions::Instructions, primitive_types::PrimitiveTypes};
use std::sync::atomic::{AtomicUsize, Ordering};
static STRING_LABEL_COUNTER: AtomicUsize = AtomicUsize::new(0);
/// Loads a 64-bit float bit pattern into x9 and pushes it as a tagged
/// `{tag: 2, value: bits}` stack slot (tag 2 = number/float in the runtime).
fn push_float64_bits(mut builder: AArch64Builder, comment: &str, bits: u64) -> AArch64Builder {
  let low = bits & 0xFFFF;
  let mid1 = (bits >> 16) & 0xFFFF;
  let mid2 = (bits >> 32) & 0xFFFF;
  let high = (bits >> 48) & 0xFFFF;
  builder = builder
    .comment(comment)
    .inst("movz", &format!("x9, #{:#x}", low));
  if mid1 != 0 {
    builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #16", mid1));
  }
  if mid2 != 0 {
    builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #32", mid2));
  }
  if high != 0 {
    builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #48", high));
  }
  builder
    .sub("sp", "sp", "#16")
    .inst("mov", "x10, #2")
    .str("x10", "sp")
    .inst("str", "x9, [sp, #8]")
}
pub fn stack_isel(mut builder: AArch64Builder, inst: &Instructions) -> AArch64Builder {
  match inst {
    Instructions::PushInt16(val) => {
      let v = *val as i64 as u64;
      let low = v & 0xFFFF;
      let mid1 = (v >> 16) & 0xFFFF;
      let mid2 = (v >> 32) & 0xFFFF;
      let high = (v >> 48) & 0xFFFF;
      builder = builder
        .comment(&format!("PushInt16({})", val))
        .inst("movz", &format!("x9, #{:#x}", low));
      if mid1 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #16", mid1));
      }
      if mid2 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #32", mid2));
      }
      if high != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #48", high));
      }
      builder
        .sub("sp", "sp", "#16")
        .inst("mov", "x10, #0")
        .str("x10", "sp")
        .inst("str", "x9, [sp, #8]")
    }
    Instructions::PushInt32(val) => {
      let v = *val as i64 as u64;
      let low = v & 0xFFFF;
      let mid1 = (v >> 16) & 0xFFFF;
      let mid2 = (v >> 32) & 0xFFFF;
      let high = (v >> 48) & 0xFFFF;
      builder = builder
        .comment(&format!("PushInt32({})", val))
        .inst("movz", &format!("x9, #{:#x}", low));
      if mid1 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #16", mid1));
      }
      if mid2 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #32", mid2));
      }
      if high != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #48", high));
      }
      builder
        .sub("sp", "sp", "#16")
        .inst("mov", "x10, #0")
        .str("x10", "sp")
        .inst("str", "x9, [sp, #8]")
    }
    Instructions::PushInt64(val) => {
      let v = *val as u64;
      let low = v & 0xFFFF;
      let mid1 = (v >> 16) & 0xFFFF;
      let mid2 = (v >> 32) & 0xFFFF;
      let high = (v >> 48) & 0xFFFF;
      builder = builder
        .comment(&format!("PushInt64({})", val))
        .inst("movz", &format!("x9, #{:#x}", low));
      if mid1 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #16", mid1));
      }
      if mid2 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #32", mid2));
      }
      if high != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #48", high));
      }
      builder
        .sub("sp", "sp", "#16")
        .inst("mov", "x10, #0")
        .str("x10", "sp")
        .inst("str", "x9, [sp, #8]")
    }
    Instructions::PushInt128(val) => {
      let v = *val as u128;
      let low_64 = (v & 0xFFFFFFFFFFFFFFFF) as u64;
      let low = low_64 & 0xFFFF;
      let mid1 = (low_64 >> 16) & 0xFFFF;
      let mid2 = (low_64 >> 32) & 0xFFFF;
      let high = (low_64 >> 48) & 0xFFFF;
      builder = builder
        .comment(&format!("PushInt128({})", val))
        .inst("movz", &format!("x9, #{:#x}", low));
      if mid1 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #16", mid1));
      }
      if mid2 != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #32", mid2));
      }
      if high != 0 {
        builder = builder.inst("movk", &format!("x9, #{:#x}, lsl #48", high));
      }
      let high_64 = (v >> 64) as u64;
      let low_h = high_64 & 0xFFFF;
      let mid1_h = (high_64 >> 16) & 0xFFFF;
      let mid2_h = (high_64 >> 32) & 0xFFFF;
      let high_h = (high_64 >> 48) & 0xFFFF;
      builder = builder.inst("movz", &format!("x10, #{:#x}", low_h));
      if mid1_h != 0 {
        builder = builder.inst("movk", &format!("x10, #{:#x}, lsl #16", mid1_h));
      }
      if mid2_h != 0 {
        builder = builder.inst("movk", &format!("x10, #{:#x}, lsl #32", mid2_h));
      }
      if high_h != 0 {
        builder = builder.inst("movk", &format!("x10, #{:#x}, lsl #48", high_h));
      }
      builder
        .sub("sp", "sp", "#16")
        .str("x9", "sp")
        .inst("str", "x10, [sp, #8]")
    }
    Instructions::PushFloat16(val) => {
      // Floats live in the 8-byte value slot as IEEE-754 doubles with tag 2,
      // matching the runtime's LightVMValue layout. The constant is known at
      // codegen time, so the f16 -> f64 widening happens here.
      let bits = val.to_f64().to_bits();
      push_float64_bits(builder, &format!("PushFloat16({})", val), bits)
    }
    Instructions::PushFloat32(val) => {
      let bits = (*val as f64).to_bits();
      push_float64_bits(builder, &format!("PushFloat32({})", val), bits)
    }
    Instructions::PushFloat64(val) => {
      let bits = val.to_bits();
      push_float64_bits(builder, &format!("PushFloat64({})", val), bits)
    }
    Instructions::PushString(s) => {
      let label_id = STRING_LABEL_COUNTER.fetch_add(1, Ordering::Relaxed);
      // alloc() sanitizes the name and emits the label itself, so the adr
      // target must use the same clean identifier (no extra .label()).
      let label_name = format!("L_str_{}", label_id);
      let escaped_comment = s
        .replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t");
      builder
        .comment(&format!("PushString(\"{}\")", escaped_comment))
        .rodata()
        .alloc(&label_name, PrimitiveTypes::Str, s)
        .text()
        .inst("adr", &format!("x9, {}", label_name))
        .sub("sp", "sp", "#16")
        .inst("mov", "x10, #4")
        .str("x10", "sp")
        .inst("str", "x9, [sp, #8]")
    }
    Instructions::PushArray(arr) => builder
      .comment(&format!(
        "PushArray(len={}) - TODO: implement runtime array allocation",
        arr.len()
      ))
      .inst("mov", "x9, #0")
      .sub("sp", "sp", "#16")
      .str("x9", "sp")
      .inst("str", "x9, [sp, #8]"),
    Instructions::PushObject(obj) => builder
      .comment(&format!(
        "PushObject(len={}) - TODO: implement runtime object allocation",
        obj.len()
      ))
      .inst("mov", "x9, #0")
      .sub("sp", "sp", "#16")
      .str("x9", "sp")
      .inst("str", "x9, [sp, #8]"),
    Instructions::PushBool(b) => {
      let val = if *b { 1 } else { 0 };
      builder
        .comment(&format!("PushBool({})", b))
        .sub("sp", "sp", "#16")
        .inst3("mov", "x9", "#1")
        .str("x9", "sp")
        .inst("mov", &format!("x9, #{}", val))
        .inst3("str", "x9", "[sp, #8]")
    }
    Instructions::PushNull => builder
      .comment("PushNull")
      .inst("mov", "x9, #0")
      .sub("sp", "sp", "#16")
      .str("x9", "sp")
      .inst("str", "x9, [sp, #8]"),
    Instructions::PushUndefined => builder
      .comment("PushUndefined")
      .inst("mov", "x9, #0")
      .sub("sp", "sp", "#16")
      .str("x9", "sp")
      .inst("str", "x9, [sp, #8]"),
    Instructions::PushNaN => push_float64_bits(builder, "PushNaN", f64::NAN.to_bits()),
    Instructions::Push(_) => builder
      .comment("Push (Generic) - TODO: implement proper value representation")
      .inst("mov", "x9, #0")
      .sub("sp", "sp", "#16")
      .str("x9", "sp")
      .inst("str", "x9, [sp, #8]"),
    Instructions::ValIdx(idx) => {
      // Mirrors val_func: it only declares/initializes the variable slot;
      // the operand stack is left untouched.
      builder.comment(&format!("ValIdx({}) - no stack effect", idx))
    }
    Instructions::SetIdx(idx) => {
      let offset = idx * 16;
      // Mirrors set_func: copy the top value into the local slot, then pop.
      builder
        .comment(&format!("SetIdx({})", idx))
        .inst("ldr", "x9, [sp]")
        .inst("ldr", "x10, [sp, #8]")
        .inst("str", &format!("x9, [x19, #-{}]", offset + 16))
        .inst("str", &format!("x10, [x19, #-{}]", offset + 8))
        .inst("add", "sp, sp, #16")
    }
    Instructions::GetIdx(idx) => {
      let offset = idx * 16;
      builder
        .comment(&format!("GetIdx({})", idx))
        .inst("ldr", &format!("x9, [x19, #-{}]", offset + 16))
        .inst("ldr", &format!("x10, [x19, #-{}]", offset + 8))
        .sub("sp", "sp", "#16")
        .inst("str", "x9, [sp]")
        .inst("str", "x10, [sp, #8]")
    }
    Instructions::Dup => builder
      .comment("Dup")
      .inst("ldr", "x9, [sp]")
      .inst("ldr", "x10, [sp, #8]")
      .sub("sp", "sp", "#16")
      .inst("str", "x9, [sp]")
      .inst("str", "x10, [sp, #8]"),
    Instructions::Swap => builder
      .comment("Swap")
      .inst("ldr", "x9, [sp]")
      .inst("ldr", "x10, [sp, #8]")
      .inst("ldr", "x11, [sp, #16]")
      .inst("ldr", "x12, [sp, #24]")
      .inst("str", "x11, [sp]")
      .inst("str", "x12, [sp, #8]")
      .inst("str", "x9, [sp, #16]")
      .inst("str", "x10, [sp, #24]"),
    _ => builder,
  }
}
#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn push_bool_true_stores_tag_one_and_value_one() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::PushBool(true)).build();
    let expected = "    // PushBool(true)\n    sub sp, sp, #16\n    mov x9, #1\n    str x9, [sp]\n    mov x9, #1\n    str x9, [sp, #8]\n";
    assert_eq!(asm, expected);
  }
  #[test]
  fn push_bool_false_stores_tag_one_and_value_zero() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::PushBool(false)).build();
    let expected = "    // PushBool(false)\n    sub sp, sp, #16\n    mov x9, #1\n    str x9, [sp]\n    mov x9, #0\n    str x9, [sp, #8]\n";
    assert_eq!(asm, expected);
  }
  #[test]
  fn push_int16_stores_type_tag_zero_and_value_at_offset_eight() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::PushInt16(128)).build();
    assert!(asm.contains("sub sp, sp, #16"));
    assert!(asm.contains("mov x10, #0"));
    assert!(asm.contains("str x10, [sp]"));
    assert!(asm.contains("movz x9, #0x80"));
    assert!(asm.contains("str x9, [sp, #8]"));
  }
  #[test]
  fn push_int32_stores_type_tag_zero_and_value_at_offset_eight() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::PushInt32(128)).build();
    assert!(asm.contains("sub sp, sp, #16"));
    assert!(asm.contains("mov x10, #0"));
    assert!(asm.contains("str x10, [sp]"));
    assert!(asm.contains("movz x9, #0x80"));
    assert!(asm.contains("str x9, [sp, #8]"));
  }
  #[test]
  fn val_idx_has_no_stack_effect() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::ValIdx(0)).build();
    let expected = "    // ValIdx(0) - no stack effect\n";
    assert_eq!(asm, expected);
  }
  #[test]
  fn set_idx_transfers_both_type_tag_and_value_fields_then_pops() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::SetIdx(0)).build();
    assert!(asm.contains("ldr x9, [sp]"));
    assert!(asm.contains("ldr x10, [sp, #8]"));
    assert!(asm.contains("str x9, [x19, #-16]"));
    assert!(asm.contains("str x10, [x19, #-8]"));
    assert!(asm.contains("add sp, sp, #16"));
  }
  #[test]
  fn get_idx_transfers_both_type_tag_and_value_fields() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::GetIdx(0)).build();
    assert!(asm.contains("ldr x9, [x19, #-16]"));
    assert!(asm.contains("ldr x10, [x19, #-8]"));
    assert!(asm.contains("sub sp, sp, #16"));
    assert!(asm.contains("str x9, [sp]"));
    assert!(asm.contains("str x10, [sp, #8]"));
  }
  #[test]
  fn dup_transfers_both_type_tag_and_value_fields() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::Dup).build();
    assert!(asm.contains("ldr x9, [sp]"));
    assert!(asm.contains("ldr x10, [sp, #8]"));
    assert!(asm.contains("sub sp, sp, #16"));
    assert!(asm.contains("str x9, [sp]"));
    assert!(asm.contains("str x10, [sp, #8]"));
  }
  #[test]
  fn swap_exchanges_full_sixteen_byte_values() {
    let asm = stack_isel(AArch64Builder::new(), &Instructions::Swap).build();
    assert!(asm.contains("ldr x9, [sp]"));
    assert!(asm.contains("ldr x10, [sp, #8]"));
    assert!(asm.contains("ldr x11, [sp, #16]"));
    assert!(asm.contains("ldr x12, [sp, #24]"));
    assert!(asm.contains("str x11, [sp]"));
    assert!(asm.contains("str x12, [sp, #8]"));
    assert!(asm.contains("str x9, [sp, #16]"));
    assert!(asm.contains("str x10, [sp, #24]"));
  }
}
