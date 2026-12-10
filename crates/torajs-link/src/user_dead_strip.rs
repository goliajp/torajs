//! r498 knife 4 — user-fn dead-strip (ld64 `-dead_strip` at the
//! user-atom granularity the member closure never had). Lives in the
//! link crate since r501 so `dead_strip_elide::assume` can re-run it
//! over a patched fn list (an adapter whose every mint was rewritten
//! to `movz #0` has no reference left and must stop seeding).
//!
//! Every compiled user fn's relocs used to seed the member closure
//! and the reachability pass, so a synthesized fn nothing references
//! (`__env_drop_trivial` in a closure-free program) still rooted
//! whole runtime members (its `__torajs_value_drop_heap` reloc alone
//! kept the cycle collector alive: −7,192 text on the empty
//! program). This pass computes which user fns are reachable and
//! empties the rest — `bytes.clear()` + `relocs.clear()` is the
//! whole strip, because the pipeline already treats empty-bytes
//! slots as definitionless (no layout bytes, no symtab row, no
//! seeds; `compile_module_funcs`' declaration-slot convention).
//!
//! Roots (collected from the materialized `LinkConfig` itself, so a
//! table the link layer bakes can never be missed by a caller-side
//! enumeration — the r498 gate caught exactly that: class-method
//! rows' boxed adapters lived only in `class_layouts[].methods` and
//! the first cut stripped every dispatchable method body):
//! - the entry wrapper (`_main`),
//! - every `FuncId` a link-emitted table takes the address of to
//!   CALL: vtable `slot_fids` (`__torajs_fn_<fid>`-shaped) + class-
//!   method rows' `adapter_fn_id` / `twin_fn_id`. The fn-name
//!   registry is not a root (r502): its rows LABEL an address (`f.name`
//!   / `[Function: f]` look a cell's entry up by it), so a row whose
//!   fn nothing else references can never be hit — the strip drops
//!   such rows instead ([`drop_stripped_fn_name_rows`]). Before r502
//!   every named fn's row rooted it, and a class method's `__cmany_`
//!   twin (registered for its face's `.name`) kept the any world alive
//!   through the row alone.
//! - every fn marked `exported`: the runtime-facing definitions
//!   (dispatch-arm stubs, obj_alloc / obj_drop_sized) that live
//!   archive members may call by name — member→user edges are not
//!   walked here, so the whole interposable face stays rooted
//!   (over-keeping is the safe direction; each stub is a handful of
//!   bytes) — and the fns that exist only to keep what they call.
//!   The mark, not the name: a program fn may be spelled like a
//!   runtime one.
//!
//! Edges (from a live fn's relocs): `CallTarget::Func(fid)`;
//! `Extern`/`target_sym` names that match another user fn's name;
//! the fn-address aliases (`fn_addr_syms::FN_ADDR_ALIAS_PREFIXES`).
//!
//! `TORAJS_USER_DEAD_STRIP_OFF=1` disables the pass (A/B pricing);
//! `TORAJS_USER_DEAD_STRIP_DIAG=1` prints the dead set to stderr.

use crate::fn_addr_syms::parse_fn_addr_alias;
use crate::link_config::{LinkConfig, UserClassLayoutEntry, UserVtableEntry};
use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, RelocKind};

/// The symbol names a reloc can carry (mirrors the link layer's
/// `reloc_target_name`, plus the `Func(fid)` edge it skips).
enum Edge<'a> {
    Fid(usize),
    Name(&'a str),
}

fn reloc_edge(kind: &RelocKind) -> Edge<'_> {
    match kind {
        RelocKind::CallSite {
            target: CallTarget::Func(fid),
        } => Edge::Fid(fid.0 as usize),
        RelocKind::CallSite {
            target: CallTarget::Extern(name),
        } => Edge::Name(name.spelled()),
        RelocKind::Page21 { target_sym }
        | RelocKind::PageOff12 { target_sym }
        | RelocKind::Pc32 { target_sym }
        | RelocKind::AbsPtr64 { target_sym } => Edge::Name(target_sym.spelled()),
    }
}

/// Entry point — collect the address-taken roots from every
/// fn-referencing table the config carries, then run the walk.
/// Answers the live bit per fn index.
pub fn strip_dead_user_fns<F>(cfg: &mut LinkConfig<F>) -> Vec<bool> {
    let roots = table_root_fids(cfg);
    let entry = cfg.entry.clone();
    let diag = std::env::var_os("TORAJS_USER_DEAD_STRIP_DIAG").is_some();
    let live = strip_with_roots(&mut cfg.funcs, entry.spelled(), &roots, diag);
    drop_stripped_fn_name_rows(&mut cfg.fn_name_globals, &cfg.funcs);
    live
}

/// Drop every fn-name row whose fn the strip emptied: no reference
/// means no cell can carry the address the row is keyed by, so the
/// row could never answer a lookup — and its `__torajs_fn_<fid>`
/// alias would have nothing to resolve to.
pub(crate) fn drop_stripped_fn_name_rows(
    rows: &mut Vec<crate::link_config::UserFnNameEntry>,
    funcs: &[CompiledFunction],
) {
    rows.retain(|entry| {
        funcs
            .get(entry.func_id.0 as usize)
            .is_some_and(|f| !f.bytes.is_empty())
    });
}

