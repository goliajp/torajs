//! The object-format axis of the linker. A format is a type, not a
//! value: every function on the link path that reads a format constant
//! is generic over `F: ObjectFormat`, and `tr build` picks the one
//! instance once, after parsing `--target`. Nothing on the link path
//! branches on the format at run time, the same shape as mold's
//! `Context<E>` and LLD's `template <class ELFT>`.

use crate::macho::read::archive::ArMember;
use crate::macho::read::member_reloc::{MemberRelocEntry, MemberRelocError};
use crate::macho::read::member_sections::MemberSectionInfo;

/// Constants of an executable format that the layout and the writer
/// read. A new format is a new unit type implementing this trait.
pub trait ObjectFormat: Copy + Default + core::fmt::Debug + 'static {
    /// Segment alignment, both in the file and in memory.
    const PAGE: u64;
    /// Virtual address of the first byte of the file image.
    const IMAGE_BASE: u64;
    /// Prefix the C symbol names carry in this format's symbol tables.
    const SYMBOL_PREFIX: &'static str;
    /// A member object file of a runtime archive, in this format.
    type MemberObj<'a>: MemberObject<'a>;
}

/// A member object file of a runtime archive as the link reads it:
/// sections by ordinal, each section's reloc table and payload.
pub trait MemberObject<'a>: Sized {
    /// Read `member`'s headers.
    fn parse(member: ArMember<'a>) -> Result<Self, MemberRelocError>;
    /// Every section in ordinal order.
    fn sections(&self) -> &[MemberSectionInfo];
    /// The section holding the member's code.
    fn text_section(&self) -> Option<&MemberSectionInfo>;
    /// The reloc table of section `ord`; empty when there is none.
    fn section_relocs(&self, ord: u8) -> Result<Vec<MemberRelocEntry>, MemberRelocError>;
    /// The reloc table of [`MemberObject::text_section`].
    fn text_relocs(&self) -> Result<Vec<MemberRelocEntry>, MemberRelocError>;
    /// The payload of section `ord`.
    fn payload(&self, ord: u8) -> Vec<u8>;
    /// Write the payload of section `ord` over `out`, which is exactly
    /// as long.
    fn payload_to(&self, ord: u8, out: &mut [u8]);
    /// Append the payload of section `ord` to `buf`.
    fn payload_into(&self, ord: u8, buf: &mut Vec<u8>);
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
    type MemberObj<'a> = crate::macho::read::member_obj::MemberObj<'a>;
}

#[cfg(test)]
mod tests {
    use super::{MachO, ObjectFormat};

    #[test]
    fn macho_constants_match_the_load_command_constants() {
        assert_eq!(MachO::PAGE, 0x4000);
        assert_eq!(MachO::IMAGE_BASE, MachO::PAGEZERO_VMSIZE);
        assert_eq!(MachO::SYMBOL_PREFIX, "_");
    }
}
