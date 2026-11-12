//! `%AsyncFunction%` (§27.7.1) and `%AsyncFunction.prototype%`
//! (§27.7.3), the pair an async function reflects: its [[Prototype]]
//! is the prototype object, whose `constructor` is the constructor.
//!
//! - proto.constructor → ctor             {W:0, E:0, C:1} §27.7.3.1
//! - proto[@@toStringTag] → "AsyncFunction" {W:0, E:0, C:1} §27.7.3.2
//! - proto.[[Prototype]] → Function.prototype (internal PROTO_SLOT_KEY
//!   entry); an ordinary object, not a function
//! - ctor: the `%AsyncFunction%` function (`fnkind_ctor`)
//!
//! Minted together on first use, reached only through the
//! `__torajs_asyncfn_proto` / `__torajs_asyncfn_ctor` link seams
//! (torajs-dispatch), which `tr build` stubs in a program none of
//! whose functions mints an async closure.

use core::ffi::c_void;
use core::sync::atomic::{AtomicUsize, Ordering};

use crate::fnkind_ctor::{ATTRS_WEC_001, define_heap};

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_dynobj_alloc() -> *mut c_void;
}

/// [proto, ctor]; slot 0 doubles as the installed flag, the mint
/// serialized behind the lock (the two cross-link).
static CELLS: [AtomicUsize; 2] = [AtomicUsize::new(0), AtomicUsize::new(0)];
static LOCK: torajs_mutex::Mutex<()> = torajs_mutex::Mutex::new(());

unsafe fn mint() {
    let proto = unsafe { __torajs_dynobj_alloc() };
    let ctor = unsafe { crate::fnkind_ctor::mint_ctor(b"AsyncFunction", proto) };
    unsafe { define_heap(proto, b"constructor", ctor, ATTRS_WEC_001) };
    unsafe { crate::fnkind_ctor::define_to_string_tag(proto, b"AsyncFunction") };
    unsafe { crate::fnkind_ctor::define_function_proto_parent(proto) };
    CELLS[1].store(ctor as usize, Ordering::Release);
    CELLS[0].store(proto as usize, Ordering::Release);
}

fn cell(idx: usize) -> u64 {
    {
        let _g = LOCK.lock();
        if CELLS[0].load(Ordering::Acquire) == 0 {
            unsafe { mint() };
        }
    }
    let p = CELLS[idx].load(Ordering::Acquire) as *mut c_void;
    unsafe { __torajs_rc_inc(p) };
    // a heap pointer IS its cell-encoded AnyValue
    p as u64
}

/// `%AsyncFunction.prototype%`, owned — what
/// `Object.getPrototypeOf(<async fn>)` answers. The default body of
/// the `__torajs_asyncfn_proto` link seam.
///
/// # Safety
/// No preconditions; unsafe for the uniform extern signature.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_asyncfn_proto_impl() -> u64 {
    cell(0)
}

/// `%AsyncFunction%`, owned (immortal, so the +1 is moot) — what an
/// async function's `constructor` answers. The default body of the
/// `__torajs_asyncfn_ctor` link seam.
///
/// # Safety
/// No preconditions; unsafe for the uniform extern signature.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_asyncfn_ctor_impl() -> u64 {
    cell(1)
}
