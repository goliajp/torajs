//! `%GeneratorFunction%` / `%AsyncGeneratorFunction%` intrinsic
//! reflection cells (RFC 20260713-generator-fn-value-substrate
//! blade 5 cut 4).
//!
//! Per ES §27.3 / §27.4, every generator function's [[Prototype]] is
//! `%GeneratorFunction.prototype%` (an ordinary object, NOT a
//! function), whose `constructor` is the `%GeneratorFunction%`
//! intrinsic and whose `prototype` is `%GeneratorPrototype%` — the
//! shared [[Prototype]] of every per-generator `.prototype` object.
//! Async generators mirror the trio under §27.4.
//!
//! tr mints each kind's trio lazily as immortal singletons (the same
//! shape as `builtin_proto.rs`), wired with the spec attribute flags
//! via the DefineOwnProperty kernel:
//!
//! - fn_proto.constructor → ctor            {W:0, E:0, C:1} §27.3.3.1
//! - fn_proto.prototype   → gen_proto       {W:0, E:0, C:1} §27.3.3.2
//! - fn_proto[@@toStringTag] → "GeneratorFunction" {W:0, E:0, C:1} §27.3.3.3
//! - fn_proto.[[Prototype]] → Function.prototype (internal
//!   PROTO_SLOT_KEY entry)
//! - ctor: the `%GeneratorFunction%` function (`fnkind_ctor`)
//! - gen_proto.constructor → fn_proto       {W:0, E:0, C:1} §27.5.1.1
//!
//! Every entry is reached through the `__torajs_genfn_proto` /
//! `__torajs_genfn_ctor` link seams (torajs-dispatch) or the chain
//! write a generator's own prototype makes; `tr build` stubs both
//! seams in a program none of whose functions mints a generator
//! closure, and the trio leaves the product with them.

//! Capacity invariant: every dynobj minted or written here stays at
//! ≤ 7 entries (gen_proto: constructor + next/return/throw +
//! @@toStringTag, then the parent link for kind 0 or @@asyncDispose +
//! @@asyncIterator for kind 1; fn_proto: constructor + prototype +
//! @@toStringTag + parent link), within DYNOBJ_INITIAL_CAP's 7-entry
//! dense capacity — no insert below ever relocates a cell, so the raw
//! pointers held in `CELLS` (and the circular cross-links) stay valid
//! without the obj_slot writeback dance.

use core::ffi::c_void;

use crate::fnkind_ctor::{
    ANY_HEAP, ATTRS_WEC_001, FLAG_CONFIGURABLE, PRESENT_ALL_VALUE, define_heap,
};
use crate::reflect::{PROTO_SLOT_ATTRS, PROTO_SLOT_KEY, alloc_str_key, is_cell_imm};

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_str_drop(s: *mut u8);
    fn __torajs_dynobj_alloc() -> *mut c_void;
    fn __torajs_dynobj_define_plain(
        obj_slot: *mut *mut c_void,
        key: *const u8,
        tag: u64,
        value: u64,
        flags_byte: u64,
    );
    fn __torajs_get_builtin_prototype(tag: i64) -> *mut c_void;
    /// torajs-anyvalue — the interned `%GeneratorPrototype%` step
    /// method cell (`which`: 0 next / 1 return / 2 throw), a
    /// reflection-surface function (RFC 20260721 刀 2).
    fn __torajs_gen_step_method_cell(kind: i64, which: i64) -> *mut u8;
    /// torajs-anyvalue — hand the shared step-method prototype over
    /// so the async call face can recognise its own instances by
    /// walking a receiver's chain to this object (§27.6.1.2 step 3).
    fn __torajs_gen_proto_register(kind: i64, proto: *mut c_void);
    /// torajs-anyvalue — the interned `[Symbol.asyncDispose]` cell
    /// the kind-1 prototype carries (§27.1.6.1 semantics; RFC
    /// 20260809 B6 async leg).
    fn __torajs_gen_asyncdispose_cell() -> *mut u8;
    /// torajs-anyvalue — the interned `[Symbol.asyncIterator]` cell
    /// (§27.1.3.1 return-this) the kind-1 prototype carries, since tr
    /// has no %AsyncIteratorPrototype% for it to inherit from.
    fn __torajs_gen_asynciterator_cell() -> *mut u8;
    /// torajs-str — the idx-th well-known symbol singleton (owned
    /// +1; immortal, ledger-free). 0 = asyncDispose (alphabetical).
    fn __torajs_symbol_well_known(idx: i64) -> *mut c_void;
}

