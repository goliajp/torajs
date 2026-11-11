//! A runtime archive member in words every object format can speak:
//! sections by ordinal and kind, relocations by what they patch and
//! what they point at, symbols by where they live. The ELF reader
//! translates its tables into these records and the ELF link reads
//! nothing else; the COFF reader speaks them too; the Mach-O link
//! still reads its own rows directly.

use core::fmt::Debug;

use crate::macho::read::archive::ArMember;

/// What a section holds, as its format's section table says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SectionKind {
    /// Instructions: `__TEXT,__text`, `.text*`.
    Text,
    /// Read-only bytes: `__TEXT,__const` / `__cstring` / literals,
    /// `.rodata*`.
    ReadOnly,
    /// Writable bytes with file storage: `__DATA,__data` / `__const`,
    /// `.data*`.
    Data,
    /// Writable zero-initialised bytes without file storage:
    /// `__DATA,__bss` / `__common`, `.bss*`.
    Bss,
    /// A thread-local's initial value: `__thread_data`, `.tdata*`.
    TlsData,
    /// A zero-initialised thread-local: `__thread_bss`, `.tbss*`.
    TlsBss,
    /// Mach-O's per-variable `(thunk, key, offset)` descriptors,
    /// `__thread_vars`; no ELF section is one.
    TlvDescriptors,
    /// Unwind tables: `__eh_frame` / `__compact_unwind`, `.eh_frame`.
    Unwind,
    /// Pointers to the functions a program runs before its entry,
    /// after the `PreinitArray` ones: `.init_array*`.
    InitArray,
    /// Pointers to the functions a program runs first: `.preinit_array`.
    PreinitArray,
    /// Pointers to the functions a program runs at exit: `.fini_array*`.
    FiniArray,
    /// The lists `.init_array` / `.fini_array` replaced: `.ctors*`,
    /// `.dtors*`.
    CtorsDtors,
    /// Not loaded at run time: debug info, notes, the tables the
    /// reader itself consumed (`.symtab`, `.strtab`, `.rela.*`).
    NonAlloc,
}

/// One section of a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SectionRecord<'o> {
    /// The ordinal relocations and symbols name the section by:
    /// Mach-O's 1-based `n_sect`, ELF's section header index.
    pub ordinal: u32,
    /// The section's own name, padding removed: `__text`, `.text.f`.
    pub name: &'o [u8],
    /// The segment name of a Mach-O section; empty in ELF.
    pub segment: &'o [u8],
    pub kind: SectionKind,
    /// Size in memory; the file holds that many bytes when
    /// `has_file_bytes`, none otherwise.
    pub size: u64,
    /// Alignment as a power-of-two exponent.
    pub align_log2: u8,
    pub has_file_bytes: bool,
    /// The section's address in the member's own address space, which
    /// a Mach-O symbol's value is relative to (`section_64.addr`);
    /// 0 in a relocatable ELF.
    pub addr: u64,
}

/// What a relocation computes and how it patches the site, named
/// after the AArch64 or x86-64 field it fills. Each format spells
/// these in its own relocation types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelocKind {
    /// `BL` / `B` imm26: `(S + A - P) >> 2`.
    Branch26,
    /// `ADRP` imm21: `Page(S + A) - Page(P)`.
    PageHi21,
    /// `ADD` / `LDR` / `STR` imm12: `(S + A) & 0xfff`, scaled by the
    /// instruction's access size.
    PageLo12,
    /// `ADRP` to the GOT slot of the symbol.
    GotPageHi21,
    /// `LDR` imm12 of the GOT slot of the symbol.
    GotPageLo12,
    /// The high part of a thread-local's offset: Mach-O `ADRP` to the
    /// variable's descriptor, ELF `ADD` imm12 of `TPREL >> 12`.
    TlsHi,
    /// The low part of a thread-local's offset, which must fit: Mach-O
    /// `LDR` imm12 of the descriptor, ELF `ADD` imm12 of `TPREL` below
    /// 4096 (`R_AARCH64_TLSLE_ADD_TPREL_LO12`).
    TlsLo,
    /// The low 12 bits of a thread-local's offset, unchecked: ELF `ADD`
    /// imm12 of `TPREL & 0xfff` (`R_AARCH64_TLSLE_ADD_TPREL_LO12_NC`).
    TlsLoNc,
    /// An 8-byte absolute address: `S + A`.
    Abs64,
    /// A 4-byte absolute address.
    Abs32,
    /// A 4-byte PC-relative offset: `S + A - P`.
    Prel32,
    /// An 8-byte PC-relative offset.
    Prel64,
    /// An x86-64 4-byte PC-relative offset, `S + A - P`, that must fit
    /// 32 signed bits (`R_X86_64_PC32`, and `R_X86_64_PLT32` with no
    /// PLT in a static link). `Prel32` also takes the unsigned range.
    Rel32,
    /// An x86-64 4-byte PC-relative offset to the symbol's GOT slot,
    /// `G + GOT + A - P`, signed; the slot holds `S`, not `S + A`.
    GotPcRel32,
    /// An x86-64 4-byte thread-pointer offset, `S + A - tp`, signed:
    /// TLS variant II, the block ends at the thread pointer.
    TpOff32,
    /// An x86-64 `R_X86_64_[REX_]GOTPCRELX` field whose instruction the
    /// link rewrites to reach the symbol itself, reading no GOT slot
    /// (System V x86-64 psABI §B.2); the rewrite is fixed by the
    /// instruction the field ends.
    GotPcRelX(GotRelax),
    /// A 4-byte offset from the image base, `S + A - ImageBase`: PE
    /// `IMAGE_REL_AMD64_ADDR32NB`, an RVA.
    ImageRel32,
    /// A 4-byte offset from the start of the output section holding
    /// the symbol, `S + A - SectionStart`: PE `IMAGE_REL_AMD64_SECREL`,
    /// a thread-local's offset in the TLS template.
    SecRel32,
    /// The 2-byte 1-based index of the output section holding the
    /// symbol, plus `A`: PE `IMAGE_REL_AMD64_SECTION`.
    SectionIndex16,
}

