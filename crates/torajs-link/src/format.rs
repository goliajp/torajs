//! The object-format axis of the linker. A format is a type, not a
//! value: every function on the link path that reads a format constant
//! is generic over `F: ObjectFormat`, and `tr build` picks the one
//! instance once, after parsing `--target`. Nothing on the link path
//! branches on the format at run time, the same shape as mold's
//! `Context<E>` and LLD's `template <class ELFT>`. The instance itself
//! carries what the format leaves open: the instruction set its
//! executables are for.

pub use crate::elf::read::member_obj::ElfMachine;
pub use crate::macho::cpu::MachOCpu;
pub use crate::member_record::{
    MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SectionRecord, SymbolPlace,
    SymbolRecord, SymbolScope,
};

pub use crate::symbol::{Definition, Made, Origin, ProgramKind, ProgramName, StandIn, Symbol};

use crate::link_config::LinkConfig;
use torajs_target::Isa;

/// Constants of an executable format that the layout and the writer
/// read. A new format is a new type implementing this trait.
pub trait ObjectFormat: Copy + core::fmt::Debug + 'static {
    /// Segment alignment, both in the file and in memory.
    const PAGE: u64;
    /// Virtual address of the first byte of the file image.
    const IMAGE_BASE: u64;
    /// Prefix the C symbol names carry in this format's symbol tables.
    const SYMBOL_PREFIX: &'static str;
    /// Spelling shared by all executable entry wrappers.
    const ENTRY_SYMBOL: &'static str = "_main";
    fn c_symbol(name: &str) -> Symbol {
        crate::symbol::c_symbol::<Self>(name)
    }
    /// The instruction set this instance's executables are for, the one
    /// the user functions must be compiled for.
    fn isa(self) -> Isa;
    /// Why a link in this format fails.
    type LinkError: core::fmt::Debug;
    /// Link `cfg` into the bytes of an executable, for a process that
    /// exits once they are written.
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError>;
    /// [`Self::link_for_exit`] given the overlays of `cfg.image`: a
    /// format that links against them links again against the first
    /// one defining every name the image leaves unresolved.
    fn link_for_exit_over(
        cfg: LinkConfig<Self>,
        overlays: &[&[u8]],
    ) -> Result<Vec<u8>, Self::LinkError> {
        let _ = overlays;
        Self::link_for_exit(cfg)
    }
}

/// A runtime symbol as one format spells it: borrowed from the
/// Mach-O-spelled table entry when that spelling ends in it, which
/// covers every format whose prefix is a suffix of Mach-O's.
pub type Spelled = std::borrow::Cow<'static, str>;

/// `macho`, a runtime symbol in Mach-O's spelling (the form the link
/// policy's name tables are written in), as a format whose C symbols
/// carry `prefix` spells it. Not generic over the format: one copy of
/// the policy serves every format.
pub fn respell_macho(prefix: &str, macho: &'static str) -> Spelled {
    let c = c_name(macho);
    if MachO::SYMBOL_PREFIX.ends_with(prefix) {
        Spelled::Borrowed(&macho[macho.len() - c.len() - prefix.len()..])
    } else {
        Spelled::Owned([prefix, c].concat())
    }
}

/// [`respell_macho`] of each of `machos`.
pub fn respell_all(prefix: &str, machos: &[&'static str]) -> Vec<Spelled> {
    machos.iter().map(|m| respell_macho(prefix, m)).collect()
}

/// Whether `name`, spelled with `prefix`, is one of `machos` in
/// Mach-O's spelling: [`respell_macho`] without the copy.
pub fn names_macho(prefix: &str, name: &str, machos: &[&str]) -> bool {
    name.strip_prefix(prefix)
        .is_some_and(|c| machos.iter().any(|m| c_name(m) == c))
}

/// The C name of `macho`, a symbol in Mach-O's spelling.
pub fn c_name(macho: &str) -> &str {
    macho
        .strip_prefix(MachO::SYMBOL_PREFIX)
        .unwrap_or_else(|| panic!("{macho} is not a Mach-O C symbol"))
}

/// 64-bit Mach-O as macOS loads it, for one CPU.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct MachO {
    /// The executable's `cputype`: every runtime member must be an
    /// object for it, and the user functions are compiled for it.
    pub cpu: MachOCpu,
}

