/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

use crate::codegen::arch::aarch64::compile_aarch64;
use crate::codegen::assemble::assemble;
use crate::modules::vmerror::VMError;
use crate::types::instructions::Instructions;
use crate::types::{file_type::FileType, target_arch::TargetArch};
use std::fs;

/// Standalone syscall runtime (entry point + print/stdin/inspect helpers)
/// prepended to every binary so the output needs no external C toolchain.
const RUNTIME_ASM: &str = include_str!("../../../libs/runtime.s");

pub fn compile_to_target(
  instructions: &[Instructions],
  arch: TargetArch,
) -> std::result::Result<String, VMError> {
  match arch {
    TargetArch::AArch64 => compile_aarch64(instructions.to_vec()),
  }
}
pub fn compile(
  instructions: &[Instructions],
  arch: TargetArch,
  path: &str,
  file_type: FileType,
) -> std::result::Result<(), VMError> {
  let asm_code = compile_to_target(instructions, arch)?;
  if matches!(file_type, FileType::Assembly) {
    let asm_path = if path.ends_with(".s") {
      path.to_string()
    } else {
      format!("{}.s", path)
    };
    if let Some(parent) = std::path::Path::new(&asm_path).parent()
      && !parent.as_os_str().is_empty()
    {
      match fs::create_dir_all(parent) {
        Ok(()) => {}
        Err(e) => return Err(VMError::SystemError(e.to_string().into())),
      }
    }
    match fs::write(&asm_path, &asm_code) {
      Ok(()) => return Ok(()),
      Err(e) => return Err(VMError::SystemError(e.to_string().into())),
    }
  }
  if let Some(parent) = std::path::Path::new(path).parent()
    && !parent.as_os_str().is_empty()
  {
    match fs::create_dir_all(parent) {
      Ok(()) => {}
      Err(e) => return Err(VMError::SystemError(e.to_string().into())),
    }
  }
  // Assemble the runtime and the generated code entirely in-process and
  // write a static ELF64 executable: no gcc/clang/binutils required.
  let source = format!("{}\n{}", RUNTIME_ASM, asm_code);
  let image = assemble(&source).map_err(|e| VMError::SystemError(e.to_string().into()))?;
  match fs::write(path, image) {
    Ok(()) => Ok(()),
    Err(e) => Err(VMError::SystemError(e.to_string().into())),
  }
}
#[cfg(test)]
mod tests {
  use super::*;
  #[test]
  fn embedded_runtime_formats_boolean_tag_as_true_false() {
    assert!(RUNTIME_ASM.contains("rt_c_true"));
    assert!(RUNTIME_ASM.contains("rt_c_false"));
    assert!(RUNTIME_ASM.contains("lightvm_stdout"));
    assert!(RUNTIME_ASM.contains("lightvm_stdoutln"));
  }
  #[test]
  fn binary_pipeline_needs_no_external_compiler() {
    // The self-contained pipeline assembles the runtime in-process.
    let source = format!("{}\n.text\nmain:\n    ret\n", RUNTIME_ASM);
    let image = assemble(&source).expect("runtime must assemble standalone");
    assert_eq!(&image[0..4], b"\x7fELF");
  }
}
