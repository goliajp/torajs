//! r499 — runtime hooks the artifact can prove idle (the policy half
//! of `torajs_link::dead_strip_elide`; that module is the mechanism).
//!
//! Two shapes, one judgment ("does the feeder member have live text
//! once the hook is assumed away"):
//!
//! **Elidable call sites** — `synthesize_main` closes every program
//! with calls that are no-ops unless something else in the artifact
//! can feed them (the cycle drain only under `TORAJS_TEARDOWN=1`):
//!
//! | call | fed only by | guard member |
//! |---|---|---|
//! | `__torajs_host_jobs_run_until_idle` | `__torajs_microtask_enqueue` / `__torajs_host_source_install` | `torajs_microtask-` |
//! | `__torajs_main_exit_code` (unhandled-rejection sweep) | a promise cell being rejected, or `reportError` reporting | symbols `__torajs_promise_track_rejection`, `__torajs_report_error_mark` |
//! | `__torajs_cycle_at_exit_drain` | `__torajs_cycle_buffer` (a cyclic-shape rc_dec) | `torajs_cycle-` |
//!
//! The exit-code call's replacement is `mov w0, #0` so the value the
//! `ret` reads is the clean-run code; the two drains are `void` and
//! become `nop`. The sweep walks a list whose one writer is the
//! `#[inline(never)]` tracker every rejection calls, so that symbol's
//! text liveness is the guard rather than the whole promise member:
//! a promise cell's drop and printer reach the member from the
//! generic value-drop / inspect dispatch of any program that drops or
//! prints a value, and the drop's teardown helpers are atoms of their
//! own that a name-based ignore list does not cover.
//!
//! **Guarded stubs** — rc-hit-zero calls
//! `__torajs_weakref_target_dying` (torajs-weak) so a `WeakRef` /
//! `WeakMap` / `WeakSet` observing the dying cell learns of it. The
//! callee returns at once when no observer was ever registered (the
//! `__torajs_weakref_active` gate), but the reference alone roots the
//! registry, and the registry's observer-invalidation path roots the
//! generic value-drop world — a third of an empty program's runtime
//! text. Observers are only ever registered by torajs-weak's own
//! entry points, so "no text of `torajs_weak-` is live other than the
//! hook itself" is exactly "no observer can exist"; the stub is then
//! a bare `ret`, the hook's own fast path.
//!
//! **Symbol-guarded stubs** (r500, RFC 20260824-s2-5 刀 4 A2/A3) —
//! the typed array kernels keep one slow path each for a receiver
//! that stopped being dense: `arr_join_*`'s exotic branch and the
//! species guard's props-bag probe, both behind seams
//! (`torajs-arr/src/exotic_seam.rs`, defaults in `torajs-dispatch`).
//! Either alone roots the whole any world (a `[1,2,3].join(",")`
//! program links 348 KB, 264 KB of it through that one branch). An
//! array only becomes exotic through `__torajs_arr_flag_exotic` and
//! only grows a props bag through `__torajs_arr_props_attach` (or the
//! regex exec attach) — `#[inline(never)]` entries of the arr crate,
//! so the evidence is those symbols' own text liveness, not the
//! member's (the arr member is live in any program with an array).
//! The stub is the loud-reject landing pad (fam ids 40+), never a
//! silent answer: a writer added later without routing through the
//! entries would surface as a named TypeError under the gate.
//!
//! **Typed sort's exotic divert** — the typed `sort(cb)` lane
//! branches to the any-world SortIndexedProperties walk
//! (`__torajs_arr_sort_exotic`, default in torajs-dispatch) when the
//! receiver carries FLAG_ARR_EXOTIC_INDEX or FLAG_ARR_ANY |
//! FLAG_ARR_ANY_HOLEY, and that one branch links 840 KB into a
//! `number[]` sort. Each bit has one `#[inline(never)]` writer in
//! torajs-arr (`__torajs_arr_flag_exotic`, `__torajs_arr_flag_any_
//! holey`), so the pair's text liveness is the guard (fam 51).
//!
//! **Typed non-integral index reads** — `xs[1.5]` on a `number[]` /
//! `string[]` names the property "1.5" (§7.1.19); the keyed read
//! that answers it roots the any world (array-copy-1m: 909 KB for
//! one `dst[n - 1]` with an F64 `n`). torajs-arr answers undefined
//! itself for a cell that cannot carry a named property and calls
//! the `__torajs_arr_typed_nonint_{f64,str,any}_slow` seams (fam 52 /
//! 53 / 56; `any` serves `boolean[]` and pointer elements) otherwise,
//! judged on every entry that can put a cell in that state: the
//! props-bag creators, the builtin-prototype mint and the Array
//! subclass allocator.
//!
//! **The static `map` lane's hole arm** — a skipped source index
//! arrives in the product as a hole (§23.1.3.21 step 6.c), and the
//! mark (`__torajs_arr_mark_last_hole`) is itself a writer of the
//! exotic flag and the props bag, so the one call rooted the species
//! probe's and the join's slow paths in every map whose product can
//! say hole. The loop copy a holey source runs reaches that arm only
//! after its header probe found the source exotic, slot-holey or
//! sparse-tailed — three bits, three `#[inline(never)]` writer
//! entries — so there the arm calls the `__torajs_arr_map_hole_slow`
//! seam (fam 54), judged on those three. The dense copy read no
//! header bit (a shortened length alone takes it to the arm) and
//! calls the writer directly.
//!
//! **A RegExp's boxed `lastIndex`** — every lastIndex consumer in
//! torajs-regex (exec / test / match / replace entries) reads the
//! numeric slot unless the any lane stored a non-number verbatim, and
//! the ToNumber behind that one branch roots the whole any world (a
//! typed regex match loop linked 562 KB, 380 KB of it through there).
//! Two `#[inline(never)]` entries write boxed form, the any
//! store and the descriptor define, so they are the guard (fam 60).
//!
//! **`shift` on a read-only `length`** — the typed lowering's lock
//! raiser (`__torajs_arr_shift_guard`) answers a frozen or sealed
//! receiver itself, but a non-writable `length` takes the spec's
//! moves and the generic delete of the last index, which roots the
//! any world in every program that shifts (fifo-queue: 512 KB). Off a
//! freeze, FLAG_ARR_LENGTH_RO has one `#[inline(never)]` writer, the
//! `length` define's (fam 61).
//!
//! **Uncaught reporter's Error rendering** (r501, 刀 4 A6) — the
//! name / prototype-chain resolver is the reporter's only edge into
//! the generic value world; a program that injected no error class
//! (nothing registers through `__torajs_register_native_error`) can
//! hold no FLAG_ERROR cell (fam 46). The unhandled-rejection
//! reporter's rendering is its twin on the same guard (fam 62): the
//! exit sweep is live in every program that can reject a promise, so
//! its name read kept the class registry's reader, and with it every
//! class prologue, in each such program.
//!
//! **Struct instance drop legs** (r502) — the typed drop of a class
//! instance / anonymous struct shape releases its expando bag, and a
//! fields-all-scalar instance buffers itself as a cycle root while it
//! carries one; both behind seams guarded on the bag's one attach
//! entry `__torajs_obj_props_attach` (torajs-rc), the scrub on
//! `__torajs_cycle_buffer` (fam 47/48/49).
//!
//! **Closure env-drop legs** (r501, 刀 4 A5) — every `__env_drop_*`
//! opens with a cycle-buffer scrub and a props-bag release; both are
//! seams (`torajs_core::ssa_lower_env_drop_and_ret_ty::emit_env_drop_
//! prologue`, defaults in torajs-dispatch) guarded on their sole
//! enablers, `__torajs_cycle_buffer` and `__torajs_closure_props_
//! attach` (fam 44/45).
//!
//! **Adapter mints** (r501, 刀 4 A1) — every closure mint stores its
//! `__boxed_` any-ABI adapter's address into the cell, and the
//! adapter's per-parameter unbox roots the whole any world (one
//! directly-called closure: 397 KB against 84 KB). The runtime reads
//! that slot only through torajs-rc's `#[inline(never)]`
//! `__torajs_closure_boxed_entry`, so each mint's `adrp/add` pair
//! (codegen's `__torajs_boxed_<i>` alias — the other address-takers
//! of the same adapter, the class registries, use `__torajs_fn_<i>`
//! and are never touched) is a `SiteShape::FnAddr` site guarded on
//! that symbol; assumed, it stores 0 and the link strips the orphaned
//! adapter (`dead_strip_elide::assume`).
//!
//! **The `URL` and `URLSearchParams` inspect hooks' installs** — a
//! program that uses `URL` (or `URLSearchParams`) opens by telling the
//! struct printer which class tags print through torajs-url-rt's hook,
//! and that call roots the hook, the printed form's layout and the
//! output sink. The printer asks for a hook only
//! through torajs-meta's `#[inline(never)]`
//! `__torajs_struct_inspect_hook_run`, so with that symbol dead (no
//! struct printer in the artifact) the install is a bare `ret`. Offered
//! only to a program that declares the install.
//!
//! Every feeder lives in the guard member (or IS the guard symbol)
//! and is reached from any other crate through an extern symbol, so
//! a kept verdict is conservative and an assumed one is exact. The
//! evidence is reloc reachability; the runtime is never asked to
//! check at run time.

