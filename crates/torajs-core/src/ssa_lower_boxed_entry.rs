//! Boxed dual-entry synthesis. For every lifted closure body fn the
//! module carries, synthesize a `__boxed_<name>(env, argv: *const
//! AnyValue, argc) -> AnyValue` adapter (the V8 JSFunction code-entry
//! analogue): unbox each argument slot per the body's static parameter
//! type, call the body directly (known FuncId), box the native return.
//! The closure construction site stores the adapter's address at
//! `CLOSURE_BOXED_ENTRY_OFF` so any-world dynamic call sites
//! (`o.f(x)` through a dynobj, Array HO callbacks) dispatch through
//! one uniform ABI without knowing the native signature.
//!
//! Synthesized in Pass 1 (`setup_callable_infra`, the same freeze
//! point as the promise thunks — the module fn list is no longer
//! growable once per-fn lowering starts). Modules without closures
//! synthesize nothing.
//!
//! Bound (entry stays 0 → the runtime answers a catchable TypeError,
//! never a silent wrong call): a param/ret type outside the boxable
//! set (struct-by-value etc.). More fixed params than
//! [`MAX_BOXED_PARAMS`] read off a widened argv copy (`wide_argv`).
//!
//! Argument ledger: argv slots are BORROWED (the dynamic caller owns
//! them); unboxed heap pointers pass through as borrows — the native
//! callee's usual caller-keeps-args-alive convention. The native
//! return (cells +1 owned) transfers into the box, which the adapter
//! returns still owned — matching the boxed-value convention the
//! dispatcher's callers expect.

use std::collections::{HashMap, HashSet};

use crate::ast::Ast;
use crate::ssa::{self, FuncId, Module, Type};

mod unbox;
use unbox::{BoxedCoerceIntrinsics, declare_coerce_intrinsics};

/// The argv slots every adapter caller keeps readable (undefined past argc).
pub(crate) const MAX_BOXED_PARAMS: usize = 8;

/// Intrinsic FuncIds the adapters call — a narrow slice of
/// `Intrinsics` so Pass 1 doesn't need the whole table.
pub(crate) struct BoxedEntryIntrinsics {
    /// `__torajs_anyv_box_from_pair(tag, value) -> AnyValue`.
    pub(crate) any_box: crate::ssa::Kernel,
    /// `__torajs_anyv_to_number(v) -> f64` (ES ToNumber).
    pub(crate) any_to_number: crate::ssa::Kernel,
    /// `__torajs_anyv_to_f64_slot(v) -> f64` — ToNumber, except that
    /// `undefined` keeps the F64 sentinel (a `number` parameter slot).
    pub(crate) any_to_f64_slot: crate::ssa::Kernel,
    /// `__torajs_anyv_to_bool(v) -> bool` (ES ToBoolean).
    pub(crate) any_to_bool: crate::ssa::Kernel,
    /// `__torajs_anyv_unbox_tag(v) -> i64` (5 = undefined) — the
    /// mono adapter's lossy-slot test ahead of its unboxes.
    pub(crate) any_unbox_tag: crate::ssa::Kernel,
    /// `__torajs_anyv_unbox_value(v) -> i64` (cell ptr bits).
    pub(crate) any_unbox_value: crate::ssa::Kernel,
    /// `__torajs_anyv_unbox_settle(v, raw)` — reclaims the ShortStr
    /// materialization a borrow-shaped `any_unbox_value` minted
    /// (no-op otherwise); the heap/ptr param legs emit it after the
    /// body call so the borrow stays live across it.
    pub(crate) any_unbox_settle: crate::ssa::Kernel,
    /// `__torajs_str_drop(s)` — releases the Str-param ToString
    /// temps (see `anyv_to_str` below, declared lazily — the
    /// intrinsics table only carries the pair-ABI
    /// `__torajs_anyv_to_str_pair`).
    pub(crate) str_drop: crate::ssa::Kernel,
    /// `__torajs_arr_alloc_any(cap) -> Ptr` — the rest-param
    /// adapter's fresh Arr<Any>.
    pub(crate) arr_alloc_any: crate::ssa::Kernel,
    /// `__torajs_arr_any_push(arr, argv, argc, recv_slot) -> len` —
    /// fills it from the trailing argv window (incs stored cells;
    /// argv slots stay borrowed).
    pub(crate) arr_any_push: crate::ssa::Kernel,
    /// `__torajs_anyv_or_default(v, tag, bits)` — the S2.39
    /// literal-default substitution kernel, shared with the
    /// direct-call terminal (S3.8) through the intrinsics table.
    pub(crate) anyv_or_default: crate::ssa::Kernel,
    /// `__torajs_arr_mark_kind(arr, chain)` — stamps a typed array's
    /// element-kind chain so the any lane can decode its slots. The
    /// adapter's array RETURN needs it for the same reason an array
    /// ARGUMENT does (RFC 20260823-proxy-substrate 刀 4b).
    pub(crate) arr_mark_kind: crate::ssa::Kernel,
    /// `__torajs_anyv_box_str_slot(s) -> AnyValue` — a Str RETURN
    /// crosses into the any world through the slot's own encoding,
    /// so the undefined sentinel a string slot carries comes out as
    /// `undefined`, not as a heap box of the sentinel cell.
    pub(crate) anyv_box_str_slot: crate::ssa::Kernel,
}

