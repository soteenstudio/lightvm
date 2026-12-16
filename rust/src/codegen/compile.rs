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

/// End-to-end tests: compile a program to a static ELF, then execute it
/// under qemu-user. Skipped gracefully when no qemu runner is available
/// (on Windows qemu-user lives inside WSL; the native QEMU build only
/// ships system-mode emulators).
#[cfg(test)]
mod qemu_end_to_end {
  use super::*;
  use crate::types::primitive_types::PrimitiveTypes;
  use std::path::{Path, PathBuf};
  use std::process::Command;
  use std::sync::OnceLock;

  /// Detects the qemu-user binary once per test run.
  fn qemu_runner() -> Option<&'static str> {
    static RUNNER: OnceLock<Option<&'static str>> = OnceLock::new();
    *RUNNER.get_or_init(|| {
      let out = Command::new("wsl")
        .args([
          "-d",
          "Ubuntu",
          "--",
          "bash",
          "-c",
          "command -v qemu-aarch64",
        ])
        .output()
        .ok()?;
      out.status.success().then_some("qemu-aarch64")
    })
  }

  fn skip_or_runner() -> Option<&'static str> {
    match qemu_runner() {
      Some(runner) => Some(runner),
      None => {
        eprintln!("skipping qemu end-to-end test: no qemu-aarch64 runner");
        None
      }
    }
  }

  /// Converts a Windows path (`C:\x`) into its WSL form (`/mnt/c/x`).
  fn to_wsl_path(path: &Path) -> String {
    let s = path.to_string_lossy().replace('\\', "/");
    let bytes = s.as_bytes();
    if bytes.len() >= 2 && bytes[1] == b':' && bytes[0].is_ascii_alphabetic() {
      format!(
        "/mnt/{}{}",
        (bytes[0] as char).to_ascii_lowercase(),
        &s[2..]
      )
    } else {
      s
    }
  }

  fn compile_program(name: &str, instructions: Vec<Instructions>) -> Option<PathBuf> {
    let dir = std::env::temp_dir().join("lightvm_qemu_e2e");
    std::fs::create_dir_all(&dir).ok()?;
    let path = dir.join(name);
    let path_str = path.to_string_lossy().to_string();
    match compile(
      &instructions,
      TargetArch::AArch64,
      &path_str,
      FileType::Binary,
    ) {
      Ok(()) => Some(path),
      Err(e) => panic!("compile of {} failed: {}", name, e),
    }
  }

  /// Runs the compiled ELF under qemu-user with the given stdin and
  /// returns `(stdout, exit code)`.
  /// Runs the compiled ELF under qemu-user with the given stdin and
  /// returns `(stdout, exit code)`. qemu runs inside `bash -c` guarded by
  /// `timeout` because bare `wsl.exe` invocations with redirected stdio
  /// can linger on Windows; stdin is fed through a file and the exit code
  /// travels back through a marker in stdout.
  fn run_under_qemu(runner: &str, bin: &Path, stdin: &str) -> Option<(String, i32)> {
    const MARKER: &str = "__LIGHTVM_EXIT__=";
    let linux = to_wsl_path(bin);
    let stdin_file = bin.with_extension("stdin");
    std::fs::write(&stdin_file, stdin).ok()?;
    let script = format!(
      "timeout 30 {} '{}' < '{}'; printf '__LIGHTVM_EXIT__=%d' $?",
      runner,
      linux,
      to_wsl_path(&stdin_file)
    );
    let output = Command::new("wsl")
      .args(["-d", "Ubuntu", "--", "bash", "-c", &script])
      .output()
      .ok()?;
    let raw = String::from_utf8_lossy(&output.stdout).into_owned();
    let Some(idx) = raw.rfind(MARKER) else {
      // The marker never arrived: the runner died before finishing.
      return Some((raw, -1));
    };
    let code = raw[idx + MARKER.len()..].trim().parse().unwrap_or(-1);
    Some((raw[..idx].to_string(), code))
  }

  fn assert_program(name: &str, instructions: Vec<Instructions>, stdin: &str, expected: &str) {
    let Some(runner) = skip_or_runner() else {
      return;
    };
    let bin = compile_program(name, instructions).expect("compile must succeed");
    let (stdout, code) = run_under_qemu(runner, &bin, stdin).expect("qemu run must succeed");
    assert_eq!(code, 0, "exit code of {}", name);
    assert_eq!(stdout, expected, "stdout of {}", name);
  }

  #[test]
  fn prints_an_integer_and_exits_zero() {
    assert_program(
      "print_int",
      vec![Instructions::PushInt64(42), Instructions::Println],
      "",
      "42\n",
    );
  }

  #[test]
  fn prints_a_string() {
    assert_program(
      "print_string",
      vec![
        Instructions::PushString("hello".into()),
        Instructions::Println,
      ],
      "",
      "hello\n",
    );
  }

  #[test]
  fn prints_booleans_and_floats() {
    assert_program(
      "print_bool_float",
      vec![
        Instructions::PushBool(true),
        Instructions::Println,
        Instructions::PushBool(false),
        Instructions::Println,
        Instructions::PushFloat64(3.5),
        Instructions::Println,
      ],
      "",
      "true\nfalse\n3.500000\n",
    );
  }

  #[test]
  fn evaluates_negative_arithmetic() {
    assert_program(
      "arith_neg",
      vec![
        Instructions::PushInt64(10),
        Instructions::PushInt64(-4),
        Instructions::Add(PrimitiveTypes::Int),
        Instructions::Println,
      ],
      "",
      "6\n",
    );
  }

  #[test]
  fn stores_and_reads_variables() {
    assert_program(
      "var_get_set",
      vec![
        Instructions::PushInt64(5),
        Instructions::Set("x".into()),
        Instructions::PushInt64(7),
        Instructions::Get("x".into()),
        Instructions::Add(PrimitiveTypes::Int),
        Instructions::Println,
      ],
      "",
      "12\n",
    );
  }

  #[test]
  fn reads_a_number_from_stdin() {
    assert_program(
      "stdin_int",
      vec![Instructions::Stdin, Instructions::Println],
      "123\n",
      "123\n",
    );
  }
}
