//! ELF64 format vocabulary.
//!
//! The constants and fixed-size records of the System V ABI's object
//! file format (`Elf64_Ehdr`, `Elf64_Phdr`, `Elf64_Shdr`, `Elf64_Sym`,
//! `Elf64_Rela`)
//! and the relocation types of AArch64 (the Arm "ELF for the Arm 64-bit
//! Architecture", AAELF64) and x86-64 (the System V x86-64 psABI),
//! spelled field-for-field so a reader or writer can be audited against
//! `<elf.h>`. Records decode from and
//! encode to their little-endian on-disk form, every `parse` failing
//! with the same [`ParseError`]; nothing here knows about
//! any particular reader, writer or linker.
//!
//! `no_std` without `alloc`, no dependencies, no `unsafe`.
//!
//! ```
//! use torajs_elf::{Elf64Rela, Elf64Sym, R_AARCH64_CALL26, STB_GLOBAL, STT_FUNC};
//!
//! let rela = Elf64Rela::new(0x10, 7, R_AARCH64_CALL26, 0);
//! let back = Elf64Rela::parse(&rela.to_bytes()).unwrap();
//! assert_eq!((back.sym(), back.r_type()), (7, R_AARCH64_CALL26));
//!
//! let sym = Elf64Sym::parse(&[0; Elf64Sym::SIZE]).unwrap();
//! assert_ne!(sym.bind(), STB_GLOBAL);
//! assert_ne!(sym.kind(), STT_FUNC);
//! ```

#![no_std]
#![forbid(unsafe_code)]
#![deny(missing_docs, missing_debug_implementations)]

mod error;
pub mod header;
pub mod program;
pub mod reloc;
pub mod section;
pub mod symbol;

mod le;

pub use error::ParseError;
pub use header::{
    EI_CLASS, EI_DATA, EI_NIDENT, EI_VERSION, ELFCLASS64, ELFDATA2LSB, ELFMAG, EM_AARCH64,
    EM_X86_64, ET_EXEC, ET_REL, EV_CURRENT, Elf64Ehdr,
};
pub use program::{Elf64Phdr, PF_R, PF_W, PF_X, PT_GNU_STACK, PT_LOAD, PT_NULL, PT_TLS};
pub use reloc::*;
pub use section::{
    Elf64Shdr, SHF_ALLOC, SHF_EXECINSTR, SHF_GROUP, SHF_INFO_LINK, SHF_MERGE, SHF_STRINGS, SHF_TLS,
    SHF_WRITE, SHN_ABS, SHN_COMMON, SHN_LORESERVE, SHN_UNDEF, SHN_XINDEX, SHT_FINI_ARRAY,
    SHT_GROUP, SHT_INIT_ARRAY, SHT_NOBITS, SHT_NULL, SHT_PREINIT_ARRAY, SHT_PROGBITS, SHT_REL,
    SHT_RELA, SHT_STRTAB, SHT_SYMTAB, SHT_SYMTAB_SHNDX,
};
pub use symbol::{
    Elf64Sym, STB_GLOBAL, STB_LOCAL, STB_WEAK, STT_FILE, STT_FUNC, STT_NOTYPE, STT_OBJECT,
    STT_SECTION, STT_TLS, STV_DEFAULT, STV_HIDDEN,
};
