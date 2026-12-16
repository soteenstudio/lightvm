/*
 * Copyright 2025-2026 SoTeen Studio
 *
 * Licensed under the Apache License, Version 2.0 (the "License")
 * you may not use this file except in compliance with the License.
 * You may obtain a copy of the License at
 *
 * http://www.apache.org/licenses/LICENSE-2.0
 */

//! Minimal ELF64 writer for the assembled program: a single RWX PT_LOAD
//! segment at the default AArch64 Linux base address, so the binary runs
//! under qemu-user or a native aarch64 kernel without any linker.

use super::encode::Program;

const ELF_BASE: u64 = 0x40_0000;
const ELF_HEADER_SIZE: usize = 64;
const PHDR_SIZE: usize = 56;

/// Wraps the flat program image (code + data + rodata) into an ELF64
/// little-endian executable for `EM_AARCH64`.
pub(crate) fn write_elf(program: &Program) -> Vec<u8> {
  let offset = (ELF_HEADER_SIZE + PHDR_SIZE) as u64;
  let filesz = offset + program.bytes.len() as u64;
  // Headers occupy the first bytes of the load segment, so payload offset
  // `entry` lives at vaddr ELF_BASE + offset + entry.
  let entry_vaddr = ELF_BASE + offset + program.entry as u64;

  let mut out = Vec::with_capacity(filesz as usize);

  // ELF header.
  out.extend_from_slice(&[0x7f, b'E', b'L', b'F']); // magic
  out.push(2); // ELFCLASS64
  out.push(1); // ELFDATA2LSB
  out.push(1); // EV_CURRENT
  out.push(0); // ELFOSABI_NONE
  out.extend_from_slice(&[0; 8]); // padding
  out.extend_from_slice(&2u16.to_le_bytes()); // e_type = ET_EXEC
  out.extend_from_slice(&0xB7u16.to_le_bytes()); // e_machine = EM_AARCH64
  out.extend_from_slice(&1u32.to_le_bytes()); // e_version
  out.extend_from_slice(&entry_vaddr.to_le_bytes()); // e_entry
  out.extend_from_slice(&(ELF_HEADER_SIZE as u64).to_le_bytes()); // e_phoff
  out.extend_from_slice(&0u64.to_le_bytes()); // e_shoff (no section table)
  out.extend_from_slice(&0u32.to_le_bytes()); // e_flags
  out.extend_from_slice(&(ELF_HEADER_SIZE as u16).to_le_bytes()); // e_ehsize
  out.extend_from_slice(&(PHDR_SIZE as u16).to_le_bytes()); // e_phentsize
  out.extend_from_slice(&1u16.to_le_bytes()); // e_phnum
  out.extend_from_slice(&0u16.to_le_bytes()); // e_shentsize
  out.extend_from_slice(&0u16.to_le_bytes()); // e_shnum
  out.extend_from_slice(&0u16.to_le_bytes()); // e_shstrndx

  // Program header: one RWX load segment covering headers + image.
  out.extend_from_slice(&1u32.to_le_bytes()); // p_type = PT_LOAD
  out.extend_from_slice(&7u32.to_le_bytes()); // p_flags = RWX
  out.extend_from_slice(&0u64.to_le_bytes()); // p_offset
  out.extend_from_slice(&ELF_BASE.to_le_bytes()); // p_vaddr
  out.extend_from_slice(&ELF_BASE.to_le_bytes()); // p_paddr
  out.extend_from_slice(&filesz.to_le_bytes()); // p_filesz
  out.extend_from_slice(&filesz.to_le_bytes()); // p_memsz
  out.extend_from_slice(&0x1000u64.to_le_bytes()); // p_align

  out.extend_from_slice(&program.bytes);
  out
}

#[cfg(test)]
mod tests {
  use super::*;

  fn minimal_program() -> Program {
    Program {
      bytes: vec![0xC0, 0x03, 0x5F, 0xD6], // ret
      entry: 0,
    }
  }

  #[test]
  fn writes_a_valid_elf64_header_with_entry_point() {
    let image = write_elf(&minimal_program());
    assert_eq!(&image[0..4], b"\x7fELF");
    assert_eq!(image[4], 2); // 64-bit
    assert_eq!(image[5], 1); // little-endian
    let e_type = u16::from_le_bytes([image[16], image[17]]);
    assert_eq!(e_type, 2); // ET_EXEC
    let e_machine = u16::from_le_bytes([image[18], image[19]]);
    assert_eq!(e_machine, 0xB7); // EM_AARCH64
    let e_entry = u64::from_le_bytes(image[24..32].try_into().unwrap());
    // main sits at payload offset 0 → after the 120-byte header prefix.
    assert_eq!(e_entry, ELF_BASE + 120);
    // Program header starts at byte 64: p_type@64, p_flags@68, p_filesz@96.
    let p_type = u32::from_le_bytes(image[64..68].try_into().unwrap());
    assert_eq!(p_type, 1); // PT_LOAD
    let p_flags = u32::from_le_bytes(image[68..72].try_into().unwrap());
    assert_eq!(p_flags, 7); // RWX
    let p_filesz = u64::from_le_bytes(image[96..104].try_into().unwrap());
    assert_eq!(p_filesz as usize, image.len());
    // Instruction image follows the headers untouched.
    assert_eq!(
      &image[ELF_HEADER_SIZE + PHDR_SIZE..],
      &[0xC0, 0x03, 0x5F, 0xD6]
    );
  }
}
