# torajs-elf

ELF64 format vocabulary: the constants and fixed-size records of the
System V gABI (`Elf64_Ehdr`, `Elf64_Phdr`, `Elf64_Shdr`, `Elf64_Sym`,
`Elf64_Rela`)
and the AArch64 relocation types of AAELF64, with little-endian
encode / decode.

- `no_std` without `alloc`, no dependencies, no `unsafe`
- names follow `<elf.h>`, so code using it can be checked against it
  field by field
- records decode from (`parse`) and encode to (`to_bytes`) fixed-size
  little-endian byte arrays
- `tls_model` sorts an AArch64 relocation type into its TLS access
  model

```rust
use torajs_elf::{Elf64Rela, R_AARCH64_CALL26};

let rela = Elf64Rela::new(0x10, 7, R_AARCH64_CALL26, 0);
let back = Elf64Rela::parse(&rela.to_bytes()).unwrap();
assert_eq!((back.sym(), back.r_type()), (7, R_AARCH64_CALL26));
```

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE))
- MIT license ([LICENSE-MIT](LICENSE-MIT))

at your option.
