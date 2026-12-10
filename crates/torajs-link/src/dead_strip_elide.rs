//! r499 — link-judged conditional shapes in the user `.o`: a `bl`
//! the dead-strip pre-pass may replace with a fixed instruction
//! ([`ElidableSite`]), and a definition it may add to shadow a
//! runtime member's ([`GuardedStub`]) — each decided by whether the
//! runtime member it guards on has live text once the shape itself
//! is assumed.
//!
//! The shapes exist for two kinds of runtime hook: the synthesized
//! `main` closes with drains (microtask queue, unhandled-rejection
//! sweep, cycle buffer) that are no-ops unless some other live code
//! can feed them, yet each call roots the whole draining machinery;
//! and rc-hit-zero notifies the weak-observer registry through a
//! symbol whose callee already returns at once when no observer was
//! ever registered — a runtime check the linker cannot see, so the
//! reference alone roots the registry and, through it, the generic
//! value-drop world. The caller names the site or symbol and the
//! member whose text is the evidence; this pass answers the question
//! the linker alone can: with the shape assumed, does any text of
//! that member (beyond the entry points listed as unable to matter)
//! still come out live? A feeder always crosses a crate boundary
//! through an extern symbol, so member-text liveness is inline-proof.
//!
//! Judgment is a fix-point: start with every site elided and every
//! stub applied, run reachability, and un-assume each shape whose
//! guard came back live; repeat until nothing changes. Un-assuming
//! only grows the world, so it converges, and every surviving
//! verdict was checked against a world holding everything the
//! artifact will hold. The strip pass then runs over the patched fns.
//!
//! Two guard shapes ([`Guard`]): member text liveness (the drains and
//! the weak hook — every feeder crosses a crate boundary into one
//! member), and named-symbol liveness (r500: a typed kernel's exotic
//! slow path is un-assumable exactly when one of a few `#[inline
//! (never)]` writer entries in its own crate is live — the member
//! itself is live regardless).
//!
//! Three site shapes ([`SiteShape`]): a whole fn body swapped for a
//! caller-built one (the entry wrapper less its environment capture),
//! a `bl` replaced by a fixed word (r499), and — r501, RFC 20260824-s2-5 刀 4 A1 — a closure mint's
//! `adrp/add` pair taking its `__boxed_` adapter's address, replaced
//! by `movz Xd, #0` (the no-adapter shape the runtime already answers
//! with a catchable TypeError). The adapter's per-parameter unbox
//! roots the whole any world; its only readers go through one
//! `#[inline(never)]` rc entry, so that symbol's text liveness is the
//! guard. When every mint of an adapter is assumed away the adapter
//! itself has no reference left, and `assume` re-runs the user-fn
//! dead-strip so its relocs stop seeding the member closure.
//!
//! One assumption is a table column rather than a site (r502, 刀 4
//! A8): a class-method row's `__cmany_` twin adapter is read by the
//! runtime through exactly one structmeta entry
//! (`__torajs_struct_method_twin_at`, called only by the register
//! kernel's prototype reification), and the twin's per-member
//! `any_member_get` / `accessor_get` relocs root the any world the
//! way the closure adapter's unbox did. With that entry dead the
//! column bakes 0 and the twins stop being user dead-strip roots. The reader
//! is a runtime-substrate fact, not per-program policy, so the
//! symbol lives here (as `force_emit_derive` names the table
//! globals).
//!
//! Policy stays in the caller (`torajs-cli` knows which members feed
//! which hook); this file is mechanism only. `TORAJS_LINK_ELIDE=0`
//! disables the pass (A/B pricing); `TORAJS_LINK_ELIDE_DIAG=1`
//! prints each verdict to stderr.

use std::sync::Arc;

use crate::symbol::lt::CompiledFunction;
use torajs_codegen::frame::FrameLayout;

use crate::archives_merge::{ExtraDefined, MergedArchives, compute_required_members_cached};
use crate::dead_strip_elide_columns::Columns;
use crate::dead_strip_elide_guard::{GuardIndex, guard_live};
use crate::dead_strip_elide_judge::{ElideProbe, elide_wanted, guard_list, judge};
use crate::dead_strip_elide_work::{Assumed, ElideInput};
use crate::dead_strip_reach::{ReachResult, compute_reachability};
use crate::dead_strip_reach_cache::ReachCache;
use crate::format::Spelled;
use crate::phase_timer::PhaseTimer;