/// {writable:true, enumerable:false, configurable:true} — the
/// §27.5.1 step-method attribute set.
const ATTRS_WEC_101: u64 = PRESENT_ALL_VALUE | FLAG_CONFIGURABLE | 1;

/// Builtin-proto singleton tag for %Iterator.prototype%
/// (RFC 20260730-iterator-global 刀 1).
const ITERATOR_PROTO_TAG: i64 = 15;

/// Per-kind trio: [fn_proto, ctor, gen_proto]. kind 0 = generator,
/// kind 1 = async generator. Pointer addresses stored as usize so
/// the statics stay Sync (multi-thread-ready shape); slot 0 doubles
/// as the installed flag, and the mint itself is serialized behind
/// GENFN_LOCK so the trio installs atomically (mirrors fnprops'
/// lock-gated table rather than builtin_proto's single-slot CAS —
/// three cross-linked slots can't CAS-install independently).
#[allow(clippy::declare_interior_mutable_const)]
const CELL_INIT: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);
static CELLS: [[core::sync::atomic::AtomicUsize; 3]; 2] = [[CELL_INIT; 3], [CELL_INIT; 3]];
static GENFN_LOCK: torajs_mutex::Mutex<()> = torajs_mutex::Mutex::new(());

/// A symbol-keyed method entry {W:1, E:0, C:1} holding `cell`.
unsafe fn define_symbol_method(obj: *mut c_void, wk_idx: i64, cell: *mut c_void) {
    let sym = unsafe { __torajs_symbol_well_known(wk_idx) };
    if sym.is_null() || cell.is_null() {
        return;
    }
    unsafe { __torajs_rc_inc(cell) };
    let mut slot = obj;
    unsafe {
        __torajs_dynobj_define_plain(
            &mut slot,
            sym as *const u8,
            ANY_HEAP,
            cell as u64,
            ATTRS_WEC_101,
        )
    };
}

unsafe fn mint_kind(kind: usize) {
    let fn_proto = unsafe { __torajs_dynobj_alloc() };
    let gen_proto = unsafe { __torajs_dynobj_alloc() };
    let (fn_name, gen_tag): (&[u8], &[u8]) = if kind == 0 {
        (b"GeneratorFunction", b"Generator")
    } else {
        (b"AsyncGeneratorFunction", b"AsyncGenerator")
    };
    let ctor = unsafe { crate::fnkind_ctor::mint_ctor(fn_name, fn_proto) };

    // fn_proto: constructor / prototype / @@toStringTag / __proto__.
    unsafe { define_heap(fn_proto, b"constructor", ctor, ATTRS_WEC_001) };
    unsafe { define_heap(fn_proto, b"prototype", gen_proto, ATTRS_WEC_001) };
    unsafe { crate::fnkind_ctor::define_to_string_tag(fn_proto, fn_name) };
    unsafe { crate::fnkind_ctor::define_function_proto_parent(fn_proto) };

    // gen_proto: constructor back-link (§27.5.1.1 / §27.6.1.1).
    unsafe { define_heap(gen_proto, b"constructor", fn_proto, ATTRS_WEC_001) };
    // §27.1.2 — %GeneratorPrototype%.[[Prototype]] is
    // %Iterator.prototype% (sync kind only; the async trio's parent
    // is %AsyncIteratorPrototype%, which tr does not have — that
    // link stays absent, recorded boundary). RFC
    // 20260730-iterator-global 刀 1.
    if kind == 0 {
        let iter_proto = unsafe { __torajs_get_builtin_prototype(ITERATOR_PROTO_TAG) };
        unsafe { crate::fnkind_ctor::define_parent(gen_proto, iter_proto) };
    }
    // §27.1.6.1 — the async family's [@@asyncDispose]. Spec hangs it
    // on %AsyncIteratorPrototype%, which tr does not have (recorded
    // boundary above); the kind-1 shared prototype is the chain root
    // every async-generator instance walks, so the face lives here.
    // §27.1.3.1 — its [@@asyncIterator] returns this (the sync kind
    // inherits @@iterator from %Iterator.prototype%, wired above).
    // Well-known indices 0 / 1 = asyncDispose / asyncIterator
    // (alphabetical).
    if kind == 1 {
        let cell = unsafe { __torajs_gen_asyncdispose_cell() } as *mut c_void;
        unsafe { define_symbol_method(gen_proto, 0, cell) };
        let cell = unsafe { __torajs_gen_asynciterator_cell() } as *mut c_void;
        unsafe { define_symbol_method(gen_proto, 1, cell) };
    }
    // §27.5.1.5 / §27.6.1.5 — gen_proto[@@toStringTag] = "Generator" /
    // "AsyncGenerator", a real own entry so both the badge's step-15
    // [[Get]] and getOwnPropertyDescriptor agree (proto_tostringtag_install
    // posture). An instance inherits it through the chain, so
    // `Object.prototype.toString.call(g())` answers "[object Generator]".
    unsafe { crate::fnkind_ctor::define_to_string_tag(gen_proto, gen_tag) };
    // gen_proto: next / return / throw step methods (§27.5.1.2-4 /
    // §27.6.1.2-4, {W:1, E:0, C:1}) — interned reflection cells
    // (RFC 20260721 刀 2; the call face records a loud reject, live
    // stepping rides the generator instance's class methods).
    // Register BEFORE minting the cells: the async face reads this
    // slot on every detached call, and the first such call can only
    // happen once `gen_proto` is reachable from user code.
    unsafe { __torajs_gen_proto_register(kind as i64, gen_proto) };
    for (which, name) in [(0i64, b"next" as &[u8]), (1, b"return"), (2, b"throw")] {
        let cell = unsafe { __torajs_gen_step_method_cell(kind as i64, which) };
        unsafe { define_heap(gen_proto, name, cell as *mut c_void, ATTRS_WEC_101) };
    }

    use core::sync::atomic::Ordering;
    CELLS[kind][1].store(ctor as usize, Ordering::Release);
    CELLS[kind][2].store(gen_proto as usize, Ordering::Release);
    CELLS[kind][0].store(fn_proto as usize, Ordering::Release);
}

