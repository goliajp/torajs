//! The byte-level half of `dead_strip_elide`: locate a conditional
//! site's relocs in its fn and rewrite the instruction words once the
//! judgment says the site is assumed away. Mechanism only; the
//! shapes are `SiteShape`'s, and each instruction set writes them in
//! its own encoding ([`ShapePatcher`]).

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, Reloc, RelocKind};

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
            addr_offset,
            target,
        } => patch_fn_addr(f, *addr_offset, target.spelled()),
        SiteShape::Body { bytes, relocs } => {
            replace_body(f, bytes, relocs);
            Ok(())
        }
    }
}

/// A [`SiteShape::Body`] site: the caller built the replacement in
/// the fn's own instruction set, so every format writes it as is.
pub(crate) fn replace_body(f: &mut CompiledFunction, bytes: &[u8], relocs: &[Reloc]) {
    f.bytes.clear();
    f.bytes.extend_from_slice(bytes);
    f.relocs.clear();
    f.relocs.extend_from_slice(relocs);
}

/// The index in `funcs` of the fn each of `sites` sits in, looked up
/// once per judgment instead of once per probe. The sites of one fn
/// come one after another, so a run of them shares one search. A
/// missing fn is a caller contract violation — loud, never skipped.
pub(crate) fn site_fns(
    funcs: &[CompiledFunction],
    sites: &[ElidableSite],
) -> Result<Vec<usize>, String> {
    let mut at: Vec<usize> = Vec::with_capacity(sites.len());
    for (k, site) in sites.iter().enumerate() {
        let i = match at.last() {
            Some(&i) if sites[k - 1].func == site.func => i,
            _ => funcs
                .iter()
                .position(|f| *f.name.symbol() == site.func)
                .ok_or_else(|| format!("elidable site: no fn named {}", site.func))?,
        };
        at.push(i);
    }
    Ok(at)
}

