//! Promise heap-block layout + state constants + callback record.
//!
//! Mirrors `runtime_promise.c`'s 1:1 — every byte offset matches so
//! ABI-compat is preserved at the `value_drop_heap` dispatch (TAG=8)
//! and at every C-side caller (e.g. ssa_lower's emitted dispatcher
//! functions read `pp->state` / `pp->value` directly).
//!
//! ## Promise struct (64 bytes)
//!
//! ```text
//!   +0..7   : universal heap header (refcount u32 + type_tag u16 + flags u16)
//!   +8      : state u8 (PENDING=0, FULFILLED=1, REJECTED=2)
//!   +9      : value_is_heap u8 — set on heap-typed Promise<Heap T>
//!   +10     : has_handler u8 — set by attach_then / get_value (P10.5-A3-a);
//!             read by HPRT-check microtask to decide unhandled-rejection
//!             reporting per spec §27.2.1.9 HostPromiseRejectionTracker
//!   +11     : value_repr u8 — storage form of the value slot
//!   +12     : deferred_state u8 — a combinator result's target state
//!             while its settle microtask is in flight
//!   +13     : rx_kind u8 — inline reaction kind (0 = none)
//!   +14     : rx_ret_repr u8 — inline reaction handler's return repr
//!   +15     : rx_param_repr u8 — inline reaction handler's param repr
//!   +16..23 : i64 value (primitive bits or heap-ptr cast)
//!   +24..31 : callback list head (NULL when no reaction attached)
//!   +32..39 : *mut props expando dynobj (NULL until the first
//!             `Object.defineProperty(promise, …)` — the Closure /
//!             class-instance lazy-expando shape; §27.2.4.1.3's
//!             per-element `then` GET/INVOKE observation reads it)
//!   +40..47 : rx_next — this cell's link in its SOURCE's callback list
//!   +48..55 : rx_source — the promise this cell reacts to (+1 stake)
//!   +56..63 : rx_cb — the handler: fn pointer, or closure env (+1 stake)
//! ```
//!
//! ## Inline reaction (`rx_*`)
//!
//! `p.then(f)` / `p.catch(f)` mint a derived promise and park the
//! reaction INSIDE it, the way JSC's `JSPromise` keeps a single
//! handler inline: the derived cell is pending, so its `value` slot
//! is idle and its three trailing words hold the list link, the
//! source and the handler. One allocation per link of a chain where
//! the arg block + list node form needed three. The dispatcher
//! (`reaction::inline_reaction_dispatch`) clears the `rx_*` words
//! before running the handler.
//!
//! ## Callback list
//!
//! `callbacks` heads a singly-linked list whose links are TAGGED
//! words: bit 0 set ([`CB_INLINE_TAG`]) = the link points at a
//! derived promise carrying an inline reaction (its own `rx_next`
//! continues the list); bit 1 set ([`CB_FRAME_TAG`]) = an async
//! function frame parked on this promise (its own `next` continues
//! the list, `frame`); both clear = a heap [`PromiseCb`] record
//! whose `next` continues it. The forms interleave freely, so a
//! second `then` on a pending source head-pushes without spilling
//! the first into a node. Every cell is 8-aligned, so both bits are
//! free.
//!
//! ## Callback chain (PromiseCb)
//!
//! Singly-linked list head-pushed onto `Promise.callbacks` by
//! `attach_then`. Each node carries:
//!
//! ```text
//!   +0      : invoke (extern "C" fn(int64_t)) — the dispatcher
//!   +8      : arg (i64) — packed dispatcher state
//!   +16     : next ptr (NULL = end of list)
//!   +24     : ops — NULL, or how the runtime sees into `arg`
//!             (`reaction::record`)
//! ```
//!
//! On `resolve` / `reject`, `drain_callbacks` enqueues each node's
//! `(invoke, arg)` and frees the node.

use core::ffi::c_void;

// The cell layout and its codes are defined in torajs-abi, shared with
// the compiler's inline `then`; the `Promise` struct below is checked
// against it field by field.
pub use torajs_abi::promise::{
    CB_FRAME_TAG, CB_INLINE_TAG, CB_TAGS, PROMISE_SIZE, REPR_ANY, REPR_BOOL, REPR_F64, REPR_HEAP,
    REPR_I64, REPR_NULL, REPR_STR, REPR_UNSTAMPED, REPR_VOID, RX_CATCH, RX_CLOSURE,
    RX_INTEREST_MASK, RX_NONE, RX_PARAM_ANY, RX_THEN, STATE_FULFILLED, STATE_PENDING,
    STATE_REJECTED, TAG_PROMISE,
};

