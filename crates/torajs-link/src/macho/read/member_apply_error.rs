//! What patching a member's relocs can fail with, split out of
//! `member_apply` so the walk and its error vocabulary stay apart.

use crate::macho::read::member_reloc::MemberRelocError;

/// Failures `apply_member_relocs` can surface in addition to the
/// `MemberRelocError` decoding stage. Variants split out the
/// post-decode failure modes so the caller can blame either "your
/// archive's wire format is broken" (decode) or "your link doesn't
/// supply this symbol" (apply).
#[derive(Debug, PartialEq, Eq)]
pub enum MemberRelocApplyError {
    /// Decoder stage already failed — bubble it up.
    Decode(MemberRelocError),
    /// Member's `LC_SYMTAB` symoff/nsyms or stroff/strsize would
    /// extend past the member bytes.
    TruncatedSymtab {
        symoff: usize,
        nsyms: usize,
        file_size: usize,
    },
    TruncatedStrtab {
        stroff: usize,
        strsize: usize,
        file_size: usize,
    },
    /// `r_symbolnum` is past the end of the member's nlist table.
    SymbolnumOutOfRange { r_symbolnum: u32, nsyms: u32 },
    /// `nlist[r_symbolnum].n_strx` indexes outside the strtab.
    BadStrx { sym_index: u32, n_strx: usize },
    /// Symbol name in strtab is not NUL-terminated.
    UnterminatedSymName { sym_index: u32, n_strx: usize },
    /// Symbol name bytes aren't valid UTF-8.
    NameNotUtf8 { sym_index: u32 },
    /// Member referenced a symbol no archive / sym_table defines —
    /// link is incomplete.
    UnresolvedSymbol { name: String },
    /// `r_extern = 0` reloc carried an `r_symbolnum` that doesn't fit
    /// a Mach-O 8-bit section index, or names a section past the end
    /// of the member's section table. Surfaced from SD-4c-prereq-b's
    /// dispatch — prereq-a wires the typed variant so callers added
    /// later don't need to re-shape the error enum.
    InvalidSectionIndex { r_symbolnum: u32, nsects: usize },
    /// The classified section index resolved to a slot the member
    /// doesn't carry in its `LC_SEGMENT_64` section table. Distinct
    /// from `InvalidSectionIndex` (which catches malformed
    /// `r_symbolnum`); this fires when the index parses cleanly but
    /// the member's layout doesn't expose that section to the
    /// patcher.
    SectionNotInMember { section_index: u8 },
    /// Reloc type isn't one of the four ARM64 kinds the patcher
    /// understands.
    UnknownRelocType { r_type: u8, r_address: u32 },
    /// A `GOT_LOAD_PAGEOFF12` / `TLVP_LOAD_PAGEOFF12` reloc landed on
    /// something other than the 64-bit LDR (imm12) the LDR→ADD
    /// relaxation rewrites: the bit-mask would fabricate a garbage
    /// instruction.
    LoadRelaxNotLdr {
        r_type: u8,
        insn: u32,
        r_address: u32,
    },
    /// A name that must stay behind a GOT slot (see
    /// [`apply_member_relocs_with_got`]) is reached by something other
    /// than an addend-free `GOT_LOAD_PAGE21` / `GOT_LOAD_PAGEOFF12`.
    GotSlotNotGotLoad {
        name: String,
        r_type: u8,
        r_address: u32,
    },
    /// Patch site or 8-byte data slot would extend past the
    /// member's __text payload.
    PatchSiteOutOfRange {
        r_address: u32,
        length_bytes: u32,
        text_size: usize,
    },
    /// swap-2k chunk 2b-4: collector emitted a reloc count that
    /// disagrees with the chained-fixups encoder's per-slot link
    /// value vec for the same section — programming bug in the
    /// archive_emit wire (cursor walks the two in lockstep).
    SlotCountMismatch { relocs: usize, link_values: usize },
    /// A pc-relative displacement its field cannot hold: an arm64
    /// BRANCH26 one that is not a multiple of 4 or lies outside
    /// `± 128 MiB`, an x86-64 one outside the signed 32-bit range.
    BranchDisplacementOverflow {
        site_vaddr: u64,
        target_vaddr: u64,
        displacement: i64,
    },
    /// An ADRP reloc whose target page lies outside `± 4 GiB` of the
    /// site's page.
    Page21Overflow {
        site_vaddr: u64,
        target_vaddr: u64,
        r_address: u32,
    },
    /// A PAGEOFF12 reloc on a scaled load / store whose target is not
    /// aligned to the access size: the encoding would silently reach
    /// the aligned word below the target.
    PageOff12Misaligned {
        insn: u32,
        target_vaddr: u64,
        r_address: u32,
    },
    /// `LC_SYMTAB` was missing entirely. Members emitted by
    /// `torajs_obj::write_object` always have one; a missing
    /// load command means the member isn't a torajs-obj output.
    NoSymtab,
    /// The member's relocs are numbered for a CPU the patcher does not
    /// read; `cputype` is its header's.
    UnpatchedCpu { cputype: u32 },
    /// An x86-64 `GOT_LOAD` / `TLV` site to relax into a `leaq` whose
    /// opcode byte is not the `movq`'s (`0x8b`), or that holds an
    /// addend: rewriting it would fabricate another instruction.
    RelaxNotMov {
        opcode: u8,
        addend: i32,
        r_address: u32,
    },
    /// An x86-64 `GOT` site, which reads a GOT slot in an instruction
    /// that cannot take the symbol's address instead, with no slot laid
    /// out for its symbol.
    NoGotSlot { r_type: u8, r_address: u32 },
    /// A difference pair whose `SUBTRACTOR` has no `UNSIGNED` after it,
    /// or a lone `UNSIGNED` in a `__TEXT` section: an absolute address
    /// there could not be slid.
    UnpairedDifference { r_type: u8, r_address: u32 },
    /// A difference that does not fit its field.
    DifferenceOverflow { value: i64, r_address: u32 },
}

impl From<MemberRelocError> for MemberRelocApplyError {
    fn from(e: MemberRelocError) -> Self {
        MemberRelocApplyError::Decode(e)
    }
}
