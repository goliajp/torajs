//! The byte-level half of `dead_strip_elide`: locate a conditional
//! site's relocs in its fn and rewrite the instruction words once the
//! judgment says the site is assumed away. Mechanism only; the two
//! shapes are `SiteShape`'s, and each instruction set writes them in
//! its own encoding ([`ShapePatcher`]).

use torajs_codegen::CompiledFunction;
use torajs_codegen::reloc::{CallTarget, RelocKind};

use crate::dead_strip_elide::{ElidableSite, SiteShape};
use crate::isa_arm64::{patch_call, patch_fn_addr};

/// Rewrites one site's `shape` in the fn `f` holding it, in the
/// encoding of the instruction set the user fns are compiled for.
pub(crate) type ShapePatcher = fn(&mut CompiledFunction, &SiteShape) -> Result<(), String>;

/// [`ShapePatcher`] for AArch64 code.
pub(crate) fn patch_arm64(f: &mut CompiledFunction, shape: &SiteShape) -> Result<(), String> {
    match shape {
        SiteShape::Call {
            byte_offset,
            replacement,
        } => patch_call(f, *byte_offset, *replacement),
        SiteShape::FnAddr {
            adrp_offset,
            target,
        } => patch_fn_addr(f, *adrp_offset, target),
    }
}

/// Rewrite `site` in `funcs` with `patch`; answers the index of the fn
/// it rewrote. A missing fn, reloc, or an instruction of the wrong
/// shape is a caller contract violation — loud, never skipped.
pub(crate) fn patch_site(
    funcs: &mut [CompiledFunction],
    site: &ElidableSite,
    patch: ShapePatcher,
) -> Result<usize, String> {
    let i = funcs
        .iter()
        .position(|f| f.name == site.func)
        .ok_or_else(|| format!("elidable site: no fn named {}", site.func))?;
    patch(&mut funcs[i], &site.shape)?;
    Ok(i)
}

/// Does assuming `site` drop a reference to a user fn — a fn-address
/// mint, or a call whose reloc targets a `CallTarget::Func` (r505)?
/// The caller re-runs the user-fn dead-strip when so: the callee may have no
/// reference left.
pub(crate) fn site_drops_user_ref(funcs: &[CompiledFunction], site: &ElidableSite) -> bool {
    match &site.shape {
        SiteShape::FnAddr { .. } => true,
        SiteShape::Call { byte_offset, .. } => funcs
            .iter()
            .find(|f| f.name == site.func)
            .and_then(|f| f.relocs.iter().find(|r| r.byte_offset == *byte_offset))
            .is_some_and(|r| {
                matches!(
                    r.kind,
                    RelocKind::CallSite {
                        target: CallTarget::Func(_)
                    }
                )
            }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dead_strip_elide::{CallReplacement, Guard};
    use crate::isa_arm64::NOP;
    use torajs_codegen::frame::FrameLayout;
    use torajs_codegen::reloc::Reloc;

    fn fn_with_bl(name: &str, callee: &str) -> CompiledFunction {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&NOP.to_le_bytes());
        bytes.extend_from_slice(&0x9400_0000u32.to_le_bytes());
        CompiledFunction {
            name: name.into(),
            bytes,
            relocs: vec![Reloc {
                byte_offset: 4,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(callee.into()),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn call_site(func: &str, off: u32) -> ElidableSite {
        ElidableSite {
            func: func.into(),
            guard: Guard::Symbols(Vec::new()),
            shape: SiteShape::Call {
                byte_offset: off,
                replacement: CallReplacement::Nop,
            },
        }
    }

    #[test]
    fn patch_rewrites_bl_and_drops_reloc() {
        let mut funcs = vec![fn_with_bl("_main_user", "___torajs_drain")];
        patch_site(&mut funcs, &call_site("_main_user", 4), patch_arm64).unwrap();
        assert_eq!(&funcs[0].bytes[4..8], &NOP.to_le_bytes());
        assert!(funcs[0].relocs.is_empty());
    }

    #[test]
    fn patch_takes_a_user_fn_call_site_and_says_it_drops_a_user_ref() {
        // r505 (A12) — the class prologue's `bl` targets a user fn.
        let mut funcs = vec![fn_with_bl("_main_user", "unused")];
        funcs[0].relocs[0].kind = RelocKind::CallSite {
            target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
        };
        let site = call_site("_main_user", 4);
        assert!(site_drops_user_ref(&funcs, &site));
        assert!(!site_drops_user_ref(
            &[fn_with_bl("_main_user", "___torajs_drain")],
            &site
        ));
        patch_site(&mut funcs, &site, patch_arm64).unwrap();
        assert_eq!(&funcs[0].bytes[4..8], &NOP.to_le_bytes());
        assert!(funcs[0].relocs.is_empty());
    }

    #[test]
    fn patch_refuses_non_bl_word_and_unknown_sites() {
        let mut funcs = vec![fn_with_bl("_main_user", "___torajs_drain")];
        funcs[0].relocs[0].byte_offset = 0;
        let err = patch_site(&mut funcs, &call_site("_main_user", 0), patch_arm64).unwrap_err();
        assert!(err.contains("not a bl"), "{err}");
        assert!(patch_site(&mut funcs, &call_site("_main_user", 8), patch_arm64).is_err());
        assert!(patch_site(&mut funcs, &call_site("_other", 0), patch_arm64).is_err());
    }

    #[test]
    fn patch_fn_addr_checks_the_pair_shape() {
        // add's Rd is x10, not the adrp's x9.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(0x9000_0000u32 | 9).to_le_bytes());
        bytes.extend_from_slice(&(0x9100_0000u32 | (9 << 5) | 10).to_le_bytes());
        let t = "__torajs_boxed_0".to_string();
        let mut funcs = vec![CompiledFunction {
            name: "m".into(),
            bytes,
            relocs: vec![
                Reloc {
                    byte_offset: 0,
                    kind: RelocKind::Page21 {
                        target_sym: t.clone(),
                    },
                },
                Reloc {
                    byte_offset: 4,
                    kind: RelocKind::PageOff12 {
                        target_sym: t.clone(),
                    },
                },
            ],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }];
        let site = ElidableSite {
            func: "m".into(),
            guard: Guard::Symbols(Vec::new()),
            shape: SiteShape::FnAddr {
                adrp_offset: 0,
                target: t,
            },
        };
        let err = patch_site(&mut funcs, &site, patch_arm64).unwrap_err();
        assert!(err.contains("not `add x9, x9"), "{err}");
        assert_eq!(funcs[0].relocs.len(), 2, "refused sites stay untouched");
    }
}
