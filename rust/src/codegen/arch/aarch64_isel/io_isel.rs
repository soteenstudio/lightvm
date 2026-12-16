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
use crate::types::instructions::Instructions;
pub fn io_isel(builder: AArch64Builder, inst: &Instructions) -> AArch64Builder {
  match inst {
    // Print family clears the top slot in place (matches the interpreter's
    // mem::take) instead of popping, so stack depth stays unchanged.
    Instructions::Print => builder
      .comment("Print")
      .mov("x0", "sp")
      .inst("bl", "lightvm_print")
      .inst("stp", "xzr, xzr, [sp]"),
    Instructions::Println => builder
      .comment("Println")
      .mov("x0", "sp")
      .inst("bl", "lightvm_println")
      .inst("stp", "xzr, xzr, [sp]"),
    Instructions::Stdout => builder
      .comment("Stdout")
      .mov("x0", "sp")
      .inst("bl", "lightvm_stdout")
      .inst("stp", "xzr, xzr, [sp]"),
    Instructions::Stdoutln => builder
      .comment("Stdoutln")
      .mov("x0", "sp")
      .inst("bl", "lightvm_stdoutln")
      .inst("stp", "xzr, xzr, [sp]"),
    // Stdin pushes a tagged slot (tag 0) and hands the runtime a pointer to
    // the 8-byte value slot, which it fills with the parsed integer.
    Instructions::Stdin => builder
      .comment("Stdin")
      .sub("sp", "sp", "#16")
      .inst("mov", "x9, #0")
      .str("x9", "sp")
      .add("x0", "sp", "#8")
      .inst("bl", "lightvm_stdin"),
    // Inspect passes the value slot (the object/array pointer), not the tag.
    Instructions::InspectObj => builder
      .comment("InspectObj")
      .inst("ldr", "x0, [sp, #8]")
      .inst("bl", "lightvm_inspect_obj"),
    Instructions::InspectArr => builder
      .comment("InspectArr")
      .inst("ldr", "x0, [sp, #8]")
      .inst("bl", "lightvm_inspect_arr"),
    Instructions::ClearScreen => builder
      .comment("ClearScreen")
      .inst("bl", "lightvm_clear_screen"),
    _ => builder,
  }
}
#[cfg(test)]
mod tests {
  use super::*;
  fn emit(inst: Instructions) -> String {
    io_isel(AArch64Builder::new(), &inst).build()
  }
  #[test]
  fn print_passes_stack_pointer_to_runtime() {
    let asm = emit(Instructions::Print);
    assert!(asm.contains("mov x0, sp"));
    assert!(asm.contains("bl lightvm_print"));
  }
  #[test]
  fn println_passes_stack_pointer_to_runtime() {
    let asm = emit(Instructions::Println);
    assert!(asm.contains("mov x0, sp"));
    assert!(asm.contains("bl lightvm_println"));
  }
  #[test]
  fn stdout_passes_stack_pointer_to_runtime() {
    let asm = emit(Instructions::Stdout);
    assert!(asm.contains("mov x0, sp"));
    assert!(!asm.contains("ldr x0, [sp]"));
    assert!(asm.contains("bl lightvm_stdout"));
  }
  #[test]
  fn stdoutln_passes_stack_pointer_to_runtime() {
    let asm = emit(Instructions::Stdoutln);
    assert!(asm.contains("mov x0, sp"));
    assert!(!asm.contains("ldr x0, [sp]"));
    assert!(asm.contains("bl lightvm_stdoutln"));
  }
}
