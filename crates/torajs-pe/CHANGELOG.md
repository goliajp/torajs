# Changelog

All notable changes to `torajs-pe` are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Changed

These break code written against the earlier unreleased API.

- `write_headers` and `ImportTables::write` return
  `Result<usize, WriteError>` instead of `Option<usize>`: the error
  says whether the output was too short, the file header disagreed
  with the optional header or the section table, a name was empty or
  held a NUL, or an address passed its field.
- `headers_len` returns `Option<usize>`, `None` when the length
  passes `usize::MAX`.
- `ImportDll` is `#[non_exhaustive]`; build one with
  `ImportDll::new`, a `const fn`.

### Added

- `RuntimeFunction`, `UnwindInfo`, `UnwindCode`, `UnwindOp` and the
  `UWOP_*` / `UNW_FLAG_*` constants: the x64 function table, with an
  `UNWIND_INFO` encoder that takes the prolog's operations in order and
  picks each one's shortest form.
- `WriteError::BadUnwindCode`.
- `WriteError`, the error of the image writers (`Display`,
  `core::error::Error`, `#[non_exhaustive]`).

- `ParseError`, the error of every `parse` (`Display`,
  `core::error::Error`, `#[non_exhaustive]`).
- `dos`: `DosHeader` (`IMAGE_DOS_HEADER`), `DOS_STUB`, `PE_SIGNATURE`
  and `coff_header_offset`.
- `file_header`: `CoffFileHeader` (`IMAGE_FILE_HEADER`), the
  `IMAGE_FILE_MACHINE_*` values for AMD64 and ARM64, and the
  `IMAGE_FILE_*` characteristics.
- `optional`: `OptionalHeader64` (`IMAGE_OPTIONAL_HEADER64`), the
  `IMAGE_SUBSYSTEM_*` values and the `IMAGE_DLLCHARACTERISTICS_*`
  flags; `directory`: `DataDirectory` and the
  `IMAGE_DIRECTORY_ENTRY_*` indices.
- `section`: `SectionHeader` (`IMAGE_SECTION_HEADER`) with short and
  `/<offset>` names, the `IMAGE_SCN_*` flags and `section_alignment`.
- `symbol`: `CoffSymbol` (`IMAGE_SYMBOL`), the special section
  numbers, the type values and the `IMAGE_SYM_CLASS_*` storage
  classes; `auxiliary`: `AuxSectionDefinition` with the
  `IMAGE_COMDAT_SELECT_*` values and `AuxWeakExternal`; `strtab`:
  `StringTable` and `Name`.
- `reloc`: `CoffRelocation` (`IMAGE_RELOCATION`), the
  `IMAGE_REL_AMD64_*` types and `amd64_reloc_name`.
- `import`: `ImportDescriptor` (`IMAGE_IMPORT_DESCRIPTOR`),
  `ImportThunk64` and `HintName`.
- `tls`: `TlsDirectory64` (`IMAGE_TLS_DIRECTORY64`).
- `image`: `write_headers` (DOS header, stub, PE signature, file and
  optional headers, section table), `headers_len`, `align_up` and
  `PE_HEADER_OFFSET`.
- `import_table`: `ImportTables` and `ImportDll`, the import
  directory, lookup and address tables, hint/name entries and DLL
  names laid out and encoded as one block, with each IAT slot's
  offset.
- `section`: `alignment_characteristics`, the inverse of
  `section_alignment`.
- `basereloc`: `BaseRelocationBlock` (`IMAGE_BASE_RELOCATION`),
  `BaseRelocation` and the `IMAGE_REL_BASED_*` types.
- `archive`: `members`, `MemberHeader`, `MemberName`,
  `long_member_name`, `FirstLinkerMember`, `SecondLinkerMember` and
  `ImportObjectHeader` (`IMPORT_OBJECT_HEADER`).
- `no_std` without `alloc`; no dependencies; no `unsafe`.
- `BaseRelocationBlock::size_for` returns `None` when the size does not
  fit a `u32`.
- The archive member walk yields `ParseError::MemberOffsetOverflow` for
  a member that starts past `u32::MAX`; `MemberHeader::short_name`
  rejects an empty name. `Members` and `LinkerSymbols` are
  `FusedIterator`.
