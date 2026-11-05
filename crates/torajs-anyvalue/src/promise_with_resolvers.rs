//! `Promise.withResolvers()` kernel (§27.2.4.8, ES2024) — mints a
//! pending promise plus its two settle functions and answers the
//! spec result object `{ promise, resolve, reject }` as a boxed
//! dynobj.
//!
//! The resolve / reject values are per-instance rc-managed closure
//! cells (the [`crate::method_bind`] owned-cell shape, one capture):
//!
//! ```text
//!   offset  0 — universal header (rc=1, Tag::Closure, flags=0)
//!   offset  8 — fn_addr = the throwing native entry (method_value)
//!   offset 16 — drop_fn = [`resolver_drop`]
//!   offset 24 — props — pre-seeded with the §20.2.3 own `name` ""
//!               / `length` 1 reflection entries (W0/E0/C1, the
//!               %GeneratorPrototype% step-method precedent in
//!               [`crate::closure_proto`])
//!   offset 32 — boxed_entry = resolve / reject settle entry
//!   offset 40 — trace_fn = [`resolver_trace`] (the held promise is
//!               a cycle-collector child)
//!   offset 48 — promise cell (held +1)
//!   offset 56 — the pair's [`ResolvingRecord`] (shared with the twin)
//! ```
//!
//! Settle semantics: first settle wins — an already-settled promise
//! makes the call a silent no-op (no stake taken). The stored value
//! is the caller's argv[0] AnyValue verbatim under `REPR_ANY` /
//! `value_is_heap=1` (the cell is pre-stamped at mint so the
//! any-lane `.then` bridge accepts attaches before settlement).
//!
//! `[[AlreadyResolved]]` (§27.2.1.3 CreateResolvingFunctions — one
//! shared record between the resolve & reject functions) is a
//! [`ResolvingRecord`] the pair shares, pointed at from each cell
//! (offset 48 → the promise, 56 → the record). It is per PAIR, not per
//! promise: the thenable job (`promise_thenable`) creates a fresh pair
//! over a promise whose first pair already fired, and that pair must
//! be live while the first stays dead. The promise `state` alone can't
//! carry it either way: resolving with a Promise ADOPTS its state and
//! leaves the withResolvers promise PENDING until the inner settles,
//! so a second `resolve` / `reject` racing that window must still
//! no-op.
//!
//! Adoption (§27.2.1.3.2 PromiseResolveFunctions step 8-13): resolving
//! with a native Promise attaches a forwarding reaction on it — the
//! withResolvers promise settles when the inner does (immediately as a
//! microtask when the inner is already settled, or on the inner's
//! later settlement). Mirrors the any-lane bridge's empty-handler
//! `forward_settle`. A user thenable (an object with a callable `then`
//! that is not a native Promise) takes the NewPromiseResolveThenableJob
//! road in `promise_thenable` (RFC 20260913-thenable-adoption).

use core::ffi::c_void;

use torajs_rc::Tag;

use crate::nanbox::{VALUE_UNDEFINED, as_void_ptr, is_cell};
use crate::nanbox_encode::__torajs_anyv_box_pointer;

// ---- torajs-promise layout mirror (lockstep layout.rs) ----
pub(crate) const P_STATE_OFF: usize = 8;
pub(crate) const P_IS_HEAP_OFF: usize = 9;
pub(crate) const P_REPR_OFF: usize = 11;
const P_VALUE_OFF: usize = 16;
pub(crate) const STATE_PENDING: u8 = torajs_abi::promise::STATE_PENDING;
const STATE_REJECTED: u8 = torajs_abi::promise::STATE_REJECTED;
pub(crate) const REPR_ANY: u8 = torajs_abi::promise::REPR_ANY;
/// Universal heap header `type_tag` for a Promise cell (torajs-promise
/// `layout.rs::TAG_PROMISE`).
const TAG_PROMISE: u16 = torajs_abi::promise::TAG_PROMISE;

// ---- closure cell layout (ssa_lower closure-env mirror) ----
const CLOSURE_FN_ADDR_OFF: usize = torajs_abi::closure::FN_ADDR_OFF;
const CLOSURE_DROP_FN_OFF: usize = torajs_abi::closure::DROP_FN_OFF;
const CLOSURE_PROPS_OFF: usize = torajs_abi::closure::PROPS_OFF;
const CLOSURE_BOXED_ENTRY_OFF: usize = torajs_abi::closure::BOXED_ENTRY_OFF;
const CLOSURE_TRACE_FN_OFF: usize = torajs_abi::closure::TRACE_FN_OFF;
const RESOLVER_PROMISE_OFF: usize = torajs_abi::closure::CAPTURES_OFF;
const RESOLVER_RECORD_OFF: usize = torajs_abi::closure::CAPTURES_OFF + 8;
const CELL_SIZE: usize = torajs_abi::closure::CAPTURES_OFF + 16;

