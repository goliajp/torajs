# torajs-macho

Mach-O 64-bit format vocabulary: the constants and fixed-size records
of `<mach-o/loader.h>`, `<mach-o/nlist.h>` and `<mach-o/reloc.h>`
(arm64 relocation types), with little-endian encode / decode.

- `no_std` without `alloc`, no dependencies, no `unsafe`
- names follow the C headers, so code using it can be checked against
  them field by field
- records encode to fixed-size little-endian byte arrays
  (`to_bytes`); the header also decodes (`MachHeader64::parse`)

```rust
use torajs_macho::{MachHeader64, Nlist64, MH_MAGIC_64, N_EXT, N_SECT};

let bytes = MachHeader64::arm64_object().to_bytes();
assert_eq!(MachHeader64::parse(&bytes).unwrap().magic, MH_MAGIC_64);

let sym = Nlist64::defined_extern(1, 1, 0x40).to_bytes();
assert_eq!(sym[4], N_SECT | N_EXT);
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