/// Str header size and the array offsets the combinator walks read.
pub use torajs_abi::arr::{ARR_DATA_PTR_OFF, ARR_HEAD_OFF, ARR_LEN_OFF};
pub use torajs_abi::str::STR_HDR_SIZE;

/// allsettled inner-struct constants. The MVP packs every settled
/// outcome into the same `{status: string, value: number}` Obj.
/// Header size mirrors `ssa_lower::OBJ_HEADER_SIZE` (blade 1: 32 —
/// header 8 + class_tag 8 + vtable 8 + props dynobj 8).
pub const ALLSETTLED_OBJ_TAG: u16 = torajs_abi::Tag::Obj as u16;
pub const ALLSETTLED_OBJ_HEADER_SIZE: usize = torajs_abi::obj::FIELDS_OFF;

/// The throw slot's (AnyValue) tags a rejected `await` raises with.
pub const THROW_TAG_BOOL: i64 = torajs_abi::AnySlotTag::Bool as i64;
pub const THROW_TAG_I64: i64 = torajs_abi::AnySlotTag::I64 as i64;
pub const THROW_TAG_F64: i64 = torajs_abi::AnySlotTag::F64 as i64;
pub const THROW_TAG_ANY_HEAP: i64 = torajs_abi::AnySlotTag::Heap as i64;

/// The universal heap header at offset 0 of every refcounted cell.
pub use torajs_abi::HeapHeader;

/// Promise heap struct. `#[repr(C)]` for byte-equal ABI with
/// `runtime_promise.c::Promise`. Field layout test in this module
/// asserts the offsets match (catches accidental field-reorder bugs
/// that would silently corrupt ssa_lower-emitted dispatchers).
#[repr(C)]
pub struct Promise {
    pub header: HeapHeader,
    pub state: u8,
    pub value_is_heap: u8,
    /// `[[PromiseIsHandled]]` per spec §25.4.1.3. Set to 1 by
    /// `attach_then` (any .then/.catch/.finally) and `get_value`
    /// (await observation); read by `unhandled::hprt_check_dispatch`
    /// to decide whether the per-rejected-promise check fires the
    /// default reporter. Initial 0 means "no rejection handler attached
    /// yet" — a rejected promise reaching the HPRT microtask in that
    /// state IS the spec-defined unhandled-rejection event source.
    pub has_handler: u8,
    /// RFC 20260720-anylane-promise-methods knife 1 — the `value`
    /// slot's storage form, stamped when the cell crosses into the
    /// `any` world (`box_to_any` family; the box site statically
    /// holds `Promise<T>`). The typed tier never reads it; the
    /// any-lane `.then`/`.catch` bridge boxes the settled value per
    /// this code. `REPR_UNSTAMPED` (the alloc default) means "never
    /// crossed" — the bridge keeps the loud TypeError for it.
    /// Constants: [`REPR_UNSTAMPED`] .. [`REPR_VOID`]; the emit-side
    /// mapping lives in torajs-core `ssa_lower_promise_repr_mark.rs`
    /// (must move in lockstep).
    pub value_repr: u8,
    /// A combinator result's target state while its deferred settle
    /// microtask is in flight (`combinator_settle::defer_settle`);
    /// 0 otherwise.
    pub deferred_state: u8,
    /// Inline reaction kind — [`RX_NONE`] when this cell carries no
    /// unfired reaction; see the module doc.
    pub rx_kind: u8,
    /// Inline reaction: the handler call site's return repr.
    pub rx_ret_repr: u8,
    /// Inline reaction: the handler's declared first-parameter repr
    /// (0 when the parameter is `any` or has no repr code).
    pub rx_param_repr: u8,
    pub value: i64,
    /// Tagged list head — see the module doc's "Callback list".
    pub callbacks: *mut PromiseCb,
    /// Lazy own-property expando dynobj — NULL until the first
    /// `Object.defineProperty(promise, …)` lands (the dynobj
    /// `define_apply` Promise arm allocates it, the Closure-arm
    /// shape). A user `then` override stored here is what the
    /// combinators' per-element §27.2.4.1.3 step 6.q-s observation
    /// and the any-lane method dispatch consult before the builtin.
    pub props: *mut c_void,
    /// Inline reaction: this cell's (tagged) link in its source's
    /// callback list.
    pub rx_next: *mut PromiseCb,
    /// Inline reaction: the source promise; the cell holds one
    /// reference on it until the reaction fires.
    pub rx_source: *mut c_void,
    /// Inline reaction: the handler — a `ThenCbI64` fn pointer, or
    /// (with [`RX_CLOSURE`]) an owned closure env cell.
    pub rx_cb: *mut c_void,
}

mod abi_check {
    use core::mem::{offset_of, size_of};

    use torajs_abi::promise as abi;