/// §27.2.1.3 CreateResolvingFunctions — the `[[AlreadyResolved]]`
/// record one resolve / reject pair shares (module doc). Freed by the
/// last of the two cells to drop.
#[repr(C)]
pub(crate) struct ResolvingRecord {
    pub(crate) resolved: u8,
    owners: u8,
}

/// One CreateResolvingFunctions result: both cells owned, each holding
/// its own +1 on the promise, plus the record they share (borrowed —
/// it lives exactly as long as the cells).
pub(crate) struct ResolvingPair {
    pub(crate) resolve: *mut u8,
    pub(crate) reject: *mut u8,
    pub(crate) record: *mut ResolvingRecord,
}

/// §27.2.1.3 — mint a resolving pair over `p`. Takes the two promise
/// stakes itself.
///
/// # Safety
/// `p` is a live promise cell.
pub(crate) unsafe fn mint_resolving_pair(p: *mut c_void) -> ResolvingPair {
    unsafe {
        let record = Box::into_raw(Box::new(ResolvingRecord {
            resolved: 0,
            owners: 2,
        }));
        torajs_rc::__torajs_rc_inc(p);
        let resolve = mint_resolver(p, record, resolver_resolve_entry);
        torajs_rc::__torajs_rc_inc(p);
        let reject = mint_resolver(p, record, resolver_reject_entry);
        ResolvingPair {
            resolve,
            reject,
            record,
        }
    }
}

/// dynobj bucket tags (torajs-dynobj `layout.rs` mirror).
const ANY_HEAP: u64 = torajs_abi::AnySlotTag::Heap as u64;
const ANY_I64: u64 = torajs_abi::AnySlotTag::I64 as u64;

/// Reflection entry flags — value present + all three present,
/// writable false / enumerable false / configurable true (mirror of
/// `closure_proto::REFLECT_ENTRY_FLAGS`; §20.2.3 fn name/length).
const REFLECT_ENTRY_FLAGS: u64 = (1 << 6) | (1 << 5) | (1 << 4) | (1 << 3) | (1 << 2);

unsafe extern "C" {
    fn __torajs_promise_alloc_pending() -> *mut c_void;
    fn __torajs_promise_resolve(p: *mut c_void, value: i64);
    fn __torajs_promise_reject(p: *mut c_void, reason: i64);
    /// Append a native reaction to a source promise's chain — fires
    /// immediately (microtask) when the source is already settled,
    /// else on its later settlement (torajs-promise `state.rs`). Used
    /// by the adoption forward.
    fn __torajs_promise_attach_then(
        source_p: *mut c_void,
        invoke: Option<unsafe extern "C" fn(i64)>,
        arg: i64,
    );
    fn __torajs_microtask_enqueue(fn_: Option<unsafe extern "C" fn(i64)>, arg: i64);
    fn __torajs_dynobj_alloc() -> *mut c_void;
    fn __torajs_dynobj_set(obj_slot: *mut *mut c_void, key: *mut c_void, tag: u64, value: u64);
    fn __torajs_dynobj_define_plain(
        obj_slot: *mut *mut c_void,
        key: *mut c_void,
        tag: u64,
        value: u64,
        flags_byte: u64,
    );
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_drop(s: *mut c_void);
    fn __torajs_value_drop_heap(p: *mut c_void);
    /// torajs-cycle — scrub a normal-dropping cell from the cycle
    /// root buffer (no-op when never buffered).
    fn __torajs_cycle_unbuffer(p: *mut c_void);
}