/// Which runtime text is the evidence.
#[derive(Debug, Clone)]
pub enum Guard {
    /// Archive members whose name starts with `prefix`
    /// (`torajs_cycle-` covers every cgu of that crate), ignoring
    /// atoms whose every symbol is in `ignore` — the member's entry
    /// points that can never matter (a drop, a printer, the hook
    /// being shadowed). An unlisted entry keeps the shape
    /// un-assumed, the safe direction.
    Member {
        prefix: Spelled,
        ignore: Vec<crate::symbol::Symbol>,
    },
    /// Any live text atom, in any member, that holds one of these
    /// defined symbols, spelled as the link's format spells them. For
    /// a slow path whose only enablers are a few named entries of an
    /// otherwise-live member.
    Symbols(Vec<crate::symbol::Symbol>),
}

impl core::fmt::Display for Guard {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Guard::Member { prefix, .. } => write!(f, "member:{prefix}"),
            Guard::Symbols(syms) => write!(
                f,
                "syms:{}",
                syms.iter()
                    .map(|s| s.spelled())
                    .collect::<Vec<_>>()
                    .join("|")
            ),
        }
    }
}

/// What an elided call leaves in its place, as long as the call was.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallReplacement {
    /// Nothing happens.
    Nop,
    /// The call's 32-bit result reads zero (`mov w0, #0`,
    /// `mov eax, 0`).
    ZeroResult32,
}

/// What a conditional site looks like in the fn's bytes.
#[derive(Debug, Clone)]
pub enum SiteShape {
    /// A direct call whose `CallSite` reloc sits at `byte_offset` (an
    /// AArch64 `bl`, the rel32 field of an x86-64 `call`); `replacement`
    /// is what is written over the call when elided.
    Call {
        byte_offset: u32,
        replacement: CallReplacement,
    },
    /// A function address loaded into a register, its first reloc at
    /// `addr_offset` naming `target` (a `__torajs_boxed_<i>` alias):
    /// on AArch64 an `adrp Xd; add Xd, Xd, #lo12` pair (`Page21` /
    /// `PageOff12`), on x86-64 a `lea r64, [rip + disp32]` whose
    /// `Pc32` field it is. Elided: the register set to 0, the relocs
    /// dropped, and the alias's fn stripped if nothing else references
    /// it.
    FnAddr {
        addr_offset: u32,
        target: crate::symbol::Symbol,
    },
    /// The whole fn: elided, its code and relocs become `bytes` and
    /// `relocs`, a shape the caller built in the same instruction set
    /// (the entry wrapper without the environment capture).
    Body {
        bytes: Vec<u8>,
        relocs: Vec<crate::symbol::lt::Reloc>,
    },
}

impl core::fmt::Display for SiteShape {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            SiteShape::Call { byte_offset, .. } => write!(f, "+{byte_offset:#x}"),
            SiteShape::FnAddr {
                addr_offset,
                target,
            } => write!(f, "+{addr_offset:#x} fnaddr={target}"),
            SiteShape::Body { .. } => write!(f, " body"),
        }
    }
}

/// One conditional site in user fn `func`.
#[derive(Debug, Clone)]
pub struct ElidableSite {
    pub func: crate::symbol::Symbol,
    pub guard: Guard,
    pub shape: SiteShape,
}

/// One conditional definition: a fn named `sym` with body `code`,
/// that, when applied, shadows the archive's definition — user-defined
/// names win symbol resolution, so the member atom loses its in-edges.
/// A batch of stubs with one body and one guard shares both, so a stub
/// the judgment leaves uncalled costs its name and two counts.
#[derive(Debug, Clone)]
pub struct GuardedStub {
    pub sym: crate::symbol::Definition,
    pub code: Arc<StubCode>,
    pub guard: Arc<Guard>,
}

/// A stub's body `bytes` (plus `relocs` — a loud-reject stub branches
/// into the landing pad) and the frame `frame` that body opens.
#[derive(Debug)]
pub struct StubCode {
    pub bytes: Vec<u8>,
    pub relocs: Vec<crate::symbol::lt::Reloc>,
    pub frame: FrameLayout,
}

impl GuardedStub {
    /// A stub with a body and a guard of its own.
    pub fn new(sym: crate::symbol::Definition, code: StubCode, guard: Guard) -> Self {
        GuardedStub {
            sym,
            code: Arc::new(code),
            guard: Arc::new(guard),
        }
    }
}