impl MachO {
    /// Mach-O for Apple Silicon.
    pub const ARM64: MachO = MachO {
        cpu: MachOCpu::Arm64,
    };
    /// `__PAGEZERO`'s vmsize: the whole 32-bit address range, so a
    /// null dereference traps.
    pub const PAGEZERO_VMSIZE: u64 = 0x1_0000_0000;
}

impl ObjectFormat for MachO {
    // the kernel maps arm64 segments at 16 KiB granularity; an x86-64
    // kernel at 4 KiB, of which 16 KiB is a multiple, and dyld takes
    // either size as a chained-fixups page
    const PAGE: u64 = 0x4000;
    // directly after `__PAGEZERO`'s 4 GiB null guard
    const IMAGE_BASE: u64 = 0x1_0000_0000;
    const SYMBOL_PREFIX: &'static str = "_";
    fn isa(self) -> Isa {
        self.cpu.isa()
    }
    type LinkError = crate::archive_link::ArchiveLayoutError;
    #[inline]
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError> {
        crate::macho::write::archive_emit::link_to_exec_for_exit(cfg)
    }
    #[inline]
    fn link_for_exit_over(
        cfg: LinkConfig<Self>,
        overlays: &[&[u8]],
    ) -> Result<Vec<u8>, Self::LinkError> {
        crate::macho::write::archive_emit_retry::link_to_exec_for_exit_over(cfg, overlays)
    }
}

/// 64-bit little-endian ELF as a Linux kernel loads it, statically
/// linked, for one instruction set.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub struct Elf64 {
    /// The executable's `e_machine`: every runtime member must be an
    /// object for it, and the user functions are compiled for it.
    pub machine: ElfMachine,
}

impl ObjectFormat for Elf64 {
    // an AArch64 kernel is built for 4, 16 or 64 KiB pages; segments
    // aligned to the largest load on every one of them, and on an
    // x86-64 kernel's 4 KiB pages too
    const PAGE: u64 = 0x1_0000;
    // the conventional base of a fixed-address executable, 4 MiB of
    // null guard below it
    const IMAGE_BASE: u64 = 0x40_0000;
    const SYMBOL_PREFIX: &'static str = "";
    fn isa(self) -> Isa {
        match self.machine {
            ElfMachine::Aarch64 => Isa::Aarch64,
            ElfMachine::X86_64 => Isa::X86_64,
        }
    }
    type LinkError = crate::elf::link::ElfLinkError;
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError> {
        crate::elf::link::link_elf(cfg)
    }
}

/// An x64 PE32+ executable as Windows loads it, its C runtime the
/// pieces the link synthesizes ([`crate::coff`] reads and writes x64
/// only).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct Pe;

impl ObjectFormat for Pe {
    const PAGE: u64 = crate::coff::write::layout::SECTION_ALIGNMENT as u64;
    const IMAGE_BASE: u64 = crate::coff::write::layout::IMAGE_BASE;
    const SYMBOL_PREFIX: &'static str = "";
    fn isa(self) -> Isa {
        Isa::X86_64
    }
    type LinkError = crate::coff::link::PeLinkError;
    // inline keeps the PE link out of every tr that never names this
    // format: the code is generated where a caller instantiates it
    #[inline]
    fn link_for_exit(cfg: LinkConfig<Self>) -> Result<Vec<u8>, Self::LinkError> {
        crate::coff::link::link_pe_config(&cfg)
    }
}

#[cfg(test)]
mod tests {
    use super::{Elf64, MachO, ObjectFormat, names_macho, respell_macho};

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

    #[test]
    fn a_macho_runtime_name_reads_in_each_spelling() {
        let macho = "___torajs_cycle_buffer";
        assert_eq!(respell_macho(MachO::SYMBOL_PREFIX, macho), macho);
        assert_eq!(
            respell_macho(Elf64::SYMBOL_PREFIX, macho),
            "__torajs_cycle_buffer"
        );
        assert!(names_macho("", "__torajs_cycle_buffer", &[macho]));
        assert!(!names_macho("_", "__torajs_cycle_buffer", &[macho]));
    }
}