/// Every `FuncId` a link-emitted table takes the address of.
pub(crate) fn table_root_fids<F>(cfg: &LinkConfig<F>) -> Vec<usize> {
    table_root_fids_with(&cfg.vtable_globals, &cfg.class_layouts)
}

/// The live bit per fn of `funcs` under the strip
/// [`strip_dead_user_fns`] runs over a config carrying `vtables` and
/// `class_layouts`, without stripping: for a caller that must look
/// only at the fns the link keeps, before the config exists.
pub fn live_user_fns(
    funcs: &[CompiledFunction],
    entry: &str,
    vtables: &[UserVtableEntry],
    class_layouts: &[UserClassLayoutEntry],
) -> Vec<bool> {
    live_with_roots(funcs, entry, &table_root_fids_with(vtables, class_layouts))
}

/// [`table_root_fids`] against a class-layout table other than the
/// config's own — the elide pre-pass re-roots after dropping the
/// twin column.
pub(crate) fn table_root_fids_with(
    vtables: &[UserVtableEntry],
    class_layouts: &[UserClassLayoutEntry],
) -> Vec<usize> {
    vtables
        .iter()
        .flat_map(|vt| vt.slot_fids.iter().flatten())
        .map(|id| id.0 as usize)
        .chain(class_layouts.iter().flat_map(|cl| {
            cl.methods.iter().flat_map(|m| {
                m.adapter_fn_id
                    .map(|a| a as usize)
                    .into_iter()
                    .chain(m.twin_fn_id.map(|t| t as usize))
            })
        }))
        .collect()
}

/// Reachability walk + strip, separated from the root collection so
/// the tests (and the elide pre-pass) can drive it with their own
/// root sets. Answers the live bit per index (all true when the pass
/// is disabled).
pub(crate) fn strip_with_roots(
    funcs: &mut [CompiledFunction],
    entry: &str,
    table_root_fids: &[usize],
    diag: bool,
) -> Vec<bool> {
    let live = live_with_roots(funcs, entry, table_root_fids);
    let mut dead_fns = 0usize;
    let mut dead_bytes = 0usize;
    for (i, f) in funcs.iter_mut().enumerate() {
        if live[i] || f.bytes.is_empty() {
            continue;
        }
        dead_fns += 1;
        dead_bytes += f.bytes.len();
        if diag {
            eprintln!(
                "[user-dead-strip] dead: {} ({} bytes)",
                f.name,
                f.bytes.len()
            );
        }
        f.bytes.clear();
        f.relocs.clear();
    }
    if diag {
        eprintln!("[user-dead-strip] {dead_fns} fns / {dead_bytes} bytes stripped");
    }
    live
}

