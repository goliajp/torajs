# torajs-pe

PE32+ / COFF format vocabulary: the constants and fixed-size records of
the Microsoft PE and COFF specification that a 64-bit object reader and
image writer meet, with little-endian encode / decode.

- `no_std` without `alloc`, no dependencies, no `unsafe`
- names follow `<winnt.h>`, so code using it can be checked against it
  field by field
- images: `DosHeader` and `DOS_STUB`, `CoffFileHeader`,
  `OptionalHeader64` with its 16 `DataDirectory` entries,
  `SectionHeader`, `ImportDescriptor` / `ImportThunk64` / `HintName`,
  `TlsDirectory64`, `BaseRelocationBlock` / `BaseRelocation`,
  `RuntimeFunction` and `UnwindInfo` (x64 unwind data, encoded from
  prolog operations)
- image writing: `write_headers` for the headers and section table,
  `ImportTables` for the import tables as one block
- objects: `CoffSymbol` with `AuxSectionDefinition` (COMDAT selection)
  and `AuxWeakExternal`, `StringTable`, `CoffRelocation` and the
  `IMAGE_REL_AMD64_*` types
- archives (`.lib`): `members`, `MemberHeader`, `MemberName`, both
  linker members, the long names, and `ImportObjectHeader`
- fixed-size records decode from (`parse`) and encode to (`to_bytes`)
  byte arrays; variable-size ones are views over the caller's bytes

```rust
use torajs_pe::{CoffRelocation, IMAGE_REL_AMD64_REL32, amd64_reloc_name};

let r = CoffRelocation { virtual_address: 0x1c, symbol_table_index: 9, kind: IMAGE_REL_AMD64_REL32 };
let back = CoffRelocation::parse(&r.to_bytes()).unwrap();
assert_eq!(amd64_reloc_name(back.kind), Some("IMAGE_REL_AMD64_REL32"));
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