    use super::Promise;

    const _: () = assert!(size_of::<Promise>() == abi::PROMISE_SIZE);
    const _: () = assert!(offset_of!(Promise, header) == 0);
    const _: () = assert!(offset_of!(Promise, state) == abi::STATE_OFF);
    const _: () = assert!(offset_of!(Promise, value_is_heap) == abi::VALUE_IS_HEAP_OFF);
    const _: () = assert!(offset_of!(Promise, has_handler) == abi::HAS_HANDLER_OFF);
    const _: () = assert!(offset_of!(Promise, value_repr) == abi::VALUE_REPR_OFF);
    const _: () = assert!(offset_of!(Promise, deferred_state) == abi::DEFERRED_STATE_OFF);
    const _: () = assert!(offset_of!(Promise, rx_kind) == abi::RX_KIND_OFF);
    const _: () = assert!(offset_of!(Promise, rx_ret_repr) == abi::RX_RET_REPR_OFF);
    const _: () = assert!(offset_of!(Promise, rx_param_repr) == abi::RX_PARAM_REPR_OFF);
    const _: () = assert!(offset_of!(Promise, value) == abi::VALUE_OFF);
    const _: () = assert!(offset_of!(Promise, callbacks) == abi::CALLBACKS_OFF);
    const _: () = assert!(offset_of!(Promise, props) == abi::PROPS_OFF);
    const _: () = assert!(offset_of!(Promise, rx_next) == abi::RX_NEXT_OFF);
    const _: () = assert!(offset_of!(Promise, rx_source) == abi::RX_SOURCE_OFF);
    const _: () = assert!(offset_of!(Promise, rx_cb) == abi::RX_CB_OFF);
}

/// Tag `derived` as an inline-reaction link.
#[inline]
pub fn inline_link(derived: *mut Promise) -> *mut PromiseCb {
    (derived as usize | CB_INLINE_TAG) as *mut PromiseCb
}

/// The derived promise an inline-reaction link names, or NULL when
/// `link` is a heap record (or the list end).
#[inline]
pub fn inline_link_derived(link: *mut PromiseCb) -> *mut Promise {
    if link as usize & CB_INLINE_TAG != 0 {
        (link as usize & !CB_INLINE_TAG) as *mut Promise
    } else {
        core::ptr::null_mut()
    }
}

/// Tag `frame` as a parked-frame link.
#[inline]
pub fn frame_link(frame: *mut crate::frame::AsyncFrame) -> *mut PromiseCb {
    (frame as usize | CB_FRAME_TAG) as *mut PromiseCb
}

/// The derived cell an inline link names: `link & CB_TAGS` is
/// `CB_INLINE_TAG`. The list walks that dispatch on every link test the
/// tag bits once and take the pointer apart in each arm, so a heap
/// record's arm costs one test and no arithmetic.
#[inline(always)]
pub fn inline_cell(link: *mut PromiseCb) -> *mut Promise {
    (link as usize - CB_INLINE_TAG) as *mut Promise
}

/// The parked frame a frame link names: `link & CB_TAGS` is
/// `CB_FRAME_TAG`.
#[inline(always)]
pub fn frame_cell(link: *mut PromiseCb) -> *mut crate::frame::AsyncFrame {
    (link as usize - CB_FRAME_TAG) as *mut crate::frame::AsyncFrame
}

/// The offset from a link to the word that continues the list after
/// it, by the link's tag bits: a record's `next`, an inline derived
/// cell's `rx_next`, a frame's `next` (the tag already in the link
/// taken off). One indexed load, so reversing a list costs no branch
/// on what each link is.
const LINK_NEXT_OFF: [usize; 4] = [
    core::mem::offset_of!(PromiseCb, next),
    core::mem::offset_of!(Promise, rx_next) - CB_INLINE_TAG,
    core::mem::offset_of!(crate::frame::AsyncFrame, next) - CB_FRAME_TAG,
    // no link carries both tags
    0,
];

/// The link word that continues the list after the non-null `link`.
#[inline(always)]
pub fn link_next(link: *mut PromiseCb) -> *mut *mut PromiseCb {
    (link as usize + LINK_NEXT_OFF[link as usize & CB_TAGS]) as *mut *mut PromiseCb
}

/// Promise callback record: a dispatcher and the packed state it runs
/// on. `arg` is opaque unless `ops` describes it.
#[repr(C)]
pub struct PromiseCb {
    pub invoke: MicrotaskFn,
    pub arg: i64,
    pub next: *mut PromiseCb,
    pub ops: *const crate::reaction::record::ReactionOps,
}