/// The reachability walk of [`strip_with_roots`].
fn live_with_roots(
    funcs: &[CompiledFunction],
    entry: &str,
    table_root_fids: &[usize],
) -> Vec<bool> {
    if std::env::var_os("TORAJS_USER_DEAD_STRIP_OFF").is_some() {
        return vec![true; funcs.len()];
    }
    let n = funcs.len();
    let idx_by_name: torajs_codegen::id_hash::HashMap<&str, usize> = funcs
        .iter()
        .enumerate()
        .map(|(i, f)| (f.name.spelled(), i))
        .collect();
    let mut live = vec![false; n];
    let mut stack: Vec<usize> = Vec::new();
    let mark = |i: usize, live: &mut Vec<bool>, stack: &mut Vec<usize>| {
        if i < n && !live[i] {
            live[i] = true;
            stack.push(i);
        }
    };
    if let Some(&e) = idx_by_name.get(entry) {
        mark(e, &mut live, &mut stack);
    }
    for &fid in table_root_fids {
        mark(fid, &mut live, &mut stack);
    }
    for (i, f) in funcs.iter().enumerate() {
        if f.exported {
            mark(i, &mut live, &mut stack);
        }
    }
    while let Some(i) = stack.pop() {
        // Split-borrow dance: collect targets before marking.
        let targets: Vec<usize> = funcs[i]
            .relocs
            .iter()
            .filter_map(|r| match reloc_edge(&r.kind) {
                Edge::Fid(j) => Some(j),
                Edge::Name(name) => {
                    if let Some(&j) = idx_by_name.get(name) {
                        Some(j)
                    } else {
                        parse_fn_addr_alias(name)
                    }
                }
            })
            .collect();
        for j in targets {
            mark(j, &mut live, &mut stack);
        }
    }
    live
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::symbol::lt::Reloc;
    use torajs_codegen::frame::FrameLayout;
    use torajs_core::ssa::FuncId;

    fn f(name: &str, relocs: Vec<Reloc>) -> CompiledFunction {
        CompiledFunction {
            name: crate::symbol::test_function(name),
            bytes: vec![0; 4],
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }
    fn call_fid(i: usize) -> Reloc {
        Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Func(FuncId(i as u32)),
            },
        }
    }
    fn call_name(n: &str) -> Reloc {
        Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol(n)),
            },
        }
    }

    #[test]
    fn dead_helper_is_emptied_live_chain_survives() {
        let mut funcs = vec![
            f("_main", vec![call_name("_main_user")]),
            f("_main_user", vec![call_fid(3)]),
            f(
                "__env_drop_trivial",
                vec![call_name("___torajs_value_drop_heap")],
            ),
            f("helper", Vec::new()),
        ];
        strip_with_roots(&mut funcs, "_main", &[], false);
        assert!(!funcs[0].bytes.is_empty());
        assert!(!funcs[1].bytes.is_empty());
        assert!(funcs[2].bytes.is_empty(), "unreferenced helper stripped");
        assert!(funcs[2].relocs.is_empty(), "its seeds go with it");
        assert!(!funcs[3].bytes.is_empty(), "Func(fid) edge keeps it");
    }

    #[test]
    fn table_and_runtime_face_roots_survive() {
        let mut funcs = vec![
            f("_main", Vec::new()),
            f("cb", Vec::new()),
            CompiledFunction {
                exported: true,
                ..f("___torajs_dispatch_str_arm", Vec::new())
            },
            f("addr_taken", Vec::new()),
        ];
        // fn_name table references __torajs_fn_3; vtable references 1.
        strip_with_roots(&mut funcs, "_main", &[1, 3], false);
        assert!(funcs.iter().all(|f| !f.bytes.is_empty()));
    }

    /// The name says nothing: a program function spelled like a
    /// runtime one (the `Math.max(...a)` reducer) goes when nothing
    /// calls it, a stub spelled like a program one stays.
    #[test]
    fn only_the_export_bit_roots() {
        let mut funcs = vec![
            f("_main", Vec::new()),
            f("__torajs_math_maxarr", Vec::new()),
            f("___torajs_lookalike", Vec::new()),
            CompiledFunction {
                exported: true,
                ..f("stub", Vec::new())
            },
        ];
        strip_with_roots(&mut funcs, "_main", &[], false);
        assert!(funcs[1].bytes.is_empty());
        assert!(funcs[2].bytes.is_empty());
        assert!(!funcs[3].bytes.is_empty());
    }

    #[test]
    fn class_method_table_roots_survive() {
        use crate::link_config::{UserClassLayoutEntry, UserMethodMetaEntry};
        use crate::resolve::SymTable;
        let mut cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![f("_main", Vec::new()), f("__boxed___cm_P__m", Vec::new())],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[]).unwrap().into(),
            strings: Vec::new(),
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: vec![UserClassLayoutEntry {
                child_offsets: Vec::new(),
                fields: Vec::new(),
                is_named: true,
                is_generic: false,
                methods: vec![UserMethodMetaEntry {
                    name: "m".into(),
                    adapter_fn_id: Some(1),
                    flags: 0,
                    twin_fn_id: None,
                }],
            }],
            force_emit_class_layouts_globals: false,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        };
        strip_dead_user_fns(&mut cfg);
        assert!(
            !cfg.funcs[1].bytes.is_empty(),
            "method-table adapter row roots its fn"
        );
    }

    #[test]
    fn a_fn_name_row_does_not_root_its_fn_and_goes_with_it() {
        use crate::link_config::UserFnNameEntry;
        use crate::resolve::SymTable;
        let row = |i: usize| UserFnNameEntry {
            func_id: torajs_codegen::FuncId(i as u32),
            name_ptr_sym: crate::symbol::test_symbol("__torajs_str_dyn_0"),
            name_len: 1,
            arity: 0,
            src_ptr_sym: None,
            src_len: 0,
        };
        let mut cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![
                f("_main", vec![call_fid(1)]),
                f("called", Vec::new()),
                f(
                    "__cmany_A__m",
                    vec![call_name("___torajs_any_member_get_tag")],
                ),
            ],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[]).unwrap().into(),
            strings: Vec::new(),
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: false,
            fn_name_globals: vec![row(1), row(2)],
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        };
        strip_dead_user_fns(&mut cfg);
        assert!(!cfg.funcs[1].bytes.is_empty());
        assert!(cfg.funcs[2].bytes.is_empty(), "a row alone roots nothing");
        assert_eq!(cfg.fn_name_globals.len(), 1, "the stripped fn's row goes");
        assert_eq!(cfg.fn_name_globals[0].func_id, torajs_codegen::FuncId(1));
    }

    #[test]
    fn fn_addr_alias_edge_keeps_target() {
        let mut funcs = vec![
            f("_main", vec![call_name("__torajs_fn_1")]),
            f("taken", Vec::new()),
            f("dead", Vec::new()),
        ];
        strip_with_roots(&mut funcs, "_main", &[], false);
        assert!(!funcs[1].bytes.is_empty());
        assert!(funcs[2].bytes.is_empty());
    }
}
