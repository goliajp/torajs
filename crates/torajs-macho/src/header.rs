//! `mach_header_64` — fixed 32-byte file header that every Mach-O
//! 64-bit container starts with.
//!
//! Field-for-field with `<mach-o/loader.h>`:
//!
//! ```text
//!   offset  size  name           note
//!     0      4    magic          MH_MAGIC_64 = 0xFEEDFACF
//!     4      4    cputype        CPU_TYPE_ARM64 = 0x0100000C
//!     8      4    cpusubtype     CPU_SUBTYPE_ARM64_ALL = 0
//!    12      4    filetype       MH_OBJECT = 1 (for `.o`)
//!    16      4    ncmds          number of load commands
//!    20      4    sizeofcmds     total size of all load commands
//!    24      4    flags          MH_* bits; a `.o` from clang
//!                                usually carries
//!                                MH_SUBSECTIONS_VIA_SYMBOLS = 0x2000
//!    28      4    reserved       64-bit form only; always 0
//! ```
//!
//! Total = 32 bytes, little-endian on aarch64 Apple Silicon.

/// `MH_MAGIC_64` — 64-bit Mach-O magic, little-endian host
/// (the on-disk byte order is `CF FA ED FE`).
pub const MH_MAGIC_64: u32 = 0xFEED_FACF;

/// `CPU_TYPE_ARM64` — `CPU_TYPE_ARM (12) | CPU_ARCH_ABI64 (1<<24)`.
/// Defined in `<mach/machine.h>`; spelled as the combined value, the
/// way `otool -h` prints it.
pub const CPU_TYPE_ARM64: u32 = 0x0100_000C;

/// `CPU_SUBTYPE_ARM64_ALL` — generic ARM64 subtype, what every
/// `aarch64-apple-darwin` `.o` produced by clang uses.
pub const CPU_SUBTYPE_ARM64_ALL: u32 = 0x0000_0000;

/// `CPU_TYPE_X86_64` — `CPU_TYPE_X86 (7) | CPU_ARCH_ABI64 (1<<24)`.
pub const CPU_TYPE_X86_64: u32 = 0x0100_0007;

/// `CPU_SUBTYPE_X86_64_ALL` — generic x86-64 subtype.
pub const CPU_SUBTYPE_X86_64_ALL: u32 = 0x0000_0003;

/// `MH_OBJECT` (filetype = 1) — relocatable object file (`.o`), the
/// input a static linker consumes.
pub const MH_OBJECT: u32 = 0x0000_0001;

/// `MH_SUBSECTIONS_VIA_SYMBOLS` — the object's sections may be split
/// at every symbol: no code falls through from one symbol into the
/// next and no reference reaches across one without a reloc. Without
/// it a section is one indivisible unit.
pub const MH_SUBSECTIONS_VIA_SYMBOLS: u32 = 0x0000_2000;

/// `MH_EXECUTE` — `mach_header_64.filetype` for a runnable binary.
pub const MH_EXECUTE: u32 = 0x2;
/// `MH_NOUNDEFS` — every symbol resolved at link time.
pub const MH_NOUNDEFS: u32 = 0x1;
/// `MH_DYLDLINK` — binary uses dyld for loading.
pub const MH_DYLDLINK: u32 = 0x4;
/// `MH_TWOLEVEL` — two-level namespace lookups for dylib symbols.
pub const MH_TWOLEVEL: u32 = 0x80;
/// `MH_PIE` — position-independent executable.
pub const MH_PIE: u32 = 0x0020_0000;
/// `MH_HAS_TLV_DESCRIPTORS` — the image has a `S_THREAD_LOCAL_VARIABLES`
/// section; dyld fills its TLV descriptors (thunk and key) at load
/// only when this bit is set.
pub const MH_HAS_TLV_DESCRIPTORS: u32 = 0x0080_0000;

