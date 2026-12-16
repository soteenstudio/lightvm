/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

//! Self-contained AArch64 assembler: parses the GAS subset emitted by the
//! code generator and by `libs/runtime.s`, encodes it in two passes, and
//! wraps the result in a static ELF64 executable. No external toolchain
//! (gcc/clang/binutils) is involved.

mod elf;
mod encode;
mod parse;

use parse::ParseError;

/// Error produced while assembling a program.
#[derive(Debug)]
pub(crate) enum AsmError {
  Parse(ParseError),
  Encode(String),
}

impl std::fmt::Display for AsmError {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      AsmError::Parse(err) => write!(f, "assembly parse error: {}", err),
      AsmError::Encode(err) => write!(f, "assembly encode error: {}", err),
    }
  }
}

impl std::error::Error for AsmError {}

/// Assembles GAS AArch64 source into a static ELF64 executable image.
pub(crate) fn assemble(source: &str) -> Result<Vec<u8>, AsmError> {
  let stmts = parse::parse(source).map_err(AsmError::Parse)?;
  let program = encode::encode(&stmts).map_err(AsmError::Encode)?;
  Ok(elf::write_elf(&program))
}

#[cfg(test)]
mod tests {
  use super::*;

  fn elf_entry(image: &[u8]) -> u64 {
    u64::from_le_bytes(image[24..32].try_into().unwrap())
  }

  #[test]
  fn assembles_a_tiny_program_into_an_elf() {
    let image = assemble(".text\nmain:\n    movz x0, #42\n    ret\n").unwrap();
    assert_eq!(&image[0..4], b"\x7fELF");
    // Entry points at main (payload offset 0, after the ELF headers).
    assert_eq!(elf_entry(&image), 0x40_0078);
    // movz x0, #42 => 0xD2800540 (little-endian bytes below).
    let code = &image[120..124];
    assert_eq!(code, &[0x40, 0x05, 0x80, 0xD2]);
  }

  #[test]
  fn resolves_labels_and_runtime_entry() {
    let source = ".text\n_start:\n    b main\nmain:\n    ret\n";
    let image = assemble(source).unwrap();
    // _start is the entry, so e_entry == base + header size.
    assert_eq!(elf_entry(&image), 0x40_0078);
    // `b main` at offset 0 branches forward by 4: 0x14000001.
    let code = &image[120..124];
    assert_eq!(code, &[0x01, 0x00, 0x00, 0x14]);
  }

  #[test]
  fn reports_unknown_instructions_with_context() {
    let err = assemble(".text\nmain:\n    frobnicate x0\n").unwrap_err();
    let text = err.to_string();
    assert!(text.contains("frobnicate"), "{}", text);
    assert!(text.contains("offset"), "{}", text);
  }

  #[test]
  fn rejects_missing_entry_points() {
    let err = assemble(".text\n    ret\n").unwrap_err();
    assert!(err.to_string().contains("entry point"), "{}", err);
  }

  /// Dev-only oracle hook: `LIGHTVM_CORPUS=<file> LIGHTVM_OUT=<hexfile>`
  /// dumps the assembled image payload (after the 120-byte ELF headers) as
  /// hex so a keystone script can diff it against the reference assembler.
  #[test]
  fn dump_corpus_for_keystone_oracle() {
    let Ok(path) = std::env::var("LIGHTVM_CORPUS") else {
      return;
    };
    let source = std::fs::read_to_string(&path).expect("read corpus");
    let image = assemble(&source).expect("assemble corpus");
    let payload = &image[120..];
    let hex: String = payload.iter().map(|b| format!("{:02x}", b)).collect();
    let out = std::env::var("LIGHTVM_OUT").expect("LIGHTVM_OUT");
    std::fs::write(out, hex).expect("write hex dump");
  }
}
