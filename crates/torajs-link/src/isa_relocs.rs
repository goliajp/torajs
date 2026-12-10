//! Which relocations an instruction set's code carries. Every link
//! entry checks the user functions against the instruction set it
//! patches for before it patches any of them, so a function compiled
//! for another one is a [`ForeignReloc`] error, never a patcher handed
//! a relocation it has no encoding for.

use core::fmt;

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::RelocKind;

use torajs_target::Isa;

/// A user function's relocation that code for the link's instruction
/// set never carries: the function was compiled for another one.
#[derive(Debug, Clone)]
pub struct ForeignReloc {
    /// The instruction set the link patches for.
    pub isa: Isa,
    pub func: String,
    pub byte_offset: u32,
    pub kind: RelocKind,
}

impl fmt::Display for ForeignReloc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}+{:#x}: {:?} is not a {:?} relocation",
            self.func, self.byte_offset, self.kind, self.isa
        )
    }
}

impl std::error::Error for ForeignReloc {}

/// Whether code for `isa` can carry `kind`. A call and an absolute
/// data slot exist on both; an `adrp` page pair is AArch64's, a
/// rip-relative field x86-64's.
pub fn carries(isa: Isa, kind: &RelocKind) -> bool {
    match kind {
        RelocKind::CallSite { .. } | RelocKind::AbsPtr64 { .. } => true,
        RelocKind::Page21 { .. } | RelocKind::PageOff12 { .. } => isa == Isa::Aarch64,
        RelocKind::Pc32 { .. } => isa == Isa::X86_64,
    }
}

/// The first relocation of `funcs`, in order, that code for `isa`
/// cannot carry.
pub fn check_relocs(isa: Isa, funcs: &[CompiledFunction]) -> Result<(), ForeignReloc> {
    for f in funcs {
        if let Some(r) = f.relocs.iter().find(|r| !carries(isa, &r.kind)) {
            return Err(ForeignReloc {
                isa,
                func: f.name.to_string(),
                byte_offset: r.byte_offset,
                kind: r.kind.clone(),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::symbol::lt::{CallTarget, Reloc};
    use torajs_codegen::frame::FrameLayout;
    use torajs_core::ssa::FuncId;

    use super::*;

    fn func(name: &str, kinds: Vec<RelocKind>) -> CompiledFunction {
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes: vec![0; 16],
            relocs: kinds
                .into_iter()
                .enumerate()
                .map(|(i, kind)| Reloc {
                    byte_offset: 4 * i as u32,
                    kind,
                })
                .collect(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn named(name: &str) -> String {
        name.into()
    }

    #[test]
    fn shared_kinds_pass_on_both_and_each_isa_keeps_its_own() {
        let call = RelocKind::CallSite {
            target: CallTarget::Func(FuncId(0)),
        };
        let abs = RelocKind::AbsPtr64 {
            target_sym: crate::symbol::test_symbol(&named("t")),
        };
        let both = [func("f", vec![call, abs])];
        assert!(check_relocs(Isa::Aarch64, &both).is_ok());
        assert!(check_relocs(Isa::X86_64, &both).is_ok());
        let page = RelocKind::Page21 {
            target_sym: crate::symbol::test_symbol(&named("t")),
        };
        let off = RelocKind::PageOff12 {
            target_sym: crate::symbol::test_symbol(&named("t")),
        };
        assert!(check_relocs(Isa::Aarch64, &[func("a", vec![page, off])]).is_ok());
        let pc32 = RelocKind::Pc32 {
            target_sym: crate::symbol::test_symbol(&named("t")),
        };
        assert!(check_relocs(Isa::X86_64, &[func("x", vec![pc32])]).is_ok());
    }

    #[test]
    fn a_foreign_kind_names_the_function_and_the_site() {
        let call = RelocKind::CallSite {
            target: CallTarget::Extern(crate::symbol::test_symbol(&named("e"))),
        };
        let pc32 = RelocKind::Pc32 {
            target_sym: crate::symbol::test_symbol(&named("t")),
        };
        let x86 = [func("ok", Vec::new()), func("x", vec![call, pc32])];
        let e = check_relocs(Isa::Aarch64, &x86).unwrap_err();
        assert_eq!(
            (e.isa, e.func.as_str(), e.byte_offset),
            (Isa::Aarch64, "x", 4)
        );
        assert!(matches!(e.kind, RelocKind::Pc32 { .. }));
        let off = RelocKind::PageOff12 {
            target_sym: crate::symbol::test_symbol(&named("t")),
        };
        let e = check_relocs(Isa::X86_64, &[func("a", vec![off])]).unwrap_err();
        assert_eq!(
            (e.isa, e.func.as_str(), e.byte_offset),
            (Isa::X86_64, "a", 0)
        );
        assert!(e.to_string().starts_with("a+0x0: PageOff12"));
    }
}