#[inline]
unsafe fn cell(kind: i64, idx: usize) -> u64 {
    use core::sync::atomic::Ordering;
    let k = if kind == 1 { 1usize } else { 0usize };
    {
        let _g = GENFN_LOCK.lock();
        if CELLS[k][0].load(Ordering::Acquire) == 0 {
            unsafe { mint_kind(k) };
        }
    }
    let p = CELLS[k][idx].load(Ordering::Acquire) as *mut c_void;
    unsafe { __torajs_rc_inc(p) };
    // a heap pointer IS its cell-encoded AnyValue
    p as u64
}

/// `%GeneratorFunction.prototype%` (kind 0) /
/// `%AsyncGeneratorFunction.prototype%` (kind 1) as an owned
/// AnyValue — what `Object.getPrototypeOf(<generator fn>)` answers.
/// The default body of the `__torajs_genfn_proto` link seam.
///
/// # Safety
/// No preconditions: any `kind` other than 1 selects the generator
/// family, and the cells are minted on first use. Unsafe for the
/// uniform extern signature of the runtime surface.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_genfn_proto_impl(kind: i64) -> u64 {
    unsafe { cell(kind, 0) }
}

/// `%GeneratorFunction%` (kind 0) / `%AsyncGeneratorFunction%`
/// (kind 1) as an owned value — what a generator function's
/// `constructor` answers (immortal, so the +1 is moot). The default
/// body of the `__torajs_genfn_ctor` link seam.
///
/// # Safety
/// No preconditions (see [`__torajs_genfn_proto_impl`]).
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_genfn_ctor_impl(kind: i64) -> u64 {
    unsafe { cell(kind, 1) }
}

/// Chain a per-generator `__proto___Gen%<name>` object (passed as
/// the AnyValue its module-scope binding holds) to the shared
/// `%GeneratorPrototype%` of `kind`: writes the internal
/// [`PROTO_SLOT_KEY`] entry the `get_proto_of_any` dynobj arm reads.
/// Non-cell / null input is a no-op (misordered toolchain
/// resilience, mirrors classmeta).
///
/// # Safety
/// `proto_anyv`, when its bits are cell-shaped, is a live dynobj cell.
/// The define goes through a local copy of the pointer, so a bag that
/// grows into a fresh block is not written back to the caller's
/// binding.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_genfn_chain(proto_anyv: u64, kind: i64) -> u64 {
    if !is_cell_imm(proto_anyv) {
        return 0;
    }
    let obj = proto_anyv as *mut c_void;
    let gen_proto_anyv = unsafe { cell(kind, 2) };
    let mut slot = obj;
    let k = unsafe { alloc_str_key(PROTO_SLOT_KEY) };
    unsafe {
        __torajs_dynobj_define_plain(&mut slot, k, ANY_HEAP, gen_proto_anyv, PROTO_SLOT_ATTRS)
    };
    unsafe { crate::reflect::mark_proto_link(slot) };
    unsafe { __torajs_str_drop(k) };
    0
}