/// How an x86-64 instruction that reads a symbol's address from its
/// GOT slot is rewritten to take the address directly. The field is
/// the instruction's last four bytes, its addend `-4`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GotRelax {
    /// `mov foo@GOTPCREL(%rip), %reg` becomes `lea foo(%rip), %reg`:
    /// opcode `8b` becomes `8d`, the field `S + A - P`.
    MovToLea,
    /// `call *foo@GOTPCREL(%rip)` (`ff 15`) becomes `addr32 call foo`
    /// (`67 e8`), the field `S + A - P`.
    Call,
    /// `jmp *foo@GOTPCREL(%rip)` (`ff 25`) becomes `jmp foo; nop`
    /// (`e9`, a rel32 one byte earlier, `90`).
    Jmp,
    /// REX `test %reg, foo@GOTPCREL(%rip)` (`85`) becomes
    /// `test $foo, %reg` (`f7 /0`), the field the absolute `S`.
    Test,
    /// REX `adc` / `add` / `and` / `cmp` / `or` / `sbb` / `sub` / `xor`
    /// `foo@GOTPCREL(%rip), %reg` becomes the same operation on `$foo`
    /// (`81 /n`), the field the absolute `S`.
    BinOp,
}

/// What a relocation points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelocTarget {
    /// Row `index` of the member's symbol table.
    Symbol(u32),
    /// The start of the section with this ordinal.
    Section(u32),
}

/// One relocation of a section.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelocRecord {
    /// Offset of the patch site in the section's bytes.
    pub site: u32,
    pub target: RelocTarget,
    pub kind: RelocKind,
    /// The addend `A`: ELF's explicit one; Mach-O's `ARM64_RELOC_ADDEND`
    /// folded into the relocation it precedes.
    pub addend: i64,
}

/// Who can see a symbol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolScope {
    Local,
    Global,
    /// A global another definition overrides.
    Weak,
}

/// Where a symbol is defined.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SymbolPlace {
    /// Referenced, defined elsewhere.
    Undefined,
    Absolute(u64),
    /// Tentative storage the link allocates.
    Common {
        size: u64,
        align: u64,
    },
    /// `offset` bytes into the section with this ordinal.
    Section {
        ordinal: u32,
        offset: u64,
    },
}

/// One row of a member's symbol table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SymbolRecord<'o> {
    /// Position in the member's symbol table, what a
    /// [`RelocTarget::Symbol`] names.
    pub index: u32,
    pub name: &'o [u8],
    pub scope: SymbolScope,
    pub place: SymbolPlace,
    /// Lives in the per-thread block (ELF `STT_TLS`; Mach-O: defined
    /// in a thread-local section).
    pub is_tls: bool,
}

/// A member object file of a runtime archive as the link reads it.
/// Every record it hands out borrows the member's bytes.
pub trait MemberObject<'a>: Sized {
    /// Why the member does not read as an object of this format.
    type Error: Debug;

    /// Read `member`'s headers.
    fn parse(member: ArMember<'a>) -> Result<Self, Self::Error>;

    /// Every section in ordinal order.
    fn section_records(&self) -> Vec<SectionRecord<'_>>;

    /// The relocations of section `ordinal` in table order; empty when
    /// it has none. A relocation outside [`RelocKind`] is an error
    /// that names it.
    fn reloc_records(&self, ordinal: u32) -> Result<Vec<RelocRecord>, Self::Error>;

    /// Every symbol table row, the null row left out.
    fn symbol_records(&self) -> Result<Vec<SymbolRecord<'_>>, Self::Error>;
}