/// In-memory representation of `mach_header_64`. Every field maps
/// 1:1 to a 4-byte slot in the on-disk layout. There is no
/// `Default`, which would produce an invalid (`magic = 0`) header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct MachHeader64 {
    /// `magic` — [`MH_MAGIC_64`] for a 64-bit image.
    pub magic: u32,
    /// `cputype` — the CPU family, e.g. [`CPU_TYPE_ARM64`].
    pub cputype: u32,
    /// `cpusubtype` — the variant within `cputype`, e.g.
    /// [`CPU_SUBTYPE_ARM64_ALL`].
    pub cpusubtype: u32,
    /// `filetype` — what the file is: [`MH_OBJECT`], [`MH_EXECUTE`], …
    pub filetype: u32,
    /// `ncmds` — number of load commands that follow the header.
    pub ncmds: u32,
    /// `sizeofcmds` — total size in bytes of those load commands.
    pub sizeofcmds: u32,
    /// `flags` — `MH_*` bits such as [`MH_SUBSECTIONS_VIA_SYMBOLS`] or
    /// [`MH_PIE`].
    pub flags: u32,
    /// `reserved` — present only in the 64-bit header; always 0.
    pub reserved: u32,
}

impl MachHeader64 {
    /// Fixed on-disk size of the struct — 32 bytes.
    pub const SIZE: usize = 32;

    /// Build the canonical `MH_OBJECT` header for an aarch64
    /// Apple-Silicon `.o` with no load commands and no flags yet.
    /// A writer sets `ncmds` / `sizeofcmds` once it knows its load
    /// commands, and may set `MH_SUBSECTIONS_VIA_SYMBOLS` (0x2000) as
    /// clang does. Every zero field is spelled out so the reader sees
    /// what the on-disk bytes will hold.
    pub fn arm64_object() -> Self {
        Self {
            magic: MH_MAGIC_64,
            cputype: CPU_TYPE_ARM64,
            cpusubtype: CPU_SUBTYPE_ARM64_ALL,
            filetype: MH_OBJECT,
            ncmds: 0,
            sizeofcmds: 0,
            flags: 0,
            reserved: 0,
        }
    }

    /// Read the header `bytes` start with: `None` when they are shorter
    /// than [`Self::SIZE`] or do not open with [`MH_MAGIC_64`].
    pub fn parse(bytes: &[u8]) -> Option<Self> {
        let field = |i: usize| u32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
        if bytes.len() < Self::SIZE || field(0) != MH_MAGIC_64 {
            return None;
        }
        Some(Self {
            magic: field(0),
            cputype: field(1),
            cpusubtype: field(2),
            filetype: field(3),
            ncmds: field(4),
            sizeofcmds: field(5),
            flags: field(6),
            reserved: field(7),
        })
    }

    /// Whether the object may be cut at its symbols
    /// ([`MH_SUBSECTIONS_VIA_SYMBOLS`]).
    pub fn splits_at_symbols(&self) -> bool {
        self.flags & MH_SUBSECTIONS_VIA_SYMBOLS != 0
    }

    /// Overwrite the first [`Self::SIZE`] bytes of `bytes` with this
    /// header.
    ///
    /// # Panics
    ///
    /// Panics if `bytes` is shorter than [`Self::SIZE`].
    pub fn write_over(&self, bytes: &mut [u8]) {
        bytes[..Self::SIZE].copy_from_slice(&self.to_bytes());
    }

