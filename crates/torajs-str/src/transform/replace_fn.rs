//! `__torajs_str_replace_fn` / `__torajs_str_replace_all_fn` — the
//! functional-replaceValue lane for the STRING-pattern replace family
//! (ES §22.1.3.18 / §22.1.3.19). The regex-pattern lane lives at
//! `torajs-regex/src/regex/replace_fn.rs`.
//!
//! The callback runs through the closure's BOXED entry (closure+32,
//! `fn(env, argv, argc) -> AnyValue`) instead of the regex lane's
//! typed transmute dispatch: an untyped callback's params are
//! `Type::Any` at the ABI, and the boxed wrapper reads exactly its
//! callee's declared-param count of argv slots. A string pattern has
//! no capture groups, so argv is always
//! `[matched: Str, position: I64, whole: Str]` (ES §22.1.3.18 step
//! 10) padded to [`ARGV_SLOTS`] with `undefined` — a callback
//! declaring more params reads the spec-correct `undefined` instead
//! of out-of-bounds garbage.
//!
//! Position is reported in code units (the Str payload IS code
//! units: Latin-1 stride 1 / UTF-16 stride 2), matching
//! `String.prototype.indexOf`. The callback's return value takes
//! `ToString` (`__torajs_anyv_to_str`); a pending throw raised
//! inside the callback aborts the walk and the caller's throw-check
//! discards the placeholder result.

use super::replace_body::replace_fn_inner;
use crate::arg_read::OwnedArg;
use core::ffi::c_void;

unsafe extern "C" {
    /// torajs-rc — the one boxed-entry reader (link-judged; see
    /// `torajs_rc::closure_entry`).
    fn __torajs_closure_boxed_entry(cell: *const u8) -> u64;
    fn __torajs_anyv_box_from_pair(tag: i64, value: i64) -> u64;
    fn __torajs_anyv_unbox_tag(v: u64) -> i64;
    fn __torajs_anyv_unbox_value(v: u64) -> i64;
    fn __torajs_anyv_to_str(v: u64) -> *mut c_void;
    fn __torajs_value_drop_heap(p: *mut c_void);
    fn __torajs_str_drop(p: *mut c_void);
    fn __torajs_throw_check() -> i64;
    /// torajs-regex — the boxed-entry callback replacer over a
    /// RegExp pattern (n_caps read off the cell's own capture
    /// count; `all` picks replaceAll's non-global rejection).
    fn __torajs_str_replace_regex_fn_boxed(
        s: *const c_void,
        re: *const c_void,
        closure: *mut c_void,
        all: i64,
    ) -> *mut c_void;
}

/// Boxed closure entry ABI — mirrors the `__boxed_<fn>` wrappers
/// ssa_lower synthesizes (read through torajs-rc's link-judged
/// `__torajs_closure_boxed_entry`).
type BoxedEntry = unsafe extern "C" fn(*mut c_void, *const u64, i64) -> u64;

/// Closure header flags word (cell +6) and the receiver-first bit —
/// mirror of `torajs_rc::FLAG_CLOSURE_RECV_FIRST` (bit 12), must move
/// in lockstep. A promoted callback (`function () { …this… }`)
/// declares `__this` as its first param; §22.1.3.18 step 10 runs the
/// replacer as Call(replaceValue, undefined, «matched, position,
/// string»), so the kernel seeds argv[0] `undefined` and shifts the
/// user triple up by one (the sloppy prologue then answers
/// globalThis). A plain callback keeps the unshifted argv.
const CLOSURE_FLAGS_OFF: usize = torajs_abi::HEADER_FLAGS_OFF;
const FLAG_CLOSURE_RECV_FIRST: u16 = torajs_abi::FLAG_CLOSURE_RECV_FIRST;

/// argv slot count handed to the boxed entry. 3 live slots
/// (matched / position / whole) + undefined pad so a callback
/// declaring extra params stays in bounds.
const ARGV_SLOTS: usize = 16;

/// AnySlotTag values mirrored from `__torajs_anyv_box_from_pair`'s
/// contract (torajs-anyvalue/nanbox_encode.rs).
const TAG_I64: i64 = torajs_abi::AnySlotTag::I64 as i64;
const TAG_HEAP: i64 = torajs_abi::AnySlotTag::Heap as i64;
const TAG_UNDEF: i64 = torajs_abi::AnySlotTag::Undef as i64;

