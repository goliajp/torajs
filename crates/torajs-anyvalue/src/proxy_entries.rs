//! The Proxy internal methods that ordinary kernels reach: [[Get]],
//! [[Set]], [[DefineOwnProperty]], [[GetOwnProperty]],
//! [[GetPrototypeOf]] / [[SetPrototypeOf]] / [[IsExtensible]],
//! [[Call]] and [[Construct]].
//!
//! Every kernel that can meet any object tests for a Proxy receiver
//! and calls one of these, so a direct call would link the whole trap
//! machinery (descriptor records, invariant checks, the define core
//! behind them) into every program that reads a property of an `any`
//! value. A Proxy cell is minted only by ProxyCreate, so ProxyCreate
//! publishes the table right before it mints one, and the entry each
//! kernel calls goes through the table: only ProxyCreate names the
//! bodies, and a program that never creates a proxy links none of
//! them.

use core::ffi::c_void;
use core::sync::atomic::AtomicPtr;
use core::sync::atomic::Ordering::Relaxed;

use crate::nanbox::AnyValue;

pub(crate) struct Kernels {
    pub(crate) get: unsafe fn(*mut c_void, *const c_void, AnyValue) -> AnyValue,
    pub(crate) set: unsafe fn(*mut c_void, *mut c_void, u64, u64, AnyValue) -> Result<bool, ()>,
    pub(crate) define_own: unsafe fn(AnyValue, *mut c_void, *const c_void) -> i64,
    pub(crate) define_from_flags: unsafe fn(AnyValue, *mut c_void, u64, u64, u64) -> i64,
    pub(crate) get_own_descriptor: unsafe fn(AnyValue, *const c_void) -> AnyValue,
    pub(crate) get_prototype_of: unsafe fn(AnyValue) -> AnyValue,
    pub(crate) set_prototype_of: unsafe fn(AnyValue, AnyValue) -> i64,
    pub(crate) is_extensible: unsafe fn(AnyValue) -> bool,
    pub(crate) apply: unsafe fn(AnyValue, AnyValue, *const u64, i64) -> AnyValue,
    pub(crate) apply_with_list: unsafe fn(AnyValue, AnyValue, AnyValue) -> AnyValue,
    pub(crate) callable_forwarder: unsafe fn(AnyValue, i64, *const u64, i64) -> Option<AnyValue>,
    pub(crate) construct: unsafe fn(AnyValue, *const u64, i64, AnyValue) -> AnyValue,
}

static KERNELS: Kernels = Kernels {
    get: crate::proxy::get_body,
    set: crate::proxy_ops::set_body,
    define_own: crate::proxy_define::define_own_body,
    define_from_flags: crate::proxy_define::define_from_flags_body,
    get_own_descriptor: crate::proxy_own::get_own_descriptor_body,
    get_prototype_of: crate::proxy_object::get_prototype_of_body,
    set_prototype_of: crate::proxy_object::set_prototype_of_body,
    is_extensible: crate::proxy_object::is_extensible_body,
    apply: crate::proxy_callable::apply_body,
    apply_with_list: crate::proxy_callable::apply_with_list_body,
    callable_forwarder: crate::proxy_call::callable_forwarder_body,
    construct: crate::proxy_callable::construct_body,
};

/// The stored value is one constant address and a proxy reaches any
/// other reader only after the store, so a relaxed slot is enough.
static PUBLISHED: AtomicPtr<Kernels> = AtomicPtr::new(core::ptr::null_mut());

/// Called by ProxyCreate right before it mints a cell. The store goes
/// through black_box: a slot that only ever holds one known address
/// is folded back into direct calls at every load, which links the
/// bodies again.
pub(crate) fn publish() {
    let k = core::hint::black_box(&KERNELS as *const Kernels as *mut Kernels);
    PUBLISHED.store(k, Relaxed);
}

/// # Safety
/// A Proxy cell exists (so ProxyCreate has published): every caller
/// holds a live one.
#[inline]
pub(crate) unsafe fn kernels() -> &'static Kernels {
    unsafe { &*PUBLISHED.load(Relaxed) }
}