/// `Promise.withResolvers()` — the ssa_lower `Promise.<static>` arm
/// calls this 0-arg kernel; the return is the boxed result dynobj
/// (owned, transfers to the caller).
///
/// # Safety
/// FFI face; allocates and wires fresh cells only.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_promise_with_resolvers() -> u64 {
    unsafe {
        let p = __torajs_promise_alloc_pending();
        // Pre-stamp the any-lane value form — attaches arrive before
        // settlement and the bridge's attach-time gate must see a
        // known repr (the method_call_promise stamp_result pattern).
        p.cast::<u8>().add(P_REPR_OFF).write(REPR_ANY);
        p.cast::<u8>().add(P_IS_HEAP_OFF).write(1);
        // Each resolver holds its own +1 on the promise; the alloc's
        // original ref transfers into the result object's `promise`
        // slot below.
        let pair = mint_resolving_pair(p);

        let mut obj = __torajs_dynobj_alloc();
        set_field(&mut obj, b"promise", p as u64);
        set_field(&mut obj, b"resolve", pair.resolve as u64);
        set_field(&mut obj, b"reject", pair.reject as u64);
        __torajs_anyv_box_pointer(obj)
    }
}

/// Ordinary W1/E1/C1 data entry on the result object — the value is
/// a fresh heap cell whose ref TRANSFERS into the bucket; the key is
/// borrowed (the store incs its own on insert).
pub(crate) unsafe fn set_field(obj_slot: *mut *mut c_void, name: &[u8], value: u64) {
    unsafe {
        let key = __torajs_str_alloc(name.as_ptr(), name.len() as i64);
        __torajs_dynobj_set(obj_slot, key as *mut c_void, ANY_HEAP, value);
        __torajs_str_drop(key as *mut c_void);
    }
}

/// One settle-function cell — owned, carries the promise at the
/// capture slot and the pair's record behind it, props pre-seeded
/// with the spec reflection entries (`name` "" / `length` 1).
unsafe fn mint_resolver(
    p: *mut c_void,
    record: *mut ResolvingRecord,
    entry: unsafe extern "C" fn(*mut c_void, *const u64, i64) -> u64,
) -> *mut u8 {
    unsafe {
        let layout = core::alloc::Layout::from_size_align(CELL_SIZE, 8).unwrap();
        let cell = std::alloc::alloc_zeroed(layout);
        *(cell as *mut u32) = 1;
        *(cell.add(4) as *mut u16) = Tag::Closure as u16;
        *(cell.add(6) as *mut u16) = 0;
        *(cell.add(CLOSURE_FN_ADDR_OFF) as *mut u64) =
            crate::method_value::native_entry as *const () as u64;
        *(cell.add(CLOSURE_DROP_FN_OFF) as *mut u64) = resolver_drop as *const () as u64;
        *(cell.add(CLOSURE_BOXED_ENTRY_OFF) as *mut u64) = entry as *const () as u64;
        *(cell.add(CLOSURE_TRACE_FN_OFF) as *mut u64) = resolver_trace as *const () as u64;
        *(cell.add(RESOLVER_PROMISE_OFF) as *mut u64) = p as u64;
        *(cell.add(RESOLVER_RECORD_OFF) as *mut u64) = record as u64;

        __torajs_closure_props_seed_reflect(cell.add(CLOSURE_PROPS_OFF) as *mut *mut c_void, 1);
        cell
    }
}

/// Seed a freshly minted native closure cell's props bag with the
/// §20.2.3 reflection entries — `name` "" and `length` = `length` —
/// so `f.length` / `f.name` answer the spec instead of `undefined`.
/// `props_slot` is the cell's `CLOSURE_PROPS_OFF` word and must hold
/// NULL: the bag is allocated here. The capability resolvers above
/// and the combinators' resolveElement / rejectElement cells
/// (torajs-promise `combinator_iter_settle`, whose `.length` test262
/// asserts is 1) mint through this one seeder.
///
/// # Safety
/// `props_slot` points at the props word of a live Closure cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_closure_props_seed_reflect(
    props_slot: *mut *mut c_void,
    length: i64,
) {
    unsafe {
        *props_slot = __torajs_dynobj_alloc();
        let name_key = __torajs_str_alloc(c"name".as_ptr() as *const u8, 4);
        let empty = __torajs_str_alloc(c"".as_ptr() as *const u8, 0);
        __torajs_dynobj_define_plain(
            props_slot,
            name_key as *mut c_void,
            ANY_HEAP,
            empty as u64,
            REFLECT_ENTRY_FLAGS,
        );
        __torajs_str_drop(name_key as *mut c_void);
        let len_key = __torajs_str_alloc(c"length".as_ptr() as *const u8, 6);
        __torajs_dynobj_define_plain(
            props_slot,
            len_key as *mut c_void,
            ANY_I64,
            length as u64,
            REFLECT_ENTRY_FLAGS,
        );
        __torajs_str_drop(len_key as *mut c_void);
    }
}