/// Invoke the callback for one match. Returns the freshly-owned
/// `*mut Str` of `ToString(cb(matched, position, whole))`, or null
/// when the callback raised (pending throw is set; caller unwinds).
///
/// `matched` is consumed (dropped here after the call); `whole_str`
/// is borrowed (+0 — the callee never drops its params).
pub(super) unsafe fn invoke_cb(
    closure: *mut c_void,
    matched: *mut c_void,
    position_cu: i64,
    whole_str: *const c_void,
) -> *mut c_void {
    let boxed_entry: BoxedEntry = unsafe {
        core::mem::transmute(__torajs_closure_boxed_entry(closure as *const u8) as usize)
    };
    let undef = unsafe { __torajs_anyv_box_from_pair(TAG_UNDEF, 0) };
    let mut argv = [undef; ARGV_SLOTS];
    // Receiver-first shift (doc on FLAG_CLOSURE_RECV_FIRST above):
    // argv[0] stays the undefined receiver, user triple moves up one.
    let shift = usize::from(
        unsafe { ((closure as *const u8).add(CLOSURE_FLAGS_OFF) as *const u16).read() }
            & FLAG_CLOSURE_RECV_FIRST
            != 0,
    );
    argv[shift] = unsafe { __torajs_anyv_box_from_pair(TAG_HEAP, matched as i64) };
    argv[shift + 1] = unsafe { __torajs_anyv_box_from_pair(TAG_I64, position_cu) };
    argv[shift + 2] = unsafe { __torajs_anyv_box_from_pair(TAG_HEAP, whole_str as i64) };
    let ret = unsafe { boxed_entry(closure, argv.as_ptr(), 3 + shift as i64) };
    unsafe { __torajs_str_drop(matched) };
    if unsafe { __torajs_throw_check() } != 0 {
        return core::ptr::null_mut();
    }
    let r = unsafe { __torajs_anyv_to_str(ret) };
    // Release the callback's returned stake (the boxed wrapper hands
    // back an owned cell for heap-shaped returns; to_str took its
    // own fresh copy / inc above).
    if unsafe { __torajs_anyv_unbox_tag(ret) } == TAG_HEAP {
        let p = unsafe { __torajs_anyv_unbox_value(ret) } as *mut c_void;
        if !p.is_null() {
            unsafe { __torajs_value_drop_heap(p) };
        }
    }
    r
}

/// `s.replace(needle, cb)` — first occurrence only.
///
/// # Safety
///
/// `s` / `needle` are live Str blocks; `closure` is a live closure
/// heap block whose +32 slot holds the boxed entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_fn(
    s: *const c_void,
    needle: *const c_void,
    closure: *mut c_void,
) -> *mut c_void {
    unsafe { replace_fn_inner::<OwnedArg>(s, needle, closure, false) }
}

/// `s.replaceAll(needle, cb)` — every non-overlapping occurrence.
///
/// # Safety
///
/// Same constraints as [`__torajs_str_replace_fn`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_replace_all_fn(
    s: *const c_void,
    needle: *const c_void,
    closure: *mut c_void,
) -> *mut c_void {
    unsafe { replace_fn_inner::<OwnedArg>(s, needle, closure, true) }
}

/// `s.replace(needle, cb)` / `replaceAll` glue for a FUNCTIONAL
/// replaceValue that arrived through the any method dispatch —
/// §22.1.3.19 step 5's functionalReplace leg the REPLACE arm's
/// ToString twin (`__torajs_str_any_replace`) cannot serve. Operands
/// materialize through [`crate::method_any::owned_src`] exactly like
/// that twin (a Substr-view receiver would otherwise be misread as
/// an owned Str header); the closure invokes through its boxed
/// entry, whose pending-throw path hands back a placeholder the
/// caller's throw-check discards — never null, so the cell pointer
/// is the boxed return as-is.
///
/// # Safety
/// `s` / `needle` are live Str/Substr cells; `closure` is a live
/// closure heap block whose +32 slot holds the boxed entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_any_replace_fn(
    s: *const u8,
    needle: *const u8,
    closure: *mut c_void,
    all: i64,
) -> u64 {
    unsafe {
        let (src, t0) = crate::method_any::owned_src(s);
        let (nd, t1) = crate::method_any::owned_src(needle);
        let out = replace_fn_inner::<OwnedArg>(src.cast(), nd.cast(), closure, all != 0);
        crate::method_any::drop_tmp(t1);
        crate::method_any::drop_tmp(t0);
        out as u64
    }
}

/// The RegExp-pattern twin of [`__torajs_str_any_replace_fn`] —
/// §22.1.3.19 step 5's functionalReplace leg when the pattern is a
/// live RegExp cell AND the replaceValue's callable-ness was only
/// discoverable at runtime. The receiver materializes through
/// [`crate::method_any::owned_src`] (a Substr view would be misread
/// as an owned Str header by the regex kernel's `str_slice`); the
/// kernel reads the capture count off the cell itself and drives the
/// closure's boxed entry, so any callback arity lands on its spec
/// slots.
///
/// # Safety
/// `s` is a live Str/Substr cell; `re` is a live RegExp cell;
/// `closure` is a live closure heap block whose +32 slot holds the
/// boxed entry.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_str_any_replace_regex_fn(
    s: *const u8,
    re: *const c_void,
    closure: *mut c_void,
    all: i64,
) -> u64 {
    unsafe {
        let (src, t0) = crate::method_any::owned_src(s);
        let out = __torajs_str_replace_regex_fn_boxed(src.cast(), re, closure, all);
        crate::method_any::drop_tmp(t0);
        out as u64
    }
}