use std::sync::Arc;

use torajs_core::ssa::Module;
use torajs_link::format::{ObjectFormat, c_name};
use torajs_link::link_config::{
    CallReplacement, ElidableSite, Guard, GuardedStub, SiteShape, StubCode,
};
use torajs_link::symbol::lt::{CallTarget, CompiledFunction, RelocKind};
use torajs_link::symbol::{MachoName, StandIn, Symbol, c_symbol_static, stand_in};
use torajs_unit_build::back::glue::Glue;
use torajs_unit_build::back::synthesize::user_main;

mod symbol_stubs;
use symbol_stubs::{SYMBOL_STUBS, ZERO_STUBS};

/// What feeds a drain: a member (by prefix, less its entry points
/// that cannot feed it) or the symbols that can, in Mach-O's spelling.
enum Feeder {
    Member(&'static str, &'static [&'static str]),
    Symbols(&'static [&'static str]),
}

/// (callee symbol as the reloc names it, its feeder, what replaces
/// the call).
const SITES: [(&str, Feeder, CallReplacement); 3] = [
    (
        "___torajs_host_jobs_run_until_idle",
        Feeder::Member("torajs_microtask-", &[]),
        CallReplacement::Nop,
    ),
    (
        "___torajs_main_exit_code",
        Feeder::Symbols(&[
            "___torajs_promise_track_rejection",
            "___torajs_report_error_mark",
        ]),
        CallReplacement::ZeroResult32,
    ),
    (
        "___torajs_cycle_at_exit_drain",
        Feeder::Member("torajs_cycle-", &[]),
        CallReplacement::Nop,
    ),
];

impl Feeder {
    fn guard<F: ObjectFormat>(&self) -> Guard {
        match self {
            Feeder::Member(prefix, ignore) => guard::<F>(prefix, ignore),
            Feeder::Symbols(syms) => Guard::Symbols(macho_refs::<F>(syms)),
        }
    }
}

fn guard<F: ObjectFormat>(prefix: &'static str, ignore: &[&'static str]) -> Guard {
    Guard::Member {
        prefix: prefix.into(),
        ignore: macho_refs::<F>(ignore),
    }
}

