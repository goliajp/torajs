//! Relocation descriptors.
//!
//! Codegen emits raw instruction bytes plus a `Vec<Reloc>` per
//! function. Each `Reloc` describes a site whose final 32-bit (or
//! larger) value must be patched after link-time addresses are known.
//! `torajs-obj` consumes these to emit the matching Mach-O relocation
//! entries; `torajs-link` resolves them.
//!
//! Kinds and their Mach-O / ELF counterparts:
//!
//!   - `CallSite`   → ARM64_RELOC_BRANCH26 / R_AARCH64_CALL26 on
//!     aarch64, R_X86_64_PLT32 on x86-64
//!   - `Page21`     → ARM64_RELOC_PAGE21   / R_AARCH64_ADR_PREL_PG_HI21
//!   - `PageOff12`  → ARM64_RELOC_PAGEOFF12 / R_AARCH64_ADD_ABS_LO12_NC
//!     on an `ADD`; on an 8-byte `LDR` / `STR` the ELF counterpart is
//!     R_AARCH64_LDST64_ABS_LO12_NC (Mach-O uses one type for both)
//!   - `Pc32`       → R_X86_64_PC32
//!   - `AbsPtr64`   → ARM64_RELOC_UNSIGNED  / R_AARCH64_ABS64
//!
//! An address-of instruction names its target by [`address_symbol`]:
//! an `ADRP` + `ADD` pair with `Page21` + `PageOff12` on aarch64, a
//! rip-relative `lea` with `Pc32` on x86-64. `AbsPtr64` lives for the
//! data section (vtable slots etc), emitted by `torajs-obj` rather
//! than `torajs-codegen` body lowering.

use std::borrow::Cow;

use torajs_core::ssa::{DataId, FuncId, GlobalTarget, InstKind, StringId};

/// The source of an address in the generated machine code.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum CodeRef {
    Global(GlobalTarget),
    Helper(CodegenHelper),
    FnAddr(FuncId),
    BoxedEntry(FuncId),
    Str(StringId),
    StaticStr(StringId),
}

pub type AsmReloc = Reloc<CodeRef>;
pub type AsmRelocKind = RelocKind<CodeRef>;
pub type AsmCallTarget = CallTarget<CodeRef>;

impl CodeRef {
    /// The name a program's link spells this by.
    pub fn legacy_name(&self) -> Cow<'_, str> {
        match self {
            Self::Global(target) => match (target.legacy_name(), target.data_id()) {
                (Some(name), _) => name,
                (None, Some(data)) => format!("{}{}", DataId::LINK_PREFIX, data.0).into(),
                (None, None) => unreachable!("a global with no name is a data global"),
            },
            Self::Helper(helper) => Cow::Borrowed(helper.macho_name()),
            Self::FnAddr(id) => format!("__torajs_fn_{}", id.0).into(),
            Self::BoxedEntry(id) => format!("__torajs_boxed_{}", id.0).into(),
            Self::Str(id) => format!("__torajs_str_dyn_{}", id.0).into(),
            Self::StaticStr(id) => format!("__torajs_str_lit_{}", id.0).into(),
        }
    }
}

/// Runtime members the code generator names independently of SSA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CodegenHelper {
    Fmod,
    Drop,
    Chkstk,
    Tlab,
}

impl CodegenHelper {
    pub const ALL: [Self; 4] = [Self::Tlab, Self::Drop, Self::Fmod, Self::Chkstk];

    pub const fn macho_name(self) -> &'static str {
        match self {
            Self::Fmod => "_fmod",
            Self::Drop => "___torajs_value_drop_heap",
            Self::Chkstk => "___chkstk",
            Self::Tlab => "___torajs_core_tlab",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Reloc<T = String> {
    /// Byte offset within the function's compiled bytes where the
    /// reloc applies. On aarch64 always a multiple of 4 (fixed-width
    /// instructions).
    pub byte_offset: u32,
    pub kind: RelocKind<T>,
}

/// What a BL site is calling. Both shapes produce the same
/// `ARM64_RELOC_BRANCH26` / `R_AARCH64_CALL26` relocation entry —
/// only the symbol-resolution path differs (SSA-local FuncId vs.
/// extern by name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallTarget<T = String> {
    /// SSA-local function — torajs-link resolves the FuncId to a
    /// concrete symbol address after function layout.
    Func(FuncId),

    /// Extern symbol resolved by name (libm `_fmod`, runtime
    /// `__torajs_*`, etc.). torajs-link emits a lazy-binding stub
    /// when the target lives in another image.
    Extern(T),
}

#[derive(Debug, Clone)]
pub enum RelocKind<T = String> {
    /// AArch64: 26-bit signed PC-relative branch displacement (BL
    /// site). torajs-link writes `(target_addr + A - site_addr) / 4`
    /// into the low 26 bits, sign-extended, `A` the addend the site
    /// holds there in words. x86-64: the rel32 field of a
    /// `call`, pre-filled with the `R_X86_64_PLT32` addend (-4).
    CallSite { target: CallTarget<T> },

