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

use torajs_core::ssa::{FuncId, InstKind};

#[derive(Debug, Clone)]
pub struct Reloc {
    /// Byte offset within the function's compiled bytes where the
    /// reloc applies. On aarch64 always a multiple of 4 (fixed-width
    /// instructions).
    pub byte_offset: u32,
    pub kind: RelocKind,
}

/// What a BL site is calling. Both shapes produce the same
/// `ARM64_RELOC_BRANCH26` / `R_AARCH64_CALL26` relocation entry —
/// only the symbol-resolution path differs (SSA-local FuncId vs.
/// extern by name).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallTarget {
    /// SSA-local function — torajs-link resolves the FuncId to a
    /// concrete symbol address after function layout.
    Func(FuncId),

    /// Extern symbol resolved by name (libm `_fmod`, runtime
    /// `__torajs_*`, etc.). torajs-link emits a lazy-binding stub
    /// when the target lives in another image.
    Extern(String),
}

#[derive(Debug, Clone)]
pub enum RelocKind {
    /// AArch64: 26-bit signed PC-relative branch displacement (BL
    /// site). torajs-link writes `(target_addr + A - site_addr) / 4`
    /// into the low 26 bits, sign-extended, `A` the addend the site
    /// holds there in words. x86-64: the rel32 field of a
    /// `call`, pre-filled with the `R_X86_64_PLT32` addend (-4).
    CallSite { target: CallTarget },

    /// ARM64 PAGE21 — fills the 21-bit `imm21` field of an ADRP
    /// instruction with the page (4 KiB-aligned) address of
    /// `target_sym` relative to the ADRP's PC.
    Page21 { target_sym: String },

    /// ARM64 PAGEOFF12 — fills the 12-bit `imm12` field of an ADD
    /// (immediate) with the low 12 bits of `target_sym`'s page
    /// offset. Always paired with a `Page21` at PC-4.
    PageOff12 { target_sym: String },

    /// x86-64 PC32 — the 32-bit rip-relative field of an instruction,
    /// pre-filled with the `R_X86_64_PC32` addend `A`: torajs-link
    /// writes `S + A - P`, `P` the field's own address. A field that
    /// ends its instruction holds -4, and the operand then addresses
    /// `target_sym` itself.
    Pc32 { target_sym: String },

    /// 64-bit absolute address — fills 8 bytes with the resolved
    /// address of `target_sym`. Used in data sections (vtable
    /// slots, static fn ptrs).
    AbsPtr64 { target_sym: String },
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
pub fn address_symbol(kind: &InstKind) -> Option<String> {
    Some(match kind {
        InstKind::GlobalRef(name) => name.clone(),
        InstKind::StringRef(id) => format!("__torajs_str_dyn_{}", id.0),
        InstKind::StaticStrRef(id) => format!("__torajs_str_lit_{}", id.0),
        InstKind::FnAddr(f) => format!("__torajs_fn_{}", f.0),
        InstKind::BoxedEntryAddr(f) => format!("__torajs_boxed_{}", f.0),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reloc_kinds_are_constructible() {
        let _ = Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Func(FuncId(0)),
            },
        };
        let _ = Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern("_fmod".into()),
            },
        };
        let _ = Reloc {
            byte_offset: 0,
            kind: RelocKind::Page21 {
                target_sym: "__torajs_str_lit_0".into(),
            },
        };
        let _ = Reloc {
            byte_offset: 4,
            kind: RelocKind::PageOff12 {
                target_sym: "__torajs_str_lit_0".into(),
            },
        };
        let _ = Reloc {
            byte_offset: 8,
            kind: RelocKind::AbsPtr64 {
                target_sym: "vtable_Foo".into(),
            },
        };
    }

    #[test]
    fn call_target_equality_func_vs_extern() {
        assert_eq!(CallTarget::Func(FuncId(7)), CallTarget::Func(FuncId(7)));
        assert_ne!(CallTarget::Func(FuncId(0)), CallTarget::Func(FuncId(1)));
        assert_ne!(
            CallTarget::Func(FuncId(0)),
            CallTarget::Extern("_fmod".into())
        );
    }
}