/// Run the fix-point ([`judge`]) over `cfg`'s sites, stubs and
/// columns, the column readers spelled with `prefix`; answer the
/// assumed shape when any of it survived, `None` when nothing
/// changes. The reachability of that shape comes along when the last
/// probe computed it, so the strip does not walk the same closure
/// again.
pub(crate) fn judge_and_patch<'a, F: crate::format::ObjectFormat>(
    cfg: &ElideInput<'_>,
    merged: &MergedArchives<'a>,
    extra_defined_syms: &ExtraDefined,
    cache: &mut ReachCache<'a>,
) -> Result<Option<(Assumed, Option<ReachResult<'a>>)>, String> {
    if !elide_wanted(cfg) {
        return Ok(None);
    }
    let diag = std::env::var_os("TORAJS_LINK_ELIDE_DIAG").is_some();
    let columns = Columns::guards::<F>();
    let guards = guard_list(cfg, &columns);
    let mut probe = MachOProbe {
        merged,
        extra_defined_syms,
        cache,
        idx: GuardIndex::new(guards.iter().copied()),
        diag,
        last: None,
    };
    let Some(judged) = judge(cfg, &guards, &mut probe, diag)? else {
        return Ok(None);
    };
    // with diag the last closure also carries preds
    let last = probe.last.filter(|_| judged.last_is_final && !diag);
    Ok(Some((judged.assumed, last)))
}

/// The Mach-O closure: the member closure of the user fns, then the
/// atom reachability inside it.
struct MachOProbe<'a, 'm, 'g> {
    merged: &'m MergedArchives<'a>,
    extra_defined_syms: &'m ExtraDefined,
    cache: &'m mut ReachCache<'a>,
    idx: GuardIndex<'g>,
    diag: bool,
    last: Option<ReachResult<'a>>,
}

impl ElideProbe for MachOProbe<'_, '_, '_> {
    fn shadows_unreferenced(&self) -> bool {
        true
    }

    fn probe(&mut self, funcs: &[CompiledFunction]) -> Result<(), String> {
        let mut t = PhaseTimer::start(3);
        let (merged, extra) = (self.merged, self.extra_defined_syms);
        let required = compute_required_members_cached(funcs, merged, extra, self.cache)
            .map_err(|e| format!("member closure (elide probe): {e:?}"))?;
        t.tick("elide_required");
        // preds only under diag: `explain_live` walks them
        let reach =
            compute_reachability(funcs, merged, &required, extra, self.diag, None, self.cache)?;
        t.tick("elide_reach");
        self.last = Some(reach);
        Ok(())
    }

    fn live(&mut self, open: &[usize]) -> Vec<bool> {
        let reach = self.last.as_ref().expect("a probe ran");
        self.idx.observe(reach, open.iter().copied());
        open.iter()
            .map(|&g| guard_live(reach, &self.idx, g))
            .collect()
    }

    fn runtime_calls(&self, sym: &str) -> bool {
        self.last
            .as_ref()
            .expect("a probe ran")
            .user_refs
            .contains(sym)
    }

    fn explain(&self, g: usize) -> String {
        explain_live(self.last.as_ref().expect("a probe ran"), self.idx.guard(g))
    }
}