    /// ARM64 PAGE21 — fills the 21-bit `imm21` field of an ADRP
    /// instruction with the page (4 KiB-aligned) address of
    /// `target_sym` relative to the ADRP's PC.
    Page21 { target_sym: T },

    /// ARM64 PAGEOFF12 — fills the 12-bit `imm12` field of an ADD
    /// (immediate) with the low 12 bits of `target_sym`'s page
    /// offset. Always paired with a `Page21` at PC-4.
    PageOff12 { target_sym: T },

    /// x86-64 PC32 — the 32-bit rip-relative field of an instruction,
    /// pre-filled with the `R_X86_64_PC32` addend `A`: torajs-link
    /// writes `S + A - P`, `P` the field's own address. A field that
    /// ends its instruction holds -4, and the operand then addresses
    /// `target_sym` itself.
    Pc32 { target_sym: T },

    /// 64-bit absolute address — fills 8 bytes with the resolved
    /// address of `target_sym`. Used in data sections (vtable
    /// slots, static fn ptrs).
    AbsPtr64 { target_sym: T },
}

impl<T> Reloc<T> {
    pub fn map_symbol<U>(self, mut map: impl FnMut(T) -> U) -> Reloc<U> {
        let kind = match self.kind {
            RelocKind::CallSite {
                target: CallTarget::Func(id),
            } => RelocKind::CallSite {
                target: CallTarget::Func(id),
            },
            RelocKind::CallSite {
                target: CallTarget::Extern(target),
            } => RelocKind::CallSite {
                target: CallTarget::Extern(map(target)),
            },
            RelocKind::Page21 { target_sym } => RelocKind::Page21 {
                target_sym: map(target_sym),
            },
            RelocKind::PageOff12 { target_sym } => RelocKind::PageOff12 {
                target_sym: map(target_sym),
            },
            RelocKind::Pc32 { target_sym } => RelocKind::Pc32 {
                target_sym: map(target_sym),
            },
            RelocKind::AbsPtr64 { target_sym } => RelocKind::AbsPtr64 {
                target_sym: map(target_sym),
            },
        };
        Reloc {
            byte_offset: self.byte_offset,
            kind,
        }
    }
}

/// The symbol whose address an address-of instruction computes, or
/// `None` for any other instruction:
///
/// ```text
///   GlobalRef(name)           → name verbatim
///   StringRef(StringId(n))    → "__torajs_str_dyn_{n}"
///   StaticStrRef(StringId(n)) → "__torajs_str_lit_{n}"
///   FnAddr(FuncId(n))         → "__torajs_fn_{n}"
///   BoxedEntryAddr(FuncId(n)) → "__torajs_boxed_{n}"
/// ```
///
/// torajs-link registers `__torajs_fn_<n>` and `__torajs_boxed_<n>` at
/// the same address and judges only the boxed alias when it strips
/// dead code.
pub fn address_ref(kind: &InstKind) -> Option<CodeRef> {
    Some(match kind {
        InstKind::GlobalRef(target) => CodeRef::Global(target.clone()),
        InstKind::StringRef(id) => CodeRef::Str(*id),
        InstKind::StaticStrRef(id) => CodeRef::StaticStr(*id),
        InstKind::FnAddr(f) => CodeRef::FnAddr(*f),
        InstKind::BoxedEntryAddr(f) => CodeRef::BoxedEntry(*f),
        _ => return None,
    })
}

pub fn address_symbol(kind: &InstKind) -> Option<String> {
    address_ref(kind).map(|target| target.legacy_name().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reloc_kinds_are_constructible() {
        let _: Reloc = Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Func(FuncId(0)),
            },
        };
        let _: Reloc = Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern("_fmod".into()),
            },
        };
        let _: Reloc = Reloc {
            byte_offset: 0,
            kind: RelocKind::Page21 {
                target_sym: "__torajs_str_lit_0".into(),
            },
        };
        let _: Reloc = Reloc {
            byte_offset: 4,
            kind: RelocKind::PageOff12 {
                target_sym: "__torajs_str_lit_0".into(),
            },
        };
        let _: Reloc = Reloc {
            byte_offset: 8,
            kind: RelocKind::AbsPtr64 {
                target_sym: "vtable_Foo".into(),
            },
        };
    }

    #[test]
    fn call_target_equality_func_vs_extern() {
        assert_eq!(
            CallTarget::<String>::Func(FuncId(7)),
            CallTarget::Func(FuncId(7))
        );
        assert_ne!(
            CallTarget::<String>::Func(FuncId(0)),
            CallTarget::Func(FuncId(1))
        );
        assert_ne!(
            CallTarget::<String>::Func(FuncId(0)),
            CallTarget::Extern("_fmod".into())
        );
    }
}
