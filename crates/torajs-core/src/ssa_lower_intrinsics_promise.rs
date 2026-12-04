//! Pass 0 `declare_intrinsic` group: queueMicrotask + Promise core +
//! fetch_sync.
//!
//! chunk 128 continuation of the Pass 0 multi-sub-sibling split
//! (chunks 110-127). 20 declarations covering the contiguous source
//! block from queueMicrotask through Promise.allSettled. Just before
//! `Object.is_f64` (separate runtime helper, stays inline).
//!
//! Subgroups (source order):
//! - **queueMicrotask** (P10.1-A1 + A1.1): closure path (cb is a
//!   Type::Closure with env+8 = fn_addr, runtime rc-inc's env +
//!   drops via `__torajs_value_drop_heap` after invoke) + simple-fn
//!   path (cb is Type::FnSig `void ()`, raw fn ptr no env). Selection
//!   at the call site by cb's static type, mirrors
//!   `promise_then_{simple,closure}` dispatch.
//! - **Promise statics** (T-15.g.1 + T-15.g.4 + T-19.f):
//!   `Promise.resolve` / `.reject` for i64-shaped values (caller
//!   packs heap ptrs / bools / f64-bitcasts), heap-value variants
//!   (`*_heap` — Promise takes ownership of one rc on inner heap
//!   value; drop dec's via `value_drop_heap`), thenable absorption
//!   (`Promise.resolve(p)` where p is itself a Promise mirrors p's
//!   (state, value) tuple inc'ing the inner's resolved-value rc).
//! - **Lifecycle**: `promise_drop`, and `promise_get_value_as`, which
//!   reads a settled cell's value word in the form the awaiting lane
//!   asks for (an await suspends its frame until the cell settles).
//! - **`.then(cb)`** simple (T-15.g.3, i64→i64 MVP, cb is generic Ptr
//!   FnSig at SSA / opaque ptr at C boundary) + closure (T-15.g.5,
//!   cb is env block pointer, runtime loads fn_addr from env+8 +
//!   calls `(env, value) -> i64`; distinct dispatcher signatures
//!   `(void*, int64_t) -> int64_t` vs `(int64_t) -> int64_t`).
//! - **`.catch(cb)`** simple (T-19.k, invokes cb only on REJECTED;
//!   FULFILLED passes through) + closure (T-19.n).
//! - **`.finally(cb)`** simple + closure (T-19.k + T-19.n; cb is
//!   `() -> void` no value in/out, source state + value propagate
//!   unchanged after cb runs).
//! - **fetch_sync** (T-21 v0.6, intermixed in source order between
//!   `.finally` simple + `.catch` closure): the injected `fetch` sends
//!   one request through the host's HTTP client and gets the Promise
//!   of the response string its `Response` is built from, rejected
//!   with a TypeError when no response came back.
//! - **Combinators** (T-17): `Promise.all` sync fast path (T-17.a —
//!   Array<Promise> → Promise<Array<T>>; caller responsible for
//!   input all-fulfilled at call time, full fan-in post-T-15.g.6),
//!   `Promise.race` (T-17.b — first settled mirror, all-pending →
//!   rejected), `Promise.any` (T-17.d — first fulfilled wins,
//!   all-rejected → MVP uses last seen reason vs spec
//!   AggregateError), `Promise.allSettled<number>` (T-17.c —
//!   Promise<Array<{status: string, value: number}>>).

use crate::ssa::Kernel;
use crate::ssa::{Module, Type};
use crate::ssa_lower::declare_intrinsic;