/// References to C names written in Mach-O's spelling.
fn macho_refs<F: ObjectFormat>(machos: &[&'static str]) -> Vec<Symbol> {
    (machos.iter())
        .map(|&m| c_symbol_static::<F>(MachoName::literal(m)))
        .collect()
}

/// The rc entry every boxed-entry read goes through
/// (`torajs_rc::closure_entry`).
const BOXED_ENTRY_READER: &str = "___torajs_closure_boxed_entry";

/// Every conditional site: the drain calls in the user main body,
/// then every adapter mint in any fn, each in reloc order.
pub(crate) fn collect_elidable_sites<F: ObjectFormat>(
    funcs: &[CompiledFunction],
) -> Vec<ElidableSite> {
    let mut out = drain_sites::<F>(funcs);
    out.extend(adapter_mint_sites::<F>(funcs));
    out
}

fn drain_sites<F: ObjectFormat>(funcs: &[CompiledFunction]) -> Vec<ElidableSite> {
    let user_main = user_main();
    let Some(main) = funcs.iter().find(|f| f.name == user_main) else {
        return Vec::new();
    };
    main.relocs
        .iter()
        .filter_map(|r| {
            let RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } = &r.kind
            else {
                return None;
            };
            let (_, feeder, replacement) = SITES.iter().find(|s| name.is_c::<F>(c_name(s.0)))?;
            Some(ElidableSite {
                func: user_main.symbol().clone(),
                guard: feeder.guard::<F>(),
                shape: SiteShape::Call {
                    byte_offset: r.byte_offset,
                    replacement: *replacement,
                },
            })
        })
        .collect()
}

fn adapter_mint_sites<F: ObjectFormat>(funcs: &[CompiledFunction]) -> Vec<ElidableSite> {
    let guard = Guard::Symbols(vec![c_symbol_static::<F>(MachoName::literal(
        BOXED_ENTRY_READER,
    ))]);
    funcs
        .iter()
        .filter(|f| !f.bytes.is_empty())
        .flat_map(|f| {
            f.relocs.iter().filter_map(|r| {
                // an address-of's one reloc: the adrp's on aarch64, the lea's on x86-64
                let (RelocKind::Page21 { target_sym } | RelocKind::Pc32 { target_sym }) = &r.kind
                else {
                    return None;
                };
                target_sym
                    .spelled()
                    .starts_with("__torajs_boxed_")
                    .then(|| ElidableSite {
                        func: f.name.symbol().clone(),
                        guard: guard.clone(),
                        shape: SiteShape::FnAddr {
                            addr_offset: r.byte_offset,
                            target: target_sym.clone(),
                        },
                    })
            })
        })
        .collect()
}

