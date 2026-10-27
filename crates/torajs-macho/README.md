# torajs-macho

Mach-O 64-bit format vocabulary: the constants and fixed-size records
of `<mach-o/loader.h>`, `<mach-o/nlist.h>` and `<mach-o/reloc.h>`
(arm64 relocation types), with little-endian encode / decode.

- `no_std` (uses `alloc`), no dependencies, no `unsafe`
- names follow the C headers, so code using it can be checked against
  them field by field

```rust
use torajs_macho::{MachHeader64, MH_MAGIC_64, LC_SYMTAB};

let mut bytes = Vec::new();
MachHeader64::arm64_object().write_to(&mut bytes);
let header = MachHeader64::parse(&bytes).unwrap();
assert_eq!(header.magic, MH_MAGIC_64);
assert_eq!(LC_SYMTAB, 0x2);
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
