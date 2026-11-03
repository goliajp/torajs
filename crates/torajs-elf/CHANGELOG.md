# Changelog

All notable changes to `torajs-elf` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `ParseError`, the error of every record's `parse` (`Display`,
  `core::error::Error`, `#[non_exhaustive]`).
- `header`: `Elf64Ehdr` (`Elf64_Ehdr`) with `parse` and `to_bytes`,
  the `e_ident` indices and values, `ET_REL` / `ET_EXEC` and
  `EM_AARCH64` / `EM_X86_64`.
- `section`: `Elf64Shdr` (`Elf64_Shdr`) with `parse`, `to_bytes` and
  `has_file_bytes`; the `SHT_*` types, `SHF_*` flags and `SHN_*`
  reserved indices.
- `symbol`: `Elf64Sym` (`Elf64_Sym`) with `parse`, `to_bytes`, `bind`,
  `kind`, `visibility` and `info_of`; the `STB_*`, `STT_*` and `STV_*`
  values.
- `reloc`: `Elf64Rela` (`Elf64_Rela`) with `new`, `parse`, `to_bytes`,
  `sym` and `r_type`; the AArch64 `R_AARCH64_*` types a static link of
  compiler output meets, `aarch64_reloc_name`, and `TlsModel` /
  `tls_model`.
- `reloc`: the x86-64 `R_X86_64_*` types of the System V x86-64
  psABI (0-38, 41, 42), `x86_64_reloc_name` and `x86_64_tls_model`.
- `no_std` without `alloc`; no dependencies; no `unsafe`.
