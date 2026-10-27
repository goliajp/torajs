# Changelog

All notable changes to `torajs-macho` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `header`: `MachHeader64` (`mach_header_64`) with `arm64_object`,
  `parse`, `splits_at_symbols`, `to_bytes` and `write_over`; the
  `MH_MAGIC_64`, `CPU_TYPE_ARM64`, `CPU_SUBTYPE_ARM64_ALL` constants,
  the `MH_OBJECT` / `MH_EXECUTE` file types and the `MH_*` header flags.
- `load_command`: the `LC_*` tags of the fixed-size load commands,
  `LC_REQ_DYLD`, `PLATFORM_MACOS` and the fixed command sizes.
- `segment`: `LC_SEGMENT_64`, the `VM_PROT_*` bits, the `S_*` section
  types and attributes, `SECTION_TYPE`, and the `segment_command_64` /
  `section_64` sizes.
- `symtab`: `SymtabCommand` (`symtab_command`) and `Nlist64`
  (`nlist_64`) with `to_bytes`, and the `N_*` / `NO_SECT` constants.
- `reloc`: `RelocationInfo` (`relocation_info`) with the arm64
  builders and `to_bytes`, and the `ARM64_RELOC_*` types.
- `no_std` without `alloc`; no dependencies; no `unsafe`.
