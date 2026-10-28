//! The object-format axis of the linker. A format is a type, not a
//! value: every function on the link path that reads a format constant
//! is generic over `F: ObjectFormat`, and `tr build` picks the one
//! instance once, after parsing `--target`. Nothing on the link path
//! branches on the format at run time, the same shape as mold's
//! `Context<E>` and LLD's `template <class ELFT>`.

pub use crate::member_record::{
    MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SectionRecord, SymbolPlace,
    SymbolRecord, SymbolScope,
};

use crate::link_config::LinkConfig;

/// Constants of an executable format that the layout and the writer
/// read. A new format is a new unit type implementing this trait.
pub trait ObjectFormat: Copy + Default + core::fmt::Debug + 'static {
    /// Segment alignment, both in the file and in memory.
    const PAGE: u64;
    /// Virtual address of the first byte of the file image.
    const IMAGE_BASE: u64;
    /// Prefix the C symbol names carry in this format's symbol tables.
    const SYMBOL_PREFIX: &'static str;
    /// Whether the link runs the elide: applies
    /// [`LinkConfig::guarded_stubs`] and [`LinkConfig::elidable_sites`],
    /// dropping a call or standing a stub in for a runtime definition
    /// once it proves the program cannot need it. A link that does not
    /// is handed neither.
    const ELIDES: bool;
    /// The symbol `name`, a C name, as this format spells it.
    fn c_symbol(name: &str) -> String {
        [Self::SYMBOL_PREFIX, name].concat()
    }
    /// Why a link in this format fails.
    type LinkError: core::fmt::Debug;
    /// Link `cfg` into the bytes of an executable, for a process that
    /// exits once they are written.
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError>;
}

/// 64-bit Mach-O as Apple Silicon macOS loads it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct MachO;

impl MachO {
    /// `__PAGEZERO`'s vmsize: the whole 32-bit address range, so a
    /// null dereference traps.
    pub const PAGEZERO_VMSIZE: u64 = 0x1_0000_0000;
}

impl ObjectFormat for MachO {
    // the kernel maps arm64 segments at 16 KiB granularity
    const PAGE: u64 = 0x4000;
    // directly after `__PAGEZERO`'s 4 GiB null guard
    const IMAGE_BASE: u64 = 0x1_0000_0000;
    const SYMBOL_PREFIX: &'static str = "_";
    const ELIDES: bool = true;
    type LinkError = crate::archive_link::ArchiveLayoutError;
    #[inline]
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError> {
        crate::macho::write::archive_emit::link_to_exec_for_exit(cfg)
    }
}

/// 64-bit little-endian ELF as an AArch64 Linux kernel loads it,
/// statically linked.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Elf64;

impl ObjectFormat for Elf64 {
    // an AArch64 kernel is built for 4, 16 or 64 KiB pages; segments
    // aligned to the largest load on every one of them
    const PAGE: u64 = 0x1_0000;
    // the conventional base of a fixed-address executable, 4 MiB of
    // null guard below it
    const IMAGE_BASE: u64 = 0x40_0000;
    const SYMBOL_PREFIX: &'static str = "";
    const ELIDES: bool = false;
    type LinkError = crate::elf::link::ElfLinkError;
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError> {
        crate::elf::link::link_elf(&cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::{Elf64, MachO, ObjectFormat};

    #[test]
    fn macho_constants_match_the_load_command_constants() {
        assert_eq!(MachO::PAGE, 0x4000);
        assert_eq!(MachO::IMAGE_BASE, MachO::PAGEZERO_VMSIZE);
        assert_eq!(MachO::SYMBOL_PREFIX, "_");
    }

    #[test]
    fn elf_segments_align_to_the_largest_aarch64_page() {
        assert_eq!(Elf64::PAGE, 65536);
        assert!(Elf64::IMAGE_BASE.is_multiple_of(Elf64::PAGE));
        assert_eq!(Elf64::SYMBOL_PREFIX, "");
    }
}