/// Microtask fn-ptr signature. Matches the C
/// `__torajs_microtask_fn_t = void (*)(int64_t arg)` and
/// `torajs_microtask::MicrotaskFn`. Re-declared here to avoid a
/// torajs-microtask Cargo dep (we only need the typedef shape; the
/// `enqueue` extern resolves at link time via the C ABI).
pub type MicrotaskFn = unsafe extern "C" fn(arg: i64);

/// Cast a `*mut c_void` heap pointer to `*mut Promise`.
#[inline]
pub fn as_promise(p: *mut c_void) -> *mut Promise {
    p as *mut Promise
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn promise_struct_layout_matches_c() {
        assert_eq!(core::mem::size_of::<HeapHeader>(), 8);
        assert_eq!(core::mem::size_of::<Promise>(), PROMISE_SIZE);
        assert_eq!(core::mem::align_of::<Promise>(), 8);

        assert_eq!(core::mem::offset_of!(Promise, header), 0);
        assert_eq!(core::mem::offset_of!(Promise, state), 8);
        assert_eq!(core::mem::offset_of!(Promise, value_is_heap), 9);
        assert_eq!(core::mem::offset_of!(Promise, has_handler), 10);
        assert_eq!(core::mem::offset_of!(Promise, value_repr), 11);
        assert_eq!(core::mem::offset_of!(Promise, deferred_state), 12);
        assert_eq!(core::mem::offset_of!(Promise, rx_kind), 13);
        assert_eq!(core::mem::offset_of!(Promise, rx_ret_repr), 14);
        assert_eq!(core::mem::offset_of!(Promise, rx_param_repr), 15);
        assert_eq!(core::mem::offset_of!(Promise, value), 16);
        assert_eq!(core::mem::offset_of!(Promise, callbacks), 24);
        assert_eq!(core::mem::offset_of!(Promise, props), 32);
        assert_eq!(core::mem::offset_of!(Promise, rx_next), 40);
        assert_eq!(core::mem::offset_of!(Promise, rx_source), 48);
        assert_eq!(core::mem::offset_of!(Promise, rx_cb), 56);
    }

    #[test]
    fn inline_link_round_trips_and_leaves_records_alone() {
        let d = 0x1000 as *mut Promise;
        let link = inline_link(d);
        assert_eq!(link as usize, 0x1001);
        assert_eq!(inline_link_derived(link), d);
        assert!(inline_link_derived(0x2000 as *mut PromiseCb).is_null());
        assert!(inline_link_derived(core::ptr::null_mut()).is_null());
    }

    /// Each form's link reaches the word its own struct continues
    /// the list through.
    #[test]
    fn link_next_names_each_forms_own_next_word() {
        use crate::frame::AsyncFrame;
        use core::mem::offset_of;
        let r = 0x2000 as *mut PromiseCb;
        assert_eq!(link_next(r) as usize, 0x2000 + offset_of!(PromiseCb, next));
        let d = 0x1000 as *mut Promise;
        assert_eq!(
            link_next(inline_link(d)) as usize,
            0x1000 + offset_of!(Promise, rx_next)
        );
        let f = 0x3000 as *mut AsyncFrame;
        assert_eq!(
            link_next(frame_link(f)) as usize,
            0x3000 + offset_of!(AsyncFrame, next)
        );
    }

    #[test]
    fn frame_link_round_trips_and_is_neither_inline_nor_a_record() {
        let f = 0x3000 as *mut crate::frame::AsyncFrame;
        let link = frame_link(f);
        assert_eq!(link as usize, 0x3002);
        assert_eq!(link as usize & CB_TAGS, CB_FRAME_TAG);
        assert_eq!(frame_cell(link), f);
        assert!(inline_link_derived(link).is_null());
        let d = 0x1000 as *mut Promise;
        assert_eq!(inline_link(d) as usize & CB_TAGS, CB_INLINE_TAG);
        assert_eq!(inline_cell(inline_link(d)), d);
        assert_eq!(0x2000usize & CB_TAGS, 0);
    }

    #[test]
    fn cb_struct_layout() {
        assert_eq!(core::mem::size_of::<PromiseCb>(), 32);
        assert_eq!(core::mem::align_of::<PromiseCb>(), 8);
        assert_eq!(core::mem::offset_of!(PromiseCb, invoke), 0);
        assert_eq!(core::mem::offset_of!(PromiseCb, arg), 8);
        assert_eq!(core::mem::offset_of!(PromiseCb, next), 16);
        assert_eq!(core::mem::offset_of!(PromiseCb, ops), 24);
    }

    #[test]
    fn state_values() {
        assert_eq!(STATE_PENDING, 0);
        assert_eq!(STATE_FULFILLED, 1);
        assert_eq!(STATE_REJECTED, 2);
        assert_eq!(TAG_PROMISE, 8);
    }
}