/// Diag — why the guard came back live in THIS probe (the final
/// world no longer shows it: the un-assumed shape has changed what
/// is live). `Symbols`: the why-chain of each; `Member`: the member's
/// live atoms, the reader picks one and re-runs with
/// `TORAJS_LINK_DEADSTRIP_WHY`.
fn explain_live(reach: &ReachResult<'_>, guard: &Guard) -> String {
    match guard {
        Guard::Symbols(syms) => crate::dead_strip_diag::render_why(
            reach,
            &syms
                .iter()
                .map(|s| s.spelled())
                .collect::<Vec<_>>()
                .join(","),
        ),
        Guard::Member { prefix, .. } => {
            crate::dead_strip_diag::render_live_dump(reach, &[prefix.to_string()])
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dead_strip_elide_columns::columns_present;
    use crate::dead_strip_elide_work::{StubShape, Working};
    use crate::link_config::LinkConfig;
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};

    fn assume(
        cfg: &LinkConfig<crate::format::MachO>,
        elided: &[bool],
        applied: &[bool],
        dropped: Columns,
    ) -> Result<Assumed, String> {
        let cfg = &cfg.elide_input(crate::dead_strip_elide_patch::patch_arm64);
        Working::new(cfg)?.finish(cfg, elided, &bodies(applied), dropped)
    }

    /// An applied stub as its code, an unapplied one left out.
    fn bodies(applied: &[bool]) -> Vec<StubShape> {
        let shape = |&a: &bool| if a { StubShape::Body } else { StubShape::Off };
        applied.iter().map(shape).collect()
    }

    const NOP: u32 = 0xD503_201F;

    fn fn_with_bl(name: &str, callee: &str) -> CompiledFunction {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&0xD503_201Fu32.to_le_bytes());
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

    /// `adrp x9; add x9, x9, #0` at 0 against `__torajs_boxed_<i>`.
    fn fn_with_mint(name: &str, i: usize) -> CompiledFunction {
        let mut bytes = Vec::new();
        bytes.extend_from_slice(&(0x9000_0000u32 | 9).to_le_bytes());
        bytes.extend_from_slice(&(0x9100_0000u32 | (9 << 5) | 9).to_le_bytes());
        let target = format!("__torajs_boxed_{i}");
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes,
            relocs: vec![
                Reloc {
                    byte_offset: 0,
                    kind: RelocKind::Page21 {
                        target_sym: crate::symbol::test_symbol(&target.clone()),
                    },
                },
                Reloc {
                    byte_offset: 4,
                    kind: RelocKind::PageOff12 {
                        target_sym: crate::symbol::test_symbol(&target),
                    },
                },
            ],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn guard() -> Guard {
        Guard::Member {
            prefix: "torajs_x-".into(),
            ignore: Vec::new(),
        }
    }

    fn site(func: &str, off: u32) -> ElidableSite {
        ElidableSite {
            func: crate::symbol::test_symbol(func),
            guard: guard(),
            shape: SiteShape::Call {
                byte_offset: off,
                replacement: CallReplacement::Nop,
            },
        }
    }

    fn cfg_with(
        funcs: Vec<CompiledFunction>,
        sites: Vec<ElidableSite>,
    ) -> LinkConfig<crate::format::MachO> {
        LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs,
            entry: crate::symbol::test_symbol("_main_user"),
            sym_table: crate::resolve::SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: true,
            strip_member_symbols: false,
            elidable_sites: sites,
            guarded_stubs: vec![GuardedStub::new(
                crate::symbol::test_function("___torajs_hook"),
                StubCode {
                    bytes: 0xD65F_03C0u32.to_le_bytes().to_vec(),
                    relocs: Vec::new(),
                    frame: FrameLayout::leaf_no_spill(),
                },
                guard(),
            )],
            image: torajs_rtimage::image::build(&[]).unwrap().into(),
            strings: Vec::new(),
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: false,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        }
    }

    #[test]
    fn assume_patches_chosen_sites_and_appends_applied_stubs() {
        let cfg = cfg_with(
            vec![fn_with_bl("_main_user", "___torajs_drain")],
            vec![site("_main_user", 4)],
        );
        let kept = assume(&cfg, &[false], &[false], Columns::NONE)
            .unwrap()
            .funcs;
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].relocs.len(), 1);
        let taken = assume(&cfg, &[true], &[true], Columns::NONE).unwrap().funcs;
        assert_eq!(taken.len(), 2);
        assert!(taken[0].relocs.is_empty());
        assert_eq!(taken[1].name.spelled(), "___torajs_hook");
        assert!(taken[1].relocs.is_empty());
    }

    #[test]
    fn assumed_mint_strips_the_orphaned_adapter() {
        // main mints adapter 1 (which calls into the any world); a
        // second fn takes the adapter's address the plain way and is
        // itself dead (unreferenced), so it must not keep it.
        let mut adapter = fn_with_bl("__boxed_f", "___torajs_anyv_unbox");
        adapter.name = crate::symbol::test_function("__boxed_f");
        let funcs = vec![fn_with_mint("_main_user", 1), adapter];
        let mint = ElidableSite {
            func: crate::symbol::test_symbol("_main_user"),
            guard: guard(),
            shape: SiteShape::FnAddr {
                addr_offset: 0,
                target: crate::symbol::test_symbol("__torajs_boxed_1"),
            },
        };
        let cfg = cfg_with(funcs, vec![mint]);
        let kept = assume(&cfg, &[false], &[false], Columns::NONE)
            .unwrap()
            .funcs;
        assert!(
            !kept[1].bytes.is_empty(),
            "adapter stays while its mint does"
        );
        let taken = assume(&cfg, &[true], &[false], Columns::NONE)
            .unwrap()
            .funcs;
        // movz x9, #0 ; nop — relocs gone, adapter emptied.
        assert_eq!(&taken[0].bytes[..4], &(0xD280_0000u32 | 9).to_le_bytes());
        assert_eq!(&taken[0].bytes[4..], &NOP.to_le_bytes());
        assert!(taken[0].relocs.is_empty());
        assert!(taken[1].bytes.is_empty(), "no mint left → adapter stripped");
        assert!(taken[1].relocs.is_empty());

        // one working list through every shape reads as a fresh copy
        let input = cfg.elide_input(crate::dead_strip_elide_patch::patch_arm64);
        let mut work = Working::new(&input).unwrap();
        for (e, a) in [(true, true), (false, false), (true, false), (false, true)] {
            work.assume(&input, &[e], &bodies(&[a]), Columns::NONE, false)
                .unwrap();
            let fresh = assume(&cfg, &[e], &[a], Columns::NONE).unwrap();
            assert_eq!(format!("{:?}", work.funcs), format!("{:?}", fresh.funcs));
        }
    }

    #[test]
    fn assumed_prologue_call_strips_the_orphaned_callee() {
        // r505 (A12) — main's one `bl` to the class prologue (a user
        // fn, `CallTarget::Func`) is a site; assumed away, the callee
        // has no reference left and the user dead-strip re-run strips it,
        // relocs and all.
        let mut main = fn_with_bl("_main_user", "unused");
        main.relocs[0].kind = RelocKind::CallSite {
            target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
        };
        let prologue = fn_with_bl("__cprologue", "___torajs_dynobj_alloc");
        let cfg = cfg_with(vec![main, prologue], vec![site("_main_user", 4)]);
        let kept = assume(&cfg, &[false], &[false], Columns::NONE)
            .unwrap()
            .funcs;
        assert!(
            !kept[1].bytes.is_empty(),
            "the prologue stays while its call does"
        );
        let taken = assume(&cfg, &[true], &[false], Columns::NONE)
            .unwrap()
            .funcs;
        assert_eq!(&taken[0].bytes[4..], &NOP.to_le_bytes());
        assert!(taken[0].relocs.is_empty());
        assert!(
            taken[1].bytes.is_empty(),
            "no call left → prologue stripped"
        );
        assert!(taken[1].relocs.is_empty());
    }

    #[test]
    fn dropped_twin_column_strips_the_twin_it_rooted() {
        use crate::link_config::{UserClassLayoutEntry, UserMethodMetaEntry};
        // main; the mono adapter (row 1); the twin adapter (row 2)
        // whose reloc is the any-world seed.
        let mut twin = fn_with_bl("__boxed___cmany_A__m", "___torajs_any_member_get_tag");
        twin.name = crate::symbol::test_function("__boxed___cmany_A__m");
        let funcs = vec![
            fn_with_bl("_main_user", "___torajs_print_i64"),
            fn_with_bl("__boxed___cm_A__m", "___torajs_anyv_box_from_pair"),
            twin,
        ];
        let mut cfg = cfg_with(funcs, Vec::new());
        cfg.guarded_stubs.clear();
        cfg.class_layouts = vec![UserClassLayoutEntry {
            child_offsets: Vec::new(),
            fields: Vec::new(),
            is_named: true,
            is_generic: false,
            methods: vec![UserMethodMetaEntry {
                name: "m".into(),
                adapter_fn_id: Some(1),
                flags: 0,
                twin_fn_id: Some(2),
            }],
        }];
        assert_eq!(
            columns_present(&cfg.class_layouts),
            Columns {
                twin: true,
                adapter: true
            }
        );
        let kept = assume(&cfg, &[], &[], Columns::NONE).unwrap();
        assert!(kept.class_layouts.is_none());
        assert!(!kept.funcs[2].bytes.is_empty(), "the row roots the twin");
        let dropped = assume(
            &cfg,
            &[],
            &[],
            Columns {
                twin: true,
                adapter: false,
            },
        )
        .unwrap();
        let layouts = dropped.class_layouts.expect("column rewritten");
        assert_eq!(layouts[0].methods[0].twin_fn_id, None);
        assert_eq!(layouts[0].methods[0].adapter_fn_id, Some(1));
        assert!(
            !dropped.funcs[1].bytes.is_empty(),
            "the adapter column stays"
        );
        assert!(
            dropped.funcs[2].bytes.is_empty(),
            "no row names the twin → stripped"
        );
        assert!(
            dropped.funcs[2].relocs.is_empty(),
            "its any-world seed goes with it"
        );
        let both = assume(
            &cfg,
            &[],
            &[],
            Columns {
                twin: true,
                adapter: true,
            },
        )
        .unwrap();
        let layouts = both.class_layouts.expect("columns rewritten");
        assert_eq!(layouts[0].methods[0].adapter_fn_id, None);
        assert_eq!(layouts[0].methods[0].name, b"m", "the name column stays");
        assert!(
            both.funcs[1].bytes.is_empty(),
            "no row names the adapter → stripped"
        );
        assert!(both.funcs[2].bytes.is_empty());
    }
}