/// Walk the lifted closure fns and synthesize one adapter each.
/// Returns `body fid → (adapter fid, adapter sig)` for the closure
/// construction sites, and the bodies whose adapter hands a receiver
/// it cannot bind to the twin ([`receiver_reroutes`]).
// the lowering tables it reads and the module tables it extends are separate borrows
#[allow(clippy::too_many_arguments)]
pub(crate) fn synthesize_boxed_entries(
    ast: &Ast,
    call_retargets: &crate::ssa_lower::CallRetargets,
    module: &mut Module,
    fn_table: &mut crate::ssa::FnTable,
    fn_sigs: &mut crate::ssa::FnSigs,
    fn_sig_ids: &mut crate::ssa::id_hash::HashMap<FuncId, ssa::SigId>,
    intr: &BoxedEntryIntrinsics,
    anon_stamp_pool: &crate::ssa_lower_anon_stamp::AnonStampPoolCell,
    class_name_to_tag: &HashMap<String, u32>,
    aliases: &HashMap<String, Type>,
    arr_layouts: &crate::ssa::ArrLayouts,
    struct_layouts: &[Vec<(crate::ast::PropKey, Type)>],
    widths: &crate::num_width::WidthTable,
) -> (HashMap<FuncId, (FuncId, ssa::SigId)>, HashSet<FuncId>) {
    let mut kins = kin::Kins::new(
        ast,
        class_name_to_tag,
        aliases,
        arr_layouts,
        anon_stamp_pool,
    );
    let targets = collect_boxed_targets(&TargetTables {
        ast,
        call_retargets,
        fn_table,
        fn_sigs,
        fn_sig_ids,
        arr_layouts,
    });
    let mut entries = HashMap::new();
    let mut rerouted = HashSet::new();
    if targets.is_empty() {
        return (entries, rerouted);
    }
    let heap_slots = targets.iter().any(|t| any_heap_slot(&t.user_tys));
    let ids = declare_coerce_intrinsics(module, fn_table, heap_slots);
    let proto_keys = crate::ssa_lower_checked_cast::plan::ProtoKeyCache::default();
    let tables = crate::ssa_lower_checked_cast::plan::PlanTables {
        ast,
        struct_layouts,
        arr_layouts,
        class_name_to_tag,
        aliases,
        anon_stamp_pool,
        proto_keys: &proto_keys,
    };
    let (twins, monos): (Vec<_>, Vec<_>) = targets.into_iter().partition(|t| {
        is_twin_name(&t.name) || crate::check_monomorph_any_widen::struct_escape::is_twin(&t.name)
    });
    let readers = argc_reads::ArgumentsReaders::new(ast);
    for t in twins.into_iter().chain(monos) {
        let body = module.funcs[t.body_fid.0 as usize].name.as_str();
        let slots = kins.slot_tests(&mut module.strings, &t, (&readers, widths, body));
        let ret_undef = widths.returns_undef_on_fallthrough(&t.name);
        let casts = build_cast::param_casts(&t, &tables, &mut module.strings);
        let twin_reroute =
            twin_reroute_of(ast, fn_table, &entries, &t, &slots, ids.invoke_recv_first);
        // a fn-typed slot is served by the twin alone
        if twin_reroute.is_none() && t.user_tys.iter().any(|ty| matches!(ty, Type::FnSig(_))) {
            continue;
        }
        note_scalar_entry(&t.name, &t.user_tys, twin_reroute.is_some());
        if twin_reroute.is_some() && receiver_reroutes(&t, &slots) {
            rerouted.insert(t.fid);
        }
        let pair = build_boxed_entry(
            module,
            fn_table,
            fn_sigs,
            fn_sig_ids,
            intr,
            ids.anyv_to_str,
            BoxedCoerceIntrinsics {
                ids,
                anyv_or_default: intr.anyv_or_default,
                slots: &slots,
                rest: t.rest,
                twin_reroute,
                fit: vec![None; t.user_tys.len()],
                casts,
            },
            &t.name,
            t.body_fid,
            &t.user_tys,
            t.ret_ty,
            t.has_argv,
            t.recv_slots,
            t.lead,
            t.lead_undef,
            t.feeds_env,
            t.hidden_argc,
            &t.dflt_lits,
            t.rest,
            t.rest_kind,
            ids.arr_any_to_typed,
            t.ret_arr_kind,
            ret_undef,
        );
        entries.insert(t.fid, pair);
    }
    (entries, rerouted)
}

