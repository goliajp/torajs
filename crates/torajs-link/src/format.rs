//! The object-format axis of the linker. A format is a type, not a
//! value: every function on the link path that reads a format constant
//! is generic over `F: ObjectFormat`, and `tr build` picks the one
//! instance once, after parsing `--target`. Nothing on the link path
//! branches on the format at run time, the same shape as mold's
//! `Context<E>` and LLD's `template <class ELFT>`.

/// Constants of an executable format that the layout and the writer
/// read. A new format is a new unit type implementing this trait.
pub trait ObjectFormat: Copy + Default + core::fmt::Debug + 'static {
    /// Segment alignment, both in the file and in memory.
    const PAGE: u64;
    /// Virtual address of the first byte of the file image.
    const IMAGE_BASE: u64;
    /// Prefix the C symbol names carry in this format's symbol tables.
    const SYMBOL_PREFIX: &'static str;
}

/// 64-bit Mach-O as Apple Silicon macOS loads it.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq)]
pub struct MachO;

impl ObjectFormat for MachO {
    // the kernel maps arm64 segments at 16 KiB granularity
    const PAGE: u64 = 0x4000;
    // directly after `__PAGEZERO`'s 4 GiB null guard
    const IMAGE_BASE: u64 = 0x1_0000_0000;
    const SYMBOL_PREFIX: &'static str = "_";
}

#[cfg(test)]
mod tests {
    use super::{MachO, ObjectFormat};

    #[test]
    fn macho_constants_match_the_load_command_constants() {
        assert_eq!(MachO::PAGE, 0x4000);
        assert_eq!(MachO::IMAGE_BASE, crate::lc::PAGEZERO_VMSIZE);
        assert_eq!(MachO::SYMBOL_PREFIX, "_");
    }
}
