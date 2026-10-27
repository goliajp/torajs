//! Mach-O 64-bit format vocabulary.
//!
//! The constants and fixed-size records of Apple's
//! `<mach-o/loader.h>`, `<mach-o/nlist.h>` and `<mach-o/reloc.h>`
//! (with the arm64 relocation types of `<mach-o/arm64/reloc.h>`),
//! spelled field-for-field so a reader or writer can be audited
//! against the headers. Records encode to and decode from their
//! little-endian on-disk form; nothing here knows about any
//! particular reader, writer or linker.
//!
//! `no_std` with `alloc` (the encoders append to a `Vec<u8>`), no
//! dependencies, no `unsafe`.

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod header;
pub mod load_command;
pub mod reloc;
pub mod segment;
pub mod symtab;
mod write;

pub use header::{
    CPU_SUBTYPE_ARM64_ALL, CPU_TYPE_ARM64, MH_DYLDLINK, MH_EXECUTE, MH_MAGIC_64, MH_NOUNDEFS,
    MH_OBJECT, MH_PIE, MH_SUBSECTIONS_VIA_SYMBOLS, MH_TWOLEVEL, MachHeader64,
};
pub use load_command::{
    DYSYMTAB_CMDSIZE, LC_BUILD_VERSION, LC_CODE_SIGNATURE, LC_DYLD_CHAINED_FIXUPS, LC_DYSYMTAB,
    LC_LOAD_DYLIB, LC_LOAD_DYLINKER, LC_MAIN, LC_REQ_DYLD, LINKEDIT_DATA_CMDSIZE, MAIN_CMDSIZE,
    PLATFORM_MACOS,
};
pub use reloc::{
    ARM64_RELOC_ADDEND, ARM64_RELOC_BRANCH26, ARM64_RELOC_GOT_LOAD_PAGE21,
    ARM64_RELOC_GOT_LOAD_PAGEOFF12, ARM64_RELOC_PAGE21, ARM64_RELOC_PAGEOFF12,
    ARM64_RELOC_SUBTRACTOR, ARM64_RELOC_TLVP_LOAD_PAGE21, ARM64_RELOC_TLVP_LOAD_PAGEOFF12,
    ARM64_RELOC_UNSIGNED, RELOCATION_INFO_SIZE, RelocationInfo,
};
pub use segment::{
    LC_SEGMENT_64, S_4BYTE_LITERALS, S_8BYTE_LITERALS, S_16BYTE_LITERALS, S_ATTR_LIVE_SUPPORT,
    S_ATTR_NO_DEAD_STRIP, S_ATTR_PURE_INSTRUCTIONS, S_ATTR_SOME_INSTRUCTIONS, S_CSTRING_LITERALS,
    S_GB_ZEROFILL, S_LAZY_SYMBOL_POINTERS, S_MOD_INIT_FUNC_POINTERS, S_NON_LAZY_SYMBOL_POINTERS,
    S_REGULAR, S_SYMBOL_STUBS, S_TERM_FUNC_POINTERS, S_THREAD_LOCAL_REGULAR,
    S_THREAD_LOCAL_VARIABLES, S_THREAD_LOCAL_ZEROFILL, S_ZEROFILL, SECTION_64_SIZE, SECTION_TYPE,
    SEGMENT_COMMAND_64_SIZE, VM_PROT_EXECUTE, VM_PROT_READ, VM_PROT_RWX, VM_PROT_WRITE,
};
pub use symtab::{
    LC_SYMTAB, N_EXT, N_NO_DEAD_STRIP, N_SECT, N_STAB, N_TYPE, N_UNDF, NLIST_64_SIZE, NO_SECT,
    Nlist64, SYMTAB_COMMAND_SIZE, SymtabCommand,
};