/// Does assuming `site` in `f`, the fn it sits in, drop a reference
/// to a user fn — a fn-address mint, or a call whose reloc targets a
/// `CallTarget::Func` (r505)? The caller re-runs the user-fn
/// dead-strip when so: the callee may have no reference left.
pub(crate) fn site_drops_user_ref(f: &CompiledFunction, site: &ElidableSite) -> bool {
    match &site.shape {
        SiteShape::FnAddr { .. } => true,
        SiteShape::Body { relocs, .. } => {
            let user_fn = |r: &Reloc| match &r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Func(id),
                } => Some(*id),
                _ => None,
            };
            let kept: Vec<_> = relocs.iter().filter_map(user_fn).collect();
            f.relocs
                .iter()
                .filter_map(user_fn)
                .any(|id| !kept.contains(&id))
        }
        SiteShape::Call { byte_offset, .. } => f
            .relocs
            .iter()
            .find(|r| r.byte_offset == *byte_offset)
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
    use crate::symbol::lt::Reloc;
    use torajs_codegen::frame::FrameLayout;

    fn fn_with_bl(name: &str, callee: &str) -> CompiledFunction {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&NOP.to_le_bytes());
        bytes.extend_from_slice(&0x9400_0000u32.to_le_bytes());
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes,
            relocs: vec![Reloc {
                byte_offset: 4,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(crate::symbol::test_symbol(callee)),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn call_site(func: &str, off: u32) -> ElidableSite {
        ElidableSite {
            func: crate::symbol::test_symbol(func),
            guard: Guard::Symbols(Vec::new()),
            shape: SiteShape::Call {
                byte_offset: off,
                replacement: CallReplacement::Nop,
            },
        }
    }

    #[test]
    fn patch_rewrites_bl_and_drops_reloc() {
        let mut f = fn_with_bl("_main_user", "___torajs_drain");
        patch_arm64(&mut f, &call_site("_main_user", 4).shape).unwrap();
        assert_eq!(&f.bytes[4..8], &NOP.to_le_bytes());
        assert!(f.relocs.is_empty());
    }

    #[test]
    fn patch_takes_a_user_fn_call_site_and_says_it_drops_a_user_ref() {
        // r505 (A12) — the class prologue's `bl` targets a user fn.
        let mut f = fn_with_bl("_main_user", "unused");
        f.relocs[0].kind = RelocKind::CallSite {
            target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
        };
        let site = call_site("_main_user", 4);
        assert!(site_drops_user_ref(&f, &site));
        assert!(!site_drops_user_ref(
            &fn_with_bl("_main_user", "___torajs_drain"),
            &site
        ));
        patch_arm64(&mut f, &site.shape).unwrap();
        assert_eq!(&f.bytes[4..8], &NOP.to_le_bytes());
        assert!(f.relocs.is_empty());
    }

    #[test]
    fn patch_refuses_non_bl_word_and_unknown_sites() {
        let mut funcs = vec![fn_with_bl("_main_user", "___torajs_drain")];
        funcs[0].relocs[0].byte_offset = 0;
        let err = patch_arm64(&mut funcs[0], &call_site("_main_user", 0).shape).unwrap_err();
        assert!(err.contains("not a bl"), "{err}");
        assert!(patch_arm64(&mut funcs[0], &call_site("_main_user", 8).shape).is_err());
        assert!(site_fns(&funcs, &[call_site("_other", 0)]).is_err());
    }

    #[test]
    fn a_body_site_swaps_the_whole_fn() {
        let mut funcs = [fn_with_bl("_main", "___torajs_argv_init")];
        funcs[0]
            .bytes
            .extend_from_slice(&0x9400_0000u32.to_le_bytes());
        funcs[0].relocs.push(Reloc {
            byte_offset: 8,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol("_main_user")),
            },
        });
        let site = ElidableSite {
            func: crate::symbol::test_symbol("_main"),
            guard: Guard::Symbols(Vec::new()),
            shape: SiteShape::Body {
                bytes: 0x9400_0000u32.to_le_bytes().to_vec(),
                relocs: vec![Reloc {
                    byte_offset: 0,
                    kind: RelocKind::CallSite {
                        target: CallTarget::Extern(crate::symbol::test_symbol("_main_user")),
                    },
                }],
            },
        };
        assert!(!site_drops_user_ref(&funcs[0], &site));
        patch_arm64(&mut funcs[0], &site.shape).unwrap();
        assert_eq!(funcs[0].bytes, 0x9400_0000u32.to_le_bytes());
        assert_eq!(funcs[0].relocs.len(), 1);
        assert_eq!(funcs[0].relocs[0].byte_offset, 0);
        // a body that loses a call to a user fn re-runs the strip
        funcs[0].relocs[0].kind = RelocKind::CallSite {
            target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
        };
        assert!(site_drops_user_ref(&funcs[0], &site));
    }

    #[test]
    fn site_fns_searches_once_per_run_of_one_fn() {
        let funcs = vec![
            fn_with_bl("_a", "x"),
            fn_with_bl("_main_user", "y"),
            fn_with_bl("_main", "z"),
        ];
        let sites = [
            call_site("_main_user", 4),
            call_site("_main_user", 8),
            call_site("_main", 4),
            call_site("_a", 4),
        ];
        assert_eq!(site_fns(&funcs, &sites).unwrap(), [1, 1, 2, 0]);
    }

    #[test]
    fn patch_fn_addr_checks_the_pair_shape() {
        // add's Rd is x10, not the adrp's x9.
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(0x9000_0000u32 | 9).to_le_bytes());
        bytes.extend_from_slice(&(0x9100_0000u32 | (9 << 5) | 10).to_le_bytes());
        let t = "__torajs_boxed_0".to_string();
        let mut funcs = [CompiledFunction {
            name: crate::symbol::test_function("m"),
            bytes,
            relocs: vec![
                Reloc {
                    byte_offset: 0,
                    kind: RelocKind::Page21 {
                        target_sym: crate::symbol::test_symbol(&t.clone()),
                    },
                },
                Reloc {
                    byte_offset: 4,
                    kind: RelocKind::PageOff12 {
                        target_sym: crate::symbol::test_symbol(&t.clone()),
                    },
                },
            ],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }];
        let site = ElidableSite {
            func: crate::symbol::test_symbol("m"),
            guard: Guard::Symbols(Vec::new()),
            shape: SiteShape::FnAddr {
                addr_offset: 0,
                target: crate::symbol::test_symbol(&t),
            },
        };
        let err = patch_arm64(&mut funcs[0], &site.shape).unwrap_err();
        assert!(err.contains("not `add x9, x9"), "{err}");
        assert_eq!(funcs[0].relocs.len(), 2, "refused sites stay untouched");
    }
}