pub(crate) struct PromiseIds {
    pub microtask_enqueue_closure: Kernel,
    pub microtask_enqueue_simple: Kernel,
    pub promise_alloc_fulfilled: Kernel,
    pub promise_alloc_rejected: Kernel,
    pub promise_resolve_thenable: Kernel,
    pub promise_alloc_fulfilled_heap: Kernel,
    pub promise_alloc_rejected_heap: Kernel,
    /// §27.2.4.7 PromiseResolve(%Promise%, x) through the any lane
    /// (torajs-anyvalue `promise_thenable`): a %Promise% cell passes
    /// through, a user thenable answers a pending cell the
    /// §27.2.1.3.2 job settles, an abrupt `then` read a rejected one,
    /// anything else the fulfilled_heap + REPR_ANY pair.
    pub promise_resolve_any: Kernel,
    /// An async function's settle of its own result promise: a native
    /// promise is adopted by a fresh cell through the §27.2.1.3.2 job
    /// instead of being answered itself.
    pub promise_resolve_fresh: Kernel,
    /// §27.2.4 static-slot patch consult pair (rotation 448) — the
    /// call-site gate over the ctor cell's expando dict, and the
    /// typed lane's Any→Promise return contract on a patched call.
    pub promise_ctor_patched: Kernel,
    pub promise_patched_result: Kernel,
    pub promise_stamp_repr: Kernel,
    pub promise_drop: Kernel,
    pub promise_get_value_as: Kernel,
    pub promise_then_simple: Kernel,
    pub promise_then_passthrough: Kernel,
    /// Rotation 654 — §7.3.22 SpeciesConstructor(O, %Promise%) for the
    /// injected `finally` helper (undefined = default, owned answer).
    pub promise_species_ctor: Kernel,
    pub promise_then2: Kernel,
    pub promise_then_closure: Kernel,
    pub promise_catch_simple: Kernel,
    pub promise_finally: Kernel,
    pub fetch_sync: Kernel,
    pub promise_catch_closure: Kernel,
    pub promise_finally_closure: Kernel,
    pub promise_all_sync: Kernel,
    pub promise_with_resolvers: Kernel,
    pub promise_race_sync: Kernel,
    pub promise_any_sync: Kernel,
    pub promise_allsettled_sync: Kernel,
    /// RFC 20260730 knife A — combinators over a statically
    /// non-iterable (any-boxed) argument; §27.2.4 GetIterator
    /// failure answers a rejected promise at runtime.
    pub promise_all_dyn: Kernel,
    pub promise_race_dyn: Kernel,
    pub promise_any_dyn: Kernel,
    pub promise_allsettled_dyn: Kernel,
    /// await-dictionary — keyed combinators over an OBJECT argument;
    /// fulfill with a null-prototype object keyed like the input.
    pub promise_all_keyed_dyn: Kernel,
    pub promise_allsettled_keyed_dyn: Kernel,
}