/// Forwarding-reaction arg — the inner (adopted) promise and the
/// withResolvers promise the reaction settles.
#[repr(C)]
struct ForwardArg {
    inner: *mut c_void,
    target: *mut c_void,
}

/// `true` iff `v` decodes to a native Promise cell.
pub(crate) unsafe fn is_native_promise(v: u64) -> bool {
    if !is_cell(v) {
        return false;
    }
    let ptr = as_void_ptr(v);
    // universal heap header `type_tag` (u16 @ +4).
    unsafe { *(ptr.cast::<u8>().add(4) as *const u16) == TAG_PROMISE }
}

/// §27.2.1.3.2 steps 13-15 — resolving `target` with the promise
/// `inner` queues NewPromiseResolveThenableJob, and that job's `then`
/// attaches the forwarding reaction, so `target` settles one job after
/// `inner` would have handed its own reactions the value. Both cells
/// get a stake to survive the delay; the dispatch releases them.
pub(crate) unsafe fn adopt_promise(target: *mut c_void, inner: *mut c_void) {
    unsafe {
        let layout = core::alloc::Layout::from_size_align(16, 8).unwrap();
        let a = std::alloc::alloc(layout) as *mut ForwardArg;
        (*a).inner = inner;
        (*a).target = target;
        torajs_rc::__torajs_rc_inc(inner);
        torajs_rc::__torajs_rc_inc(target);
        __torajs_microtask_enqueue(Some(adopt_forward_job), a as i64);
    }
}

/// The NewPromiseResolveThenableJob of [`adopt_promise`]: `then` on a
/// native promise attaches the forwarding reaction.
unsafe extern "C" fn adopt_forward_job(arg: i64) {
    unsafe {
        let inner = (*(arg as *mut ForwardArg)).inner;
        __torajs_promise_attach_then(inner, Some(adopt_forward_dispatch), arg);
    }
}

/// Reaction body — the inner promise is settled by now (attach_then's
/// contract). Copy its storage form onto `target` and settle it, then
/// release both attach stakes. Mirrors the any-lane bridge's
/// `forward_settle` (raw repr/is_heap/value copy + one owner for the
/// droppable value; stamp before settle so drained callbacks read the
/// right repr).
unsafe extern "C" fn adopt_forward_dispatch(arg: i64) {
    unsafe {
        let a = arg as *mut ForwardArg;
        let inner = (*a).inner;
        let target = (*a).target;
        let state = inner.cast::<u8>().add(P_STATE_OFF).read();
        let repr = inner.cast::<u8>().add(P_REPR_OFF).read();
        let is_heap = inner.cast::<u8>().add(P_IS_HEAP_OFF).read();
        let value = (inner.cast::<u8>().add(P_VALUE_OFF) as *const i64).read();
        if is_heap != 0 && value != 0 {
            torajs_rc::__torajs_rc_inc(value as *mut c_void);
        }
        target.cast::<u8>().add(P_REPR_OFF).write(repr);
        target.cast::<u8>().add(P_IS_HEAP_OFF).write(is_heap);
        if state == STATE_REJECTED {
            __torajs_promise_reject(target, value);
        } else {
            __torajs_promise_resolve(target, value);
        }
        __torajs_value_drop_heap(inner);
        __torajs_value_drop_heap(target);
        std::alloc::dealloc(
            a as *mut u8,
            core::alloc::Layout::from_size_align(16, 8).unwrap(),
        );
    }
}

