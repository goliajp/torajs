//! `LC_SYMTAB` load command + `nlist_64` symbol table + string
//! table.
//!
//! Field layout per `<mach-o/loader.h>` + `<mach-o/nlist.h>`:
//!
//! ```text
//!   struct symtab_command {           // 24 bytes total
//!       uint32_t cmd;        // LC_SYMTAB = 0x2
//!       uint32_t cmdsize;    // 24 (fixed)
//!       uint32_t symoff;     // file offset to nlist_64 table
//!       uint32_t nsyms;      // number of symbols
//!       uint32_t stroff;     // file offset to string table
//!       uint32_t strsize;    // size of string table in bytes
//!   };
//!
//!   struct nlist_64 {                 // 16 bytes each
//!       uint32_t n_strx;     // index into string table
//!       uint8_t  n_type;     // N_STAB | N_PEXT | N_TYPE | N_EXT
//!       uint8_t  n_sect;     // 1-based section index, or NO_SECT
//!       uint16_t n_desc;     // see <mach-o/stab.h>
//!       uint64_t n_value;    // address / offset / section-relative
//!   };
//! ```
//!
//! The string table is a flat byte buffer: byte 0 is always `\0`
//! (empty-string sentinel — Apple's convention is that the empty
//! symbol name at index 0 distinguishes "no name" from a real
//! one). Each symbol name is appended NUL-terminated; the `n_strx`
//! slot in `nlist_64` is the byte offset where that name starts.
//! `symoff` / `stroff` are file offsets, known only once a writer has
//! laid out the whole file.

/// Load-command tag for `LC_SYMTAB`. See `<mach-o/loader.h>`.
pub const LC_SYMTAB: u32 = 0x02;

/// On-disk size of `symtab_command` (always 24 — there is no
/// per-command variable payload).
pub const SYMTAB_COMMAND_SIZE: u32 = 24;

/// On-disk size of one `nlist_64` entry.
pub const NLIST_64_SIZE: u32 = 16;

/// `N_TYPE` mask — bits 0xe of `n_type`. The defined symbol types
/// (`N_UNDF`, `N_ABS`, `N_SECT`, `N_INDR`) live in this slot.
pub const N_TYPE: u8 = 0x0e;

/// `n_type` = N_SECT — symbol defined in the section indicated by
/// `n_sect`. The typical `nlist_64` for a `.text` function.
pub const N_SECT: u8 = 0x0e;

/// `n_type` = N_UNDF — undefined symbol (e.g. an external
/// function call site). `n_sect` is `NO_SECT` (0).
pub const N_UNDF: u8 = 0x00;

/// `n_type` = N_ABS — an absolute symbol; `n_value` is its address.
pub const N_ABS: u8 = 0x02;

/// `n_type` = N_INDR — an alias whose `n_value` is the string-table
/// index of the symbol it stands for.
pub const N_INDR: u8 = 0x0a;

/// `N_STAB` mask — any of these bits set marks a debugger (stab)
/// entry rather than a symbol.
pub const N_STAB: u8 = 0xe0;

/// External-symbol bit — OR'd into `n_type` for symbols that are
/// visible to the linker.
pub const N_EXT: u8 = 0x01;

/// `n_desc` bit — no dead stripping for this symbol's atom.
/// rustc sets it for `#[used]` statics; a dead-strip closure must
/// root the covering atom. Mirrors
/// `<mach-o/loader.h>::N_NO_DEAD_STRIP`.
pub const N_NO_DEAD_STRIP: u16 = 0x0020;

/// `n_desc` bit — a weak definition, overridden by a strong one.
pub const N_WEAK_DEF: u16 = 0x0080;

/// `NO_SECT` — sentinel `n_sect` for undefined / absolute symbols.
pub const NO_SECT: u8 = 0x00;

/// Mirror of `symtab_command` without its fixed `cmd` / `cmdsize`
/// words, which [`SymtabCommand::to_bytes`] supplies.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymtabCommand {
    /// `symoff` — file offset of the `nlist_64` table.
    pub symoff: u32,
    /// `nsyms` — number of `nlist_64` entries.
    pub nsyms: u32,
    /// `stroff` — file offset of the string table.
    pub stroff: u32,
    /// `strsize` — size of the string table in bytes.
    pub strsize: u32,
}

impl SymtabCommand {
    /// The empty `LC_SYMTAB` skeleton — all four offset / size
    /// fields zero, to be filled in once the file is laid out.
    pub fn zeroed() -> Self {
        Self {
            symoff: 0,
            nsyms: 0,
            stroff: 0,
            strsize: 0,
        }
    }

    /// The 24-byte little-endian on-disk form, `cmd` and `cmdsize`
    /// included.
    pub fn to_bytes(&self) -> [u8; SYMTAB_COMMAND_SIZE as usize] {
        let fields = [
            LC_SYMTAB,
            SYMTAB_COMMAND_SIZE,
            self.symoff,
            self.nsyms,
            self.stroff,
            self.strsize,
        ];
        let mut out = [0u8; SYMTAB_COMMAND_SIZE as usize];
        for (slot, value) in out.chunks_exact_mut(4).zip(fields) {
            slot.copy_from_slice(&value.to_le_bytes());
        }
        out
    }
}

/// Mirror of `nlist_64`. The whole 16-byte struct serializes
/// little-endian. `n_value` is section-relative for `N_SECT`-typed
/// symbols (= byte offset within the section indicated by
/// `n_sect`) and 0 for `N_UNDF`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Nlist64 {
    /// `n_strx` — byte offset of the symbol's name in the string table.
    pub n_strx: u32,
    /// `n_type` — [`N_STAB`] / `N_PEXT` / [`N_TYPE`] / [`N_EXT`] bits.
    pub n_type: u8,
    /// `n_sect` — 1-based section ordinal, or [`NO_SECT`].
    pub n_sect: u8,
    /// `n_desc` — reference and library-ordinal bits, e.g.
    /// [`N_NO_DEAD_STRIP`].
    pub n_desc: u16,
    /// `n_value` — the symbol's address (or, for a stab, its value).
    pub n_value: u64,
}