// CARVE-OUT: dispatch table — back-to-back `declare_intrinsic` calls
// filling the PromiseIds struct literal (same family as the
// `intrinsics_map_set` / `intrinsics_print_freeze` declare tables;
// registered as a carve-out candidate in rotation 255's audit, stamp
// applied on first touch per the ledger's instruction).
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) -> PromiseIds {
    // knife 3 — then/catch entries carry the callback-return repr
    // (RFC 20260720-anylane-promise-methods). `finally` joined them
    // in rotation 301: §27.2.5.3 declares `onFinally` as `() => any`
    // and WAITS on a thenable it returns, so the kernel has to know
    // whether the return register holds anything and what form.
    let p_ptr_repr = &[Type::Promise, Type::Ptr, Type::I64][..];
    let ptr1 = &[Type::Ptr][..];
    // Two trailing words the call site alone can supply, since SSA's
    // `Type::Promise` erases the inner T: for `all` the element form its
    // result array must hold and the whole-program proofs that let its
    // kernel skip the own-`then` probe and the patch consult; for
    // `allSettled` the class tags its records carry AND the form their
    // value slot holds.
    let ptr_repr2 = &[Type::Ptr, Type::I64, Type::I64][..];
    let i641 = &[Type::I64][..];
    PromiseIds {
        microtask_enqueue_closure: declare_intrinsic(
            module,
            fn_table,
            "__torajs_queue_microtask_closure",
            ptr1,
            Type::Void,
        ),
        microtask_enqueue_simple: declare_intrinsic(
            module,
            fn_table,
            "__torajs_queue_microtask_simple",
            ptr1,
            Type::Void,
        ),
        promise_alloc_fulfilled: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_alloc_fulfilled",
            i641,
            Type::Promise,
        ),
        promise_alloc_rejected: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_alloc_rejected",
            i641,
            Type::Promise,
        ),
        promise_stamp_repr: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_stamp_repr",
            &[Type::Promise, Type::I64][..],
            Type::Void,
        ),
        promise_resolve_thenable: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_resolve_thenable",
            &[Type::Promise],
            Type::Promise,
        ),
        promise_alloc_fulfilled_heap: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_alloc_fulfilled_heap",
            i641,
            Type::Promise,
        ),
        promise_alloc_rejected_heap: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_alloc_rejected_heap",
            i641,
            Type::Promise,
        ),
        promise_resolve_any: declare_intrinsic(
            module,
            fn_table,
            "__torajs_anyv_promise_resolve",
            i641,
            Type::Promise,
        ),
        promise_resolve_fresh: declare_intrinsic(
            module,
            fn_table,
            "__torajs_anyv_promise_resolve_fresh",
            i641,
            Type::Promise,
        ),
        promise_ctor_patched: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_ctor_patched",
            i641,
            Type::I64,
        ),
        promise_patched_result: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_patched_result",
            &[Type::Any, Type::I64],
            Type::Promise,
        ),
        promise_drop: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_drop",
            &[Type::Promise],
            Type::Void,
        ),
        // the settled cell's value word, told which typed lane the
        // awaiting site will cast into so a cell settled from an `any`
        // gets unboxed instead of reinterpreted
        promise_get_value_as: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_get_value_as",
            &[Type::Promise, Type::I64],
            Type::I64,
        ),
        promise_then_simple: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_then_simple",
            p_ptr_repr,
            Type::Promise,
        ),
        promise_then_passthrough: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_then_passthrough",
            &[Type::Promise],
            Type::Promise,
        ),
        promise_species_ctor: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_species_ctor",
            &[Type::Any],
            Type::Any,
        ),
        promise_then2: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_then2",
            &[Type::Promise, Type::Ptr, Type::I64, Type::Ptr, Type::I64][..],
            Type::Promise,
        ),
        promise_then_closure: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_then_closure",
            p_ptr_repr,
            Type::Promise,
        ),
        promise_catch_simple: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_catch_simple",
            p_ptr_repr,
            Type::Promise,
        ),
        promise_finally: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_finally",
            p_ptr_repr,
            Type::Promise,
        ),
        fetch_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_fetch_sync",
            &[Type::Str, Type::Str, Type::Str, Type::Str, Type::F64],
            Type::Promise,
        ),
        promise_catch_closure: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_catch_closure",
            p_ptr_repr,
            Type::Promise,
        ),
        promise_finally_closure: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_finally_closure",
            p_ptr_repr,
            Type::Promise,
        ),
        promise_all_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_all_sync",
            ptr_repr2,
            Type::Promise,
        ),
        promise_race_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_race_sync",
            ptr1,
            Type::Promise,
        ),
        promise_any_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_any_sync",
            ptr1,
            Type::Promise,
        ),
        promise_allsettled_sync: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_allsettled_sync",
            ptr_repr2,
            Type::Promise,
        ),
        promise_all_dyn: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_all_dyn",
            &[Type::Any],
            Type::Promise,
        ),
        promise_race_dyn: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_race_dyn",
            &[Type::Any],
            Type::Promise,
        ),
        promise_any_dyn: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_any_dyn",
            &[Type::Any],
            Type::Promise,
        ),
        promise_allsettled_dyn: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_allsettled_dyn",
            &[Type::Any],
            Type::Promise,
        ),
        promise_all_keyed_dyn: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_all_keyed_dyn",
            &[Type::Any],
            Type::Promise,
        ),
        promise_allsettled_keyed_dyn: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_allsettled_keyed_dyn",
            &[Type::Any],
            Type::Promise,
        ),
        promise_with_resolvers: declare_intrinsic(
            module,
            fn_table,
            "__torajs_promise_with_resolvers",
            &[],
            Type::Any,
        ),
    }
}