/// Shared settle body — first settle wins; the stored value takes
/// its own stake off the BORROWED argv slot (NaN-box-aware inc,
/// immediates no-op). Resolving with a native Promise adopts its
/// state instead of storing it (§27.2.1.3.2 steps 8-13); a user
/// thenable goes through the job, an abrupt `then` read rejects;
/// reject never adopts.
unsafe fn settle(env: *mut c_void, argv: *const u64, argc: i64, rejected: bool) -> u64 {
    unsafe {
        let p = *(env.cast::<u8>().add(RESOLVER_PROMISE_OFF) as *const u64) as *mut c_void;
        let record =
            *(env.cast::<u8>().add(RESOLVER_RECORD_OFF) as *const u64) as *mut ResolvingRecord;
        // [[AlreadyResolved]] gate — `state` misses the adoption window
        // where `p` stays PENDING after resolve(promise), so the pair's
        // record decides.
        if p.cast::<u8>().add(P_STATE_OFF).read() != STATE_PENDING || (*record).resolved != 0 {
            return VALUE_UNDEFINED;
        }
        (*record).resolved = 1;
        let v = if argc >= 1 { *argv } else { VALUE_UNDEFINED };
        if !rejected {
            // §27.2.1.3.2 step 7 — SameValue(resolution, promise) is a
            // TypeError rejection, not an adoption of itself (which
            // attached the promise to its own settle and left it
            // pending forever: `resolve(p)` on p's own resolving
            // function, the test262 `resolve-self` shape, rotation 650).
            if is_cell(v) && as_void_ptr(v) == p {
                unsafe extern "C" {
                    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
                }
                __torajs_throw_type_error(c"Chaining cycle detected for promise".as_ptr());
                let reason = crate::promise_thenable::take_throw_box();
                __torajs_promise_reject(p, reason as i64);
                return VALUE_UNDEFINED;
            }
            // §27.2.1.3.2 step 8 — the Get runs over EVERY object, so
            // a promise carrying its own `then` resolves through that
            // override's job, not through the attach. The bag load is
            // the whole cost for a cell that never took a store.
            if is_native_promise(v) && !crate::promise_thenable::has_own_then(v) {
                adopt_promise(p, as_void_ptr(v));
                return VALUE_UNDEFINED;
            }
            match crate::promise_thenable::probe_then(v) {
                crate::promise_thenable::ThenProbe::Threw => {
                    // §27.2.1.3.2 step 9 — the taken throw is owned;
                    // the reject consumes exactly one reference.
                    let reason = crate::promise_thenable::take_throw_box();
                    __torajs_promise_reject(p, reason as i64);
                    return VALUE_UNDEFINED;
                }
                crate::promise_thenable::ThenProbe::Callable(then) => {
                    crate::nanbox_ffi::__torajs_anyv_rc_inc(v);
                    crate::promise_thenable::enqueue_thenable_job(p, v, then);
                    return VALUE_UNDEFINED;
                }
                crate::promise_thenable::ThenProbe::NotThenable => {}
            }
        }
        crate::nanbox_ffi::__torajs_anyv_rc_inc(v);
        if rejected {
            __torajs_promise_reject(p, v as i64);
        } else {
            __torajs_promise_resolve(p, v as i64);
        }
        VALUE_UNDEFINED
    }
}

pub(crate) unsafe extern "C" fn resolver_resolve_entry(
    env: *mut c_void,
    argv: *const u64,
    argc: i64,
) -> u64 {
    unsafe { settle(env, argv, argc, false) }
}

pub(crate) unsafe extern "C" fn resolver_reject_entry(
    env: *mut c_void,
    argv: *const u64,
    argc: i64,
) -> u64 {
    unsafe { settle(env, argv, argc, true) }
}

/// drop_fn — release the props bag + the held promise + this cell's
/// share of the pair record, then the block itself (the
/// [`crate::method_bind::bound_drop`] shape).
unsafe extern "C" fn resolver_drop(env: *mut c_void) {
    unsafe {
        __torajs_cycle_unbuffer(env);
        let cell = env.cast::<u8>();
        let props = *(cell.add(CLOSURE_PROPS_OFF) as *const u64);
        if props != 0 {
            __torajs_value_drop_heap(props as *mut c_void);
        }
        let p = *(cell.add(RESOLVER_PROMISE_OFF) as *const u64);
        if p != 0 {
            __torajs_value_drop_heap(p as *mut c_void);
        }
        let record = *(cell.add(RESOLVER_RECORD_OFF) as *const u64) as *mut ResolvingRecord;
        (*record).owners -= 1;
        if (*record).owners == 0 {
            drop(Box::from_raw(record));
        }
        std::alloc::dealloc(
            cell,
            core::alloc::Layout::from_size_align(CELL_SIZE, 8).unwrap(),
        );
    }
}

/// trace_fn — the held promise is the cell's one extra child (the
/// +24 props bag rides the collector's fixed Closure-arm read).
unsafe extern "C" fn resolver_trace(
    env: *mut c_void,
    visit: unsafe extern "C" fn(i64, *mut c_void, *mut c_void, *mut c_void),
    ctx: *mut c_void,
) {
    unsafe {
        let slot = env.cast::<u8>().add(RESOLVER_PROMISE_OFF);
        visit(
            0,
            *(slot as *const u64) as *mut c_void,
            slot as *mut c_void,
            ctx,
        );
    }
}
