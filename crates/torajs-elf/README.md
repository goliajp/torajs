# torajs-elf

ELF64 format vocabulary: the constants and fixed-size records of the
System V gABI (`Elf64_Ehdr`, `Elf64_Phdr`, `Elf64_Shdr`, `Elf64_Sym`,
`Elf64_Rela`)
and the relocation types of AArch64 (AAELF64) and x86-64 (System V
x86-64 psABI), with little-endian encode / decode.

- `no_std` without `alloc`, no dependencies, no `unsafe`
- names follow `<elf.h>`, so code using it can be checked against it
  field by field
- records decode from (`parse`) and encode to (`to_bytes`) fixed-size
  little-endian byte arrays
- `aarch64_reloc_name` / `x86_64_reloc_name` map a relocation type
  to its name
- `tls_model` / `x86_64_tls_model` sort an AArch64 / x86-64
  relocation type into its TLS access model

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