impl Nlist64 {
    /// Build an external symbol defined in section `n_sect`
    /// (1-based) at section-relative offset `value`. Matches what
    /// `clang -c` emits for an `__attribute__((visibility("default")))`
    /// non-static function.
    pub fn defined_extern(n_strx: u32, n_sect: u8, value: u64) -> Self {
        Self {
            n_strx,
            n_type: N_SECT | N_EXT,
            n_sect,
            n_desc: 0,
            n_value: value,
        }
    }

    /// Build an undefined external symbol (e.g. a runtime call
    /// site that will be resolved by the linker against a
    /// staticlib).
    pub fn undefined_extern(n_strx: u32) -> Self {
        Self {
            n_strx,
            n_type: N_UNDF | N_EXT,
            n_sect: NO_SECT,
            n_desc: 0,
            n_value: 0,
        }
    }

    /// The 16-byte little-endian on-disk form.
    pub fn to_bytes(&self) -> [u8; NLIST_64_SIZE as usize] {
        let mut out = [0u8; NLIST_64_SIZE as usize];
        out[0..4].copy_from_slice(&self.n_strx.to_le_bytes());
        out[4] = self.n_type;
        out[5] = self.n_sect;
        out[6..8].copy_from_slice(&self.n_desc.to_le_bytes());
        out[8..16].copy_from_slice(&self.n_value.to_le_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn symtab_command_zeroed_writes_24_bytes() {
        let cmd = SymtabCommand::zeroed();
        let buf = cmd.to_bytes();
        assert_eq!(buf.len(), SYMTAB_COMMAND_SIZE as usize);
        // cmd @ 0..4 = LC_SYMTAB = 0x2
        assert_eq!(&buf[0..4], &[0x02, 0x00, 0x00, 0x00]);
        // cmdsize @ 4..8 = 24 = 0x18
        assert_eq!(&buf[4..8], &[0x18, 0x00, 0x00, 0x00]);
        // remaining four fields = 0
        assert_eq!(&buf[8..24], &[0u8; 16]);
    }

    #[test]
    fn symtab_command_patched_fields_land_at_correct_offsets() {
        let cmd = SymtabCommand {
            symoff: 0x200,
            nsyms: 3,
            stroff: 0x230,
            strsize: 0x40,
        };
        let buf = cmd.to_bytes();
        assert_eq!(&buf[8..12], &[0x00, 0x02, 0x00, 0x00]); // symoff
        assert_eq!(&buf[12..16], &[0x03, 0x00, 0x00, 0x00]); // nsyms
        assert_eq!(&buf[16..20], &[0x30, 0x02, 0x00, 0x00]); // stroff
        assert_eq!(&buf[20..24], &[0x40, 0x00, 0x00, 0x00]); // strsize
    }

    #[test]
    fn nlist64_defined_extern_writes_16_bytes_with_correct_type_bits() {
        // _foo at section 1, offset 0
        let entry = Nlist64::defined_extern(0x01, 1, 0);
        let buf = entry.to_bytes();
        assert_eq!(buf.len(), NLIST_64_SIZE as usize);
        // n_strx @ 0..4 = 1
        assert_eq!(&buf[0..4], &[0x01, 0x00, 0x00, 0x00]);
        // n_type @ 4 = N_SECT | N_EXT = 0x0e | 0x01 = 0x0F
        assert_eq!(buf[4], 0x0F);
        // n_sect @ 5 = 1
        assert_eq!(buf[5], 0x01);
        // n_desc @ 6..8 = 0
        assert_eq!(&buf[6..8], &[0x00, 0x00]);
        // n_value @ 8..16 = 0
        assert_eq!(&buf[8..16], &[0u8; 8]);
    }

    #[test]
    fn nlist64_undefined_extern_uses_n_undf_no_sect() {
        // External undefined sym (e.g. _malloc reference)
        let entry = Nlist64::undefined_extern(0x10);
        let buf = entry.to_bytes();
        // n_strx @ 0..4 = 0x10
        assert_eq!(&buf[0..4], &[0x10, 0x00, 0x00, 0x00]);
        // n_type @ 4 = N_UNDF | N_EXT = 0x0 | 0x01 = 0x01
        assert_eq!(buf[4], N_EXT);
        // n_sect @ 5 = NO_SECT = 0
        assert_eq!(buf[5], NO_SECT);
        // n_value @ 8..16 = 0
        assert_eq!(&buf[8..16], &[0u8; 8]);
    }

    #[test]
    fn nlist64_value_lands_at_correct_offset() {
        // Defined sym at offset 0x100 in section 1.
        let entry = Nlist64::defined_extern(0x05, 1, 0x100);
        let buf = entry.to_bytes();
        // n_value @ 8..16 = 0x100 LE
        assert_eq!(&buf[8..16], &[0x00, 0x01, 0, 0, 0, 0, 0, 0]);
    }

    #[test]
    fn struct_sizes_match_apple_nlist_h() {
        assert_eq!(LC_SYMTAB, 0x02);
        assert_eq!(SYMTAB_COMMAND_SIZE, 24);
        assert_eq!(NLIST_64_SIZE, 16);
        assert_eq!(N_TYPE, 0x0e);
        assert_eq!(N_SECT, 0x0e);
        assert_eq!(N_UNDF, 0x00);
        assert_eq!(N_EXT, 0x01);
        assert_eq!(NO_SECT, 0x00);
    }
}