    /// The 32-byte little-endian on-disk form.
    pub fn to_bytes(&self) -> [u8; Self::SIZE] {
        let fields = [
            self.magic,
            self.cputype,
            self.cpusubtype,
            self.filetype,
            self.ncmds,
            self.sizeofcmds,
            self.flags,
            self.reserved,
        ];
        let mut out = [0u8; Self::SIZE];
        for (slot, value) in out.chunks_exact_mut(4).zip(fields) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Default `MH_OBJECT` header serializes to the exact 32-byte
    /// pattern `otool -h` decodes (annotated):
    ///
    /// ```text
    ///   CF FA ED FE   magic       = 0xFEEDFACF (MH_MAGIC_64)
    ///   0C 00 00 01   cputype     = 0x0100000C (CPU_TYPE_ARM64)
    ///   00 00 00 00   cpusubtype  = 0          (CPU_SUBTYPE_ARM64_ALL)
    ///   01 00 00 00   filetype    = 1          (MH_OBJECT)
    ///   00 00 00 00   ncmds       = 0
    ///   00 00 00 00   sizeofcmds  = 0
    ///   00 00 00 00   flags       = 0
    ///   00 00 00 00   reserved    = 0
    /// ```
    #[test]
    fn arm64_object_default_byte_equal() {
        let buf = MachHeader64::arm64_object().to_bytes();
        let expected: [u8; MachHeader64::SIZE] = [
            0xCF, 0xFA, 0xED, 0xFE, // magic
            0x0C, 0x00, 0x00, 0x01, // cputype
            0x00, 0x00, 0x00, 0x00, // cpusubtype
            0x01, 0x00, 0x00, 0x00, // filetype
            0x00, 0x00, 0x00, 0x00, // ncmds
            0x00, 0x00, 0x00, 0x00, // sizeofcmds
            0x00, 0x00, 0x00, 0x00, // flags
            0x00, 0x00, 0x00, 0x00, // reserved
        ];
        assert_eq!(
            buf, expected,
            "default arm64 MH_OBJECT header bytes diverge from spec layout"
        );
    }

    /// Patching `ncmds`, `sizeofcmds`, and `flags` (the three
    /// fields a writer fills in as it adds load commands) lands at the
    /// right byte offsets — proves the field order matches
    /// `<mach-o/loader.h>` slot-for-slot.
    #[test]
    fn mutated_header_writes_fields_at_correct_offsets() {
        let mut header = MachHeader64::arm64_object();
        header.ncmds = 2;
        header.sizeofcmds = 0x48; // e.g. two LC_SEGMENT_64 stubs
        header.flags = 0x2000; // MH_SUBSECTIONS_VIA_SYMBOLS

        let buf = header.to_bytes();

        // ncmds @ 16..20
        assert_eq!(&buf[16..20], &[0x02, 0x00, 0x00, 0x00]);
        // sizeofcmds @ 20..24
        assert_eq!(&buf[20..24], &[0x48, 0x00, 0x00, 0x00]);
        // flags @ 24..28
        assert_eq!(&buf[24..28], &[0x00, 0x20, 0x00, 0x00]);
        // reserved still 0 @ 28..32
        assert_eq!(&buf[28..32], &[0x00, 0x00, 0x00, 0x00]);
    }

    #[test]
    fn parse_reads_back_what_to_bytes_wrote() {
        let mut header = MachHeader64::arm64_object();
        header.ncmds = 3;
        header.flags = MH_SUBSECTIONS_VIA_SYMBOLS;
        let mut buf = header.to_bytes();
        assert_eq!(MachHeader64::parse(&buf), Some(header));
        assert!(header.splits_at_symbols());
        assert!(!MachHeader64::arm64_object().splits_at_symbols());

        header.flags = 0;
        header.write_over(&mut buf);
        assert_eq!(MachHeader64::parse(&buf), Some(header));
    }

    /// A short buffer or another magic is not a 64-bit Mach-O header.
    #[test]
    fn parse_rejects_short_or_foreign_bytes() {
        let mut buf = MachHeader64::arm64_object().to_bytes();
        assert_eq!(MachHeader64::parse(&buf[..31]), None);
        buf[0] ^= 1;
        assert_eq!(MachHeader64::parse(&buf), None);
        assert_eq!(MachHeader64::parse(b"!<arch>\n"), None);
    }

    #[test]
    fn size_is_32_bytes() {
        let buf = MachHeader64::arm64_object().to_bytes();
        assert_eq!(buf.len(), MachHeader64::SIZE);
        assert_eq!(MachHeader64::SIZE, 32);
    }

    #[test]
    fn magic_constants_match_apple_loader_h() {
        // Sanity — these mirror the macros from `<mach-o/loader.h>`
        // and `<mach/machine.h>`; if any future refactor ever
        // touches the numeric literals, this test pins them.
        assert_eq!(MH_MAGIC_64, 0xFEED_FACF);
        assert_eq!(CPU_TYPE_ARM64, 0x0100_000C);
        assert_eq!(CPU_SUBTYPE_ARM64_ALL, 0);
        assert_eq!(MH_OBJECT, 1);
    }
}