/// The stubs every `tr build` offers the link judgment: the weak
/// hook (`ret`, member-guarded on `torajs_weak-` ignoring itself)
/// and the symbol-guarded exotic slow paths.
pub(crate) fn guarded_stubs<F: ObjectFormat, I: Glue>() -> Vec<GuardedStub> {
    let weak_hook = StandIn::__torajs_weakref_target_dying;
    let mut out = vec![GuardedStub::new(
        stand_in::<F>(weak_hook),
        StubCode::leaf(I::RETURN),
        guard::<F>("torajs_weak-", &[weak_hook.macho_name()]),
    )];
    let forced = std::env::var("TORAJS_LINK_STUB_FORCE").unwrap_or_default();
    // diagnosis: a named stub with no enabler is always taken
    let guard_of = |sym: StandIn, writers: &[&'static str]| {
        let forced_on = forced.split(',').any(|f| f == sym.macho_name());
        let writers: &[&'static str] = if forced_on { &[] } else { writers };
        Guard::Symbols(macho_refs::<F>(writers))
    };
    out.extend(SYMBOL_STUBS.iter().map(|(sym, writers, fam_id)| {
        let ptr = PTR_RETURNING.contains(sym);
        let (bytes, relocs) = if TRAPPING.contains(sym) {
            torajs_unit_build::back::reject_stub::trap_stub_in::<F, I>(*fam_id)
        } else {
            torajs_unit_build::back::reject_stub::reject_stub_in::<F, I>(*fam_id, ptr)
        };
        let code = StubCode {
            bytes,
            relocs,
            frame: I::REJECT_FRAME,
        };
        GuardedStub::new(stand_in::<F>(*sym), code, guard_of(*sym, writers))
    }));
    let zero = Arc::new(StubCode::leaf(I::ANSWER_ZERO));
    out.extend(ZERO_STUBS.iter().map(|(sym, entries)| GuardedStub {
        sym: stand_in::<F>(*sym),
        code: zero.clone(),
        guard: Arc::new(guard_of(*sym, entries)),
    }));
    out
}

/// The `ret` that stands in for the `URL`, `URLSearchParams` and
/// `Blob` inspect hooks' installs while no struct printer is live, for
/// each the program declares.
pub(crate) fn url_inspect_install_stubs<F: ObjectFormat, I: Glue>(
    module: &Module,
) -> Vec<GuardedStub> {
    let installs = [
        (
            module.url_inspect_install,
            StandIn::__torajs_url_inspect_install,
        ),
        (
            module.url_params_inspect_install,
            StandIn::__torajs_url_params_inspect_install,
        ),
        (
            module.blob_inspect_install,
            StandIn::__torajs_blob_inspect_install,
        ),
    ];
    let hook_run = Guard::Symbols(vec![c_symbol_static::<F>(MachoName::literal(
        "___torajs_struct_inspect_hook_run",
    ))]);
    (installs.into_iter().filter(|(declared, _)| *declared))
        .map(|(_, sym)| {
            GuardedStub::new(
                stand_in::<F>(sym),
                StubCode::leaf(I::RETURN),
                hook_run.clone(),
            )
        })
        .collect()
}

/// The symbol-guarded seams whose zero answer means "a throw is
/// pending": a pointer (a Str cell), or an integer or bool the caller
/// decodes with 0 as the throw; their stubs land on the NULL pad.
const PTR_RETURNING: [StandIn; 10] = [
    StandIn::__torajs_arr_join_exotic,
    StandIn::__torajs_arr_typed_nonint_str_slow,
    StandIn::__torajs_proxy_set_prototype_of,
    StandIn::__torajs_proxy_is_extensible,
    StandIn::__torajs_proxy_define_from_flags,
    StandIn::__torajs_proxy_set_slow,
    StandIn::__torajs_proxy_has_slow,
    StandIn::__torajs_proxy_delete_slow,
    StandIn::__torajs_proxy_create_data_slow,
    StandIn::__torajs_proxy_receiver_set_slow,
];

/// The symbol-guarded seams whose caller runs no throw check after the
/// call, so a pending TypeError would be read past or caught by user
/// code: their stubs land on the trap pad, which stops on a trap
/// instruction.
const TRAPPING: [StandIn; 3] = [
    StandIn::__torajs_regex_walk_parked,
    StandIn::__torajs_regex_walk_release_parked,
    StandIn::__torajs_class_has_instance_inherited,
];

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_codegen::frame::FrameLayout;
    use torajs_codegen::isa::Arm64;
    use torajs_link::symbol::lt::Reloc;

    /// `ret` (x30).
    const RET: u32 = 0xD65F_03C0;

    fn f(name: &str, callees: &[&str]) -> CompiledFunction {
        CompiledFunction {
            name: torajs_link::symbol::test_function(name),
            bytes: vec![0; 4 * callees.len()],
            relocs: callees
                .iter()
                .enumerate()
                .map(|(i, c)| Reloc {
                    byte_offset: (4 * i) as u32,
                    kind: RelocKind::CallSite {
                        target: CallTarget::Extern(torajs_link::symbol::c_symbol::<
                            torajs_link::format::Elf64,
                        >(c)),
                    },
                })
                .collect(),
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    #[test]
    fn only_main_drain_sites_are_collected() {
        let funcs = vec![
            f("helper", &["___torajs_cycle_at_exit_drain"]),
            f(
                user_main().spelled(),
                &[
                    "___torajs_print_i64",
                    "___torajs_host_jobs_run_until_idle",
                    "___torajs_main_exit_code",
                    "___torajs_cycle_at_exit_drain",
                ],
            ),
        ];
        let sites = collect_elidable_sites::<torajs_link::format::MachO>(&funcs);
        let got: Vec<(u32, String, CallReplacement)> = sites
            .iter()
            .map(|s| {
                let SiteShape::Call {
                    byte_offset,
                    replacement,
                } = s.shape
                else {
                    panic!("drain sites are calls");
                };
                (byte_offset, s.guard.to_string(), replacement)
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    4,
                    "member:torajs_microtask-".to_string(),
                    CallReplacement::Nop
                ),
                (
                    8,
                    "syms:___torajs_promise_track_rejection|___torajs_report_error_mark"
                        .to_string(),
                    CallReplacement::ZeroResult32
                ),
                (12, "member:torajs_cycle-".to_string(), CallReplacement::Nop),
            ]
        );
        assert!(
            sites
                .iter()
                .all(|s| s.func.spelled() == user_main().spelled())
        );
        let Guard::Member { ignore, .. } = &sites[0].guard else {
            panic!("microtask site is member-guarded");
        };
        assert!(ignore.is_empty());
    }

    #[test]
    fn no_main_means_no_drain_sites() {
        assert!(
            collect_elidable_sites::<torajs_link::format::MachO>(&[f(
                "x",
                &["___torajs_main_exit_code"]
            )])
            .is_empty()
        );
    }

    #[test]
    fn adapter_mints_are_symbol_guarded_fn_addr_sites_in_any_fn() {
        let pair = |off: u32, sym: &str| {
            [
                Reloc {
                    byte_offset: off,
                    kind: RelocKind::Page21 {
                        target_sym: torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(
                            sym,
                        ),
                    },
                },
                Reloc {
                    byte_offset: off + 4,
                    kind: RelocKind::PageOff12 {
                        target_sym: torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(
                            sym,
                        ),
                    },
                },
            ]
        };
        let mut helper = f("helper", &[]);
        helper.bytes = vec![0; 16];
        helper.relocs = pair(0, "__torajs_boxed_3")
            .into_iter()
            .chain(pair(8, "__torajs_fn_3"))
            .collect();
        let mut stripped = helper.clone();
        stripped.name = torajs_link::symbol::test_function("stripped");
        stripped.bytes.clear();
        let sites = collect_elidable_sites::<torajs_link::format::MachO>(&[
            f(user_main().spelled(), &[]),
            helper,
            stripped,
        ]);
        assert_eq!(
            sites.len(),
            1,
            "the plain fn_addr alias is never a site; a stripped fn has none"
        );
        assert_eq!(sites[0].func.spelled(), "helper");
        assert_eq!(
            sites[0].guard.to_string(),
            "syms:___torajs_closure_boxed_entry"
        );
        let SiteShape::FnAddr {
            addr_offset,
            ref target,
        } = sites[0].shape
        else {
            panic!("mint is a fn-addr site");
        };
        assert_eq!((addr_offset, target.spelled()), (0, "__torajs_boxed_3"));
    }

    #[test]
    fn an_x86_64_adapter_mint_is_its_lea_field() {
        let mut helper = f("helper", &[]);
        helper.bytes = vec![0; 14];
        helper.relocs = [(3, "__torajs_boxed_3"), (10, "__torajs_fn_3")]
            .map(|(byte_offset, sym)| Reloc {
                byte_offset,
                kind: RelocKind::Pc32 {
                    target_sym: torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(sym),
                },
            })
            .into();
        let sites = collect_elidable_sites::<torajs_link::format::Elf64>(&[helper]);
        assert_eq!(sites.len(), 1);
        let SiteShape::FnAddr {
            addr_offset,
            ref target,
        } = sites[0].shape
        else {
            panic!("mint is a fn-addr site");
        };
        assert_eq!((addr_offset, target.spelled()), (3, "__torajs_boxed_3"));
    }

    #[test]
    fn an_elf_link_reads_every_name_in_its_own_spelling() {
        let funcs = [f(
            user_main().spelled(),
            &[
                "__torajs_host_jobs_run_until_idle",
                "__torajs_main_exit_code",
                "___torajs_cycle_at_exit_drain",
            ],
        )];
        let sites = collect_elidable_sites::<torajs_link::format::Elf64>(&funcs);
        let guards: Vec<String> = sites.iter().map(|s| s.guard.to_string()).collect();
        assert_eq!(
            guards,
            [
                "member:torajs_microtask-",
                "syms:__torajs_promise_track_rejection|__torajs_report_error_mark"
            ],
            "a Mach-O spelled call is no ELF drain"
        );
        let stubs = guarded_stubs::<torajs_link::format::Elf64, Arm64>();
        assert_eq!(
            stubs.len(),
            guarded_stubs::<torajs_link::format::MachO, Arm64>().len()
        );
        assert_eq!(stubs[0].sym.spelled(), "__torajs_weakref_target_dying");
        let Guard::Member { ignore, .. } = &*stubs[0].guard else {
            panic!("weak hook is member-guarded");
        };
        assert_eq!(
            ignore.iter().map(|s| s.spelled()).collect::<Vec<_>>(),
            &["__torajs_weakref_target_dying"]
        );
        assert_eq!(stubs[1].sym.spelled(), "__torajs_arr_join_exotic");
        assert_eq!(stubs[1].guard.to_string(), "syms:__torajs_arr_flag_exotic");
        let RelocKind::CallSite {
            target: CallTarget::Extern(pad),
        } = &stubs[1].code.relocs[0].kind
        else {
            panic!("a reject stub branches to its pad");
        };
        assert_eq!(pad.spelled(), "__torajs_dispatch_stub_reject_ptr");
    }

    #[test]
    fn weak_hook_stub_ignores_only_itself() {
        let stubs = guarded_stubs::<torajs_link::format::MachO, Arm64>();
        assert_eq!(stubs[0].sym.spelled(), "___torajs_weakref_target_dying");
        assert_eq!(stubs[0].code.bytes, RET.to_le_bytes());
        assert!(stubs[0].code.relocs.is_empty());
        assert_eq!(stubs[0].guard.to_string(), "member:torajs_weak-");
        let Guard::Member { ignore, .. } = &*stubs[0].guard else {
            panic!("weak hook is member-guarded");
        };
        assert_eq!(
            ignore.iter().map(|s| s.spelled()).collect::<Vec<_>>(),
            &["___torajs_weakref_target_dying"]
        );
    }

    #[test]
    fn exotic_slow_path_stubs_are_symbol_guarded_loud_rejects() {
        let stubs = guarded_stubs::<torajs_link::format::MachO, Arm64>();
        assert_eq!(stubs.len(), 40);
        assert_eq!(
            stubs[22].sym.spelled(),
            "___torajs_dynobj_define_from_desc_forward"
        );
        assert_eq!(stubs[34].sym.spelled(), "___torajs_proxy_receiver_set_slow");
        for proxy_seam in &stubs[22..35] {
            assert_eq!(
                proxy_seam.guard.to_string(),
                "syms:___torajs_proxy_create|___torajs_proxy_revocable"
            );
            assert_eq!(
                &proxy_seam.code.bytes[..4],
                &(0xD280_0000u32 | (66 << 5) | 7).to_le_bytes()
            );
        }
        let held = &stubs[35];
        assert_eq!(held.sym.spelled(), "___torajs_capture_box_release_held");
        assert_eq!(
            held.guard.to_string(),
            "syms:___torajs_capture_box_alloc|___torajs_capture_box_alloc_any|___torajs_capture_box_retype"
        );
        assert_eq!(
            &held.code.bytes[..4],
            &(0xD280_0000u32 | (66 << 5) | 7).to_le_bytes()
        );
        let result_thenable = &stubs[39];
        assert_eq!(
            result_thenable.sym.spelled(),
            "___torajs_combinator_result_thenable_slow"
        );
        assert_eq!(
            result_thenable.code.bytes,
            torajs_link::isa_arm64::ANSWER_ZERO_STUB
        );
        assert!(result_thenable.code.relocs.is_empty());
        assert_eq!(
            result_thenable.guard.to_string(),
            "syms:___torajs_anyv_promise_resolve"
        );
        let json_walk = &stubs[21];
        assert_eq!(
            json_walk.sym.spelled(),
            "___torajs_anyv_json_stringify_exotic_obj"
        );
        assert_eq!(
            json_walk.guard.to_string(),
            "syms:___torajs_obj_flag_exotic_field|___torajs_obj_props_attach"
        );
        assert_eq!(
            &json_walk.code.bytes[..4],
            &(0xD280_0000u32 | (65 << 5) | 7).to_le_bytes()
        );
        let reparented = &stubs[20];
        assert_eq!(
            reparented.sym.spelled(),
            "___torajs_struct_lacks_in_user_proto_slow"
        );
        assert_eq!(
            reparented.guard.to_string(),
            "syms:___torajs_struct_user_proto_raise"
        );
        assert_eq!(
            &reparented.code.bytes[..4],
            &(0xD280_0000u32 | (64 << 5) | 7).to_le_bytes()
        );
        let thenable = &stubs[19];
        assert_eq!(
            thenable.sym.spelled(),
            "___torajs_promise_settle_thenable_slow"
        );
        assert_eq!(
            thenable.guard.to_string(),
            "syms:___torajs_promise_obj_return_mark|___torajs_then_twin_run"
        );
        let unhandled = &stubs[18];
        assert_eq!(
            unhandled.sym.spelled(),
            "___torajs_unhandled_error_render_slow"
        );
        assert_eq!(
            unhandled.guard.to_string(),
            "syms:___torajs_register_native_error"
        );
        assert_eq!(
            &unhandled.code.bytes[..4],
            &(0xD280_0000u32 | (62 << 5) | 7).to_le_bytes()
        );
        let shift_ro = &stubs[17];
        assert_eq!(shift_ro.sym.spelled(), "___torajs_arr_shift_ro_length_slow");
        assert_eq!(
            shift_ro.guard.to_string(),
            "syms:___torajs_arr_flag_length_ro"
        );
        assert_eq!(
            &shift_ro.code.bytes[..4],
            &(0xD280_0000u32 | (61 << 5) | 7).to_le_bytes()
        );
        let last_index = &stubs[16];
        assert_eq!(
            last_index.sym.spelled(),
            "___torajs_regex_last_index_boxed_num"
        );
        assert_eq!(
            last_index.guard.to_string(),
            "syms:___torajs_regex_last_index_store_boxed|___torajs_regex_last_index_define"
        );
        assert_eq!(
            &last_index.code.bytes[..4],
            &(0xD280_0000u32 | (60 << 5) | 7).to_le_bytes()
        );
        let map_hole = &stubs[14];
        assert_eq!(map_hole.sym.spelled(), "___torajs_arr_map_hole_slow");
        assert_eq!(
            map_hole.guard.to_string(),
            "syms:___torajs_arr_flag_exotic|___torajs_arr_flag_any_holey|\
             ___torajs_arr_flag_sparse_tail"
        );
        assert_eq!(
            &map_hole.code.bytes[..4],
            &(0xD280_0000u32 | (54 << 5) | 7).to_le_bytes()
        );
        for (i, fam, sym) in [
            (12, 52u32, "___torajs_arr_typed_nonint_f64_slow"),
            (13, 53, "___torajs_arr_typed_nonint_str_slow"),
            (15, 56, "___torajs_arr_typed_nonint_any_slow"),
        ] {
            let read = &stubs[i];
            assert_eq!(read.sym.spelled(), sym);
            assert_eq!(
                read.guard.to_string(),
                "syms:___torajs_arr_props_attach|___torajs_arrprops_attach_exec3|\
                 ___torajs_get_builtin_prototype|___torajs_arr_subclass_alloc"
            );
            assert_eq!(
                &read.code.bytes[..4],
                &(0xD280_0000u32 | (fam << 5) | 7).to_le_bytes()
            );
        }
        let sort = &stubs[11];
        assert_eq!(sort.sym.spelled(), "___torajs_arr_sort_exotic");
        assert_eq!(
            sort.guard.to_string(),
            "syms:___torajs_arr_flag_exotic|___torajs_arr_flag_any_holey"
        );
        assert_eq!(
            &sort.code.bytes[..4],
            &(0xD280_0000u32 | (51 << 5) | 7).to_le_bytes()
        );
        let guard = &stubs[9];
        assert_eq!(guard.sym.spelled(), "___torajs_obj_field_set_exotic");
        assert_eq!(
            guard.guard.to_string(),
            "syms:___torajs_obj_freeze|___torajs_obj_flag_exotic_field"
        );
        assert_eq!(
            &guard.code.bytes[..4],
            &(0xD280_0000u32 | (50 << 5) | 7).to_le_bytes()
        );
        let read_guard = &stubs[10];
        assert_eq!(read_guard.sym.spelled(), "___torajs_obj_field_get_exotic");
        assert_eq!(
            read_guard.guard.to_string(),
            "syms:___torajs_obj_flag_exotic_field"
        );
        assert_eq!(
            &read_guard.code.bytes[..4],
            &(0xD280_0000u32 | (57 << 5) | 7).to_le_bytes()
        );
        check_exotic_array_and_closure_stubs(&stubs);
    }

    fn check_exotic_array_and_closure_stubs(stubs: &[torajs_link::link_config::GuardedStub]) {
        let join = &stubs[1];
        assert_eq!(join.sym.spelled(), "___torajs_arr_join_exotic");
        assert_eq!(join.guard.to_string(), "syms:___torajs_arr_flag_exotic");
        // movz x7, #40 ; b <reject>
        assert_eq!(
            &join.code.bytes[..4],
            &(0xD280_0000u32 | (40 << 5) | 7).to_le_bytes()
        );
        assert_eq!(&join.code.bytes[4..], &[0x00, 0x00, 0x00, 0x14]);
        assert_eq!(join.code.relocs.len(), 1);
        assert_eq!(join.code.relocs[0].byte_offset, 4);
        let species = &stubs[2];
        assert_eq!(species.sym.spelled(), "___torajs_arr_species_guard_slow");
        assert_eq!(
            species.guard.to_string(),
            "syms:___torajs_arr_props_attach|___torajs_arrprops_attach_exec3|\
             ___torajs_arr_props_attach_index"
        );
        assert_eq!(
            &species.code.bytes[..4],
            &(0xD280_0000u32 | (41 << 5) | 7).to_le_bytes()
        );
        assert_eq!(stubs[3].sym.spelled(), "___torajs_arr_drop_props_slow");
        assert_eq!(stubs[3].guard.to_string(), species.guard.to_string());
        assert_eq!(stubs[4].sym.spelled(), "___torajs_arr_drop_subclass_slow");
        assert_eq!(
            stubs[4].guard.to_string(),
            "syms:___torajs_arr_subclass_alloc"
        );
        assert_eq!(
            &stubs[4].code.bytes[..4],
            &(0xD280_0000u32 | (43 << 5) | 7).to_le_bytes()
        );
        assert_eq!(stubs[5].sym.spelled(), "___torajs_closure_drop_props_slow");
        assert_eq!(
            stubs[5].guard.to_string(),
            "syms:___torajs_closure_props_attach"
        );
        assert_eq!(
            stubs[6].sym.spelled(),
            "___torajs_uncaught_error_render_slow"
        );
        assert_eq!(
            stubs[6].guard.to_string(),
            "syms:___torajs_register_native_error"
        );
    }

    #[test]
    fn replace_walk_seam_stubs_land_on_the_trap_pad() {
        let stubs = guarded_stubs::<torajs_link::format::MachO, Arm64>();
        for (walk_seam, sym) in stubs[36..38].iter().zip([
            "___torajs_regex_walk_parked",
            "___torajs_regex_walk_release_parked",
        ]) {
            assert_eq!(walk_seam.sym.spelled(), sym);
            assert_eq!(
                walk_seam.guard.to_string(),
                "syms:___torajs_regex_compile_inplace"
            );
            assert_eq!(
                &walk_seam.code.bytes[..4],
                &(0xD280_0000u32 | (68 << 5) | 7).to_le_bytes()
            );
            let RelocKind::CallSite {
                target: CallTarget::Extern(pad),
            } = &walk_seam.code.relocs[0].kind
            else {
                panic!("a reject stub branches to its pad");
            };
            assert_eq!(pad.spelled(), "___torajs_dispatch_stub_reject_trap");
        }
    }

    #[test]
    fn class_inherited_seam_stub_lands_on_the_trap_pad() {
        let stubs = guarded_stubs::<torajs_link::format::MachO, Arm64>();
        let seam = &stubs[38];
        assert_eq!(seam.sym.spelled(), "___torajs_class_has_instance_inherited");
        assert_eq!(seam.guard.to_string(), "syms:___torajs_proxy_ctor_value");
        assert_eq!(
            &seam.code.bytes[..4],
            &(0xD280_0000u32 | (69 << 5) | 7).to_le_bytes()
        );
        let RelocKind::CallSite {
            target: CallTarget::Extern(pad),
        } = &seam.code.relocs[0].kind
        else {
            panic!("a reject stub branches to its pad");
        };
        assert_eq!(pad.spelled(), "___torajs_dispatch_stub_reject_trap");
    }

    /// A stub that calls opens a frame under Microsoft x64, whose unwind
    /// entry is built from the frame the stub carries; elsewhere every
    /// stub carries the trivial frame.
    #[test]
    fn a_stub_that_calls_carries_its_frame_only_under_win64() {
        use torajs_codegen::isa::{X86_64, X86_64Win64};
        let stubs = guarded_stubs::<torajs_link::format::Pe, X86_64Win64>();
        assert!(stubs.iter().any(|s| !s.code.relocs.is_empty()));
        for s in &stubs {
            let calls = !s.code.relocs.is_empty();
            assert_eq!(calls, !s.code.frame.is_trivial(), "{}", s.sym);
        }
        for s in guarded_stubs::<torajs_link::format::MachO, Arm64>()
            .iter()
            .chain(&guarded_stubs::<torajs_link::format::Elf64, X86_64>())
        {
            assert!(s.code.frame.is_trivial(), "{}", s.sym);
        }
    }
}