/// Note for the boundary census an adapter with a scalar slot, and
/// whether a non-fitting call reaches an all-`any` twin.
fn note_scalar_entry(name: &str, user_tys: &[Type], twin: bool) {
    let scalar = |t: &Type| {
        matches!(
            t,
            Type::F64 | Type::I64 | Type::I32 | Type::Bool | Type::Str
        )
    };
    if crate::boundary_census::on() && user_tys.iter().any(scalar) {
        let kind = if twin {
            "scalar-slot/twin"
        } else {
            "scalar-slot/no-twin"
        };
        crate::boundary_census::note("BE", name, None, kind);
    }
}

mod admit;
mod argc_reads;
pub(crate) use admit::{
    factory_always_admitted, program_constructs_from_value, promise_heir_classes,
};

mod dflt_lit;
pub(crate) use dflt_lit::{DfltLit, FnDfltLits};

mod build;
mod build_cast;
mod build_reroute;
mod build_rest;
mod build_return;
mod fit_tag;
#[doc(hidden)]
pub use fit_tag::arg_slot_lossy;
mod kin;
pub(crate) use kin::{admit_generic_rows, ann_class, encode as encode_class_list};
mod probe;
use build::build_boxed_entry;
pub(crate) use build_reroute::twin_adapter_of;
use build_reroute::{TwinReroute, env_faced, fixed_argc_of, is_twin_name};
use fit_tag::{SlotTest, any_heap_slot, lossy_slot};
mod relay;
mod targets;
use targets::{TargetTables, collect_boxed_targets};
pub(crate) mod void_entry;
mod wide_argv;

/// Some user slot of `t` an argument may not cross as it is.
/// The twin a target's lossy or fixed-count calls are rerouted to, when
/// the twin and its adapter exist and the target has either.
fn twin_reroute_of(
    ast: &Ast,
    fn_table: &crate::ssa::FnTable,
    entries: &HashMap<FuncId, (FuncId, ssa::SigId)>,
    t: &targets::BoxedEntryTarget,
    slots: &[SlotTest],
    invoke: crate::ssa::Kernel,
) -> Option<TwinReroute> {
    let argc_fixed = fixed_argc_of(ast, &t.name);
    let (adapter, sig) = twin_adapter_of(ast, fn_table, entries, &t.name)
        .filter(|_| argc_fixed.is_some() || any_lossy(t, slots))?;
    Some(TwinReroute {
        adapter,
        sig,
        invoke,
        same_face: env_faced(&t.name),
        argc_fixed,
    })
}

/// Whether the cell of the lifted body `name` is stamped
/// `FLAG_CLOSURE_ANY_RECEIVER`, so the struct-accessor chain runs it
/// whatever the receiver: its body is this-free, or it is twinned and
/// its adapter hands a receiver of another layout to the twin
/// (`rerouted`). A twinned body whose adapter does not stays unmarked
/// and keeps refusing a receiver that does not fit.
pub(crate) fn runs_any_receiver(
    ast: &Ast,
    fn_table: &crate::ssa::FnTable,
    (entries, rerouted): (&HashMap<FuncId, (FuncId, ssa::SigId)>, &HashSet<FuncId>),
    name: &str,
) -> bool {
    if ast.objlit_thisfree_fns.contains(name) {
        return true;
    }
    let twinned = ast.objlit_twinned_fns.contains(name)
        && fn_table.get(name).is_some_and(|f| rerouted.contains(f));
    debug_assert!(
        !twinned || entries.contains_key(&fn_table[name]),
        "`{name}` reroutes its receiver without a boxed entry"
    );
    twinned
}

/// Whether a rerouting adapter of `t` hands the twin every receiver
/// that does not bind to `__this` (user slot 0 of a recv-first body):
/// that slot is tested (`build_reroute::emit_twin_reroute` probes each
/// lossy slot), or every call goes to the twin (`SlotTest::never`).
fn receiver_reroutes(t: &targets::BoxedEntryTarget, slots: &[SlotTest]) -> bool {
    t.recv_slots > 0
        && !t.user_tys.is_empty()
        && (slots.iter().any(|s| s.never)
            || lossy_slot(
                t.user_tys[0],
                t.dflt_lits.first().and_then(|d| d.as_ref()),
                slots[0],
                t.rest && t.user_tys.len() == 1,
            ))
}

fn any_lossy(t: &targets::BoxedEntryTarget, slots: &[SlotTest]) -> bool {
    t.user_tys.iter().enumerate().any(|(i, ty)| {
        lossy_slot(
            *ty,
            t.dflt_lits.get(i).and_then(|d| d.as_ref()),
            slots[i],
            t.rest && i + 1 == t.user_tys.len(),
        )
    })
}
