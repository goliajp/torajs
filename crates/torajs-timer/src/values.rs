//! `setTimeout` / `setInterval` / `clearTimeout` / `clearInterval` /
//! `setImmediate` / `clearImmediate` read as values (`const st = setTimeout`, `globalThis["setTimeout"]`): one
//! immortal function cell each, minted on first read, whose boxed entry
//! is the same kernel a direct call reaches. The cells are called
//! through the any lane; the typed entry (a value cast to a typed
//! function slot) raises a TypeError instead of running.

use core::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

use torajs_abi::closure::{BOXED_ENTRY_OFF, CAPTURES_OFF, DROP_FN_OFF, FN_ADDR_OFF, PROPS_OFF};
use torajs_abi::dynobj::{
    DEFINE_FLAG_CONFIGURABLE, DEFINE_PRESENT_CONFIGURABLE, DEFINE_PRESENT_ENUMERABLE,
    DEFINE_PRESENT_VALUE, DEFINE_PRESENT_WRITABLE,
};
use torajs_abi::{AnySlotTag, HeapHeader, Tag};

use crate::immediate::{__torajs_immediate_clear, __torajs_immediate_set};
use crate::{__torajs_timer_clear, __torajs_timer_set};

unsafe extern "C" {
    #[link_name = "__torajs_libc_malloc"]
    fn malloc(size: usize) -> *mut c_void;
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_throw_type_error(msg: *const c_char);
    fn __torajs_str_alloc(bytes: *const u8, len: i64) -> *mut u8;
    fn __torajs_str_drop(p: *mut c_void);
    fn __torajs_dynobj_alloc() -> *mut c_void;
    fn __torajs_dynobj_define_plain(
        obj_slot: *mut *mut c_void,
        key: *mut c_void,
        tag: u64,
        value: u64,
        flags_byte: u64,
    );
    fn __torajs_anyv_rc_dec(v: u64);
    /// torajs-anyvalue — define a host function on the global object
    /// unless it has that name already
    fn __torajs_global_host_define(key: *mut c_void, v: u64);
}

/// A function's `name` and `length`: not writable, not enumerable,
/// configurable (§20.2.4.1 / §20.2.4.2).
const FN_PROP_FLAGS: u64 = DEFINE_PRESENT_VALUE
    | DEFINE_PRESENT_WRITABLE
    | DEFINE_PRESENT_ENUMERABLE
    | DEFINE_PRESENT_CONFIGURABLE
    | DEFINE_FLAG_CONFIGURABLE;

/// Which of the six a cell is, as `__torajs_timer_fn` numbers them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum TimerFn {
    SetTimeout = 0,
    SetInterval = 1,
    ClearTimeout = 2,
    ClearInterval = 3,
    SetImmediate = 4,
    ClearImmediate = 5,
}

impl TimerFn {
    pub(crate) fn of(kind: i64) -> Option<TimerFn> {
        Some(match kind {
            0 => TimerFn::SetTimeout,
            1 => TimerFn::SetInterval,
            2 => TimerFn::ClearTimeout,
            3 => TimerFn::ClearInterval,
            4 => TimerFn::SetImmediate,
            5 => TimerFn::ClearImmediate,
            _ => return None,
        })
    }

    pub(crate) const ALL: [TimerFn; 6] = [
        TimerFn::SetTimeout,
        TimerFn::SetInterval,
        TimerFn::ClearTimeout,
        TimerFn::ClearInterval,
        TimerFn::SetImmediate,
        TimerFn::ClearImmediate,
    ];

    pub(crate) fn name(self) -> &'static [u8] {
        match self {
            TimerFn::SetTimeout => b"setTimeout",
            TimerFn::SetInterval => b"setInterval",
            TimerFn::ClearTimeout => b"clearTimeout",
            TimerFn::ClearInterval => b"clearInterval",
            TimerFn::SetImmediate => b"setImmediate",
            TimerFn::ClearImmediate => b"clearImmediate",
        }
    }

    fn boxed_entry(self) -> BoxedEntry {
        match self {
            TimerFn::SetTimeout => set_timeout,
            TimerFn::SetInterval => set_interval,
            TimerFn::ClearTimeout | TimerFn::ClearInterval => clear,
            TimerFn::SetImmediate => set_immediate,
            TimerFn::ClearImmediate => clear_immediate,
        }
    }
}

type BoxedEntry = unsafe extern "C" fn(*mut c_void, *const u64, i64) -> u64;

/// The six cells, 0 until minted; each holds the cell's one reference.
static CELLS: [AtomicU64; TimerFn::ALL.len()] = [const { AtomicU64::new(0) }; TimerFn::ALL.len()];

/// The function `kind` names (a [`TimerFn`]) as a value, owned by the
/// caller.
///
/// # Safety
/// `kind` is 0 to 5.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_timer_fn(kind: i64) -> u64 {
    let f = TimerFn::of(kind).expect("timer function kind");
    let slot = &CELLS[f as usize];
    let mut cell = slot.load(Ordering::Acquire);
    if cell == 0 {
        let fresh = unsafe { mint(f) } as u64;
        cell = match slot.compare_exchange(0, fresh, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => fresh,
            // a losing racer's cell stays allocated and unused
            Err(winner) => winner,
        };
    }
    unsafe { __torajs_rc_inc(cell as *mut c_void) };
    cell
}

/// The function cell of `f`: no captures, one reference, `f`'s kernel
/// as its boxed entry, and its `name` and `length` (1, as in node and
/// bun) in its property bag.
unsafe fn mint(f: TimerFn) -> *mut u8 {
    unsafe {
        let cell = malloc(CAPTURES_OFF) as *mut u8;
        core::ptr::write_bytes(cell, 0, CAPTURES_OFF);
        (cell as *mut HeapHeader).write(HeapHeader::new(Tag::Closure));
        *(cell.add(FN_ADDR_OFF) as *mut u64) = typed_entry as *const () as u64;
        *(cell.add(DROP_FN_OFF) as *mut u64) = never_dropped as *const () as u64;
        *(cell.add(BOXED_ENTRY_OFF) as *mut u64) = f.boxed_entry() as *const () as u64;
        let props = cell.add(PROPS_OFF) as *mut *mut c_void;
        *props = __torajs_dynobj_alloc();
        let name = f.name();
        let value = __torajs_str_alloc(name.as_ptr(), name.len() as i64);
        // the define takes over the value's stake
        define(props, b"name", AnySlotTag::Heap as u64, value as u64);
        define(props, b"length", AnySlotTag::I64 as u64, 1);
        cell
    }
}

/// Define `key` on the bag at `obj`, the key borrowed.
///
/// # Safety
/// `obj` holds a live dynobj; a heap `value` is live.
unsafe fn define(obj: *mut *mut c_void, key: &[u8], tag: u64, value: u64) {
    unsafe {
        let k = __torajs_str_alloc(key.as_ptr(), key.len() as i64);
        __torajs_dynobj_define_plain(obj, k as *mut c_void, tag, value, FN_PROP_FLAGS);
        __torajs_str_drop(k as *mut c_void);
    }
}

/// Whether the six are on the global object yet.
static ON_GLOBAL: AtomicBool = AtomicBool::new(false);

/// Put the six timer functions on the global object, once, so that a
/// computed read (`globalThis[name]`) finds them; a property the
/// program put there first is kept. Runs before each `globalThis`
/// value read of a program that spells a timer name.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_timer_on_global() {
    if !ON_GLOBAL.swap(true, Ordering::AcqRel) {
        for f in TimerFn::ALL {
            unsafe {
                let v = __torajs_timer_fn(f as i64);
                let name = f.name();
                let key = __torajs_str_alloc(name.as_ptr(), name.len() as i64);
                __torajs_global_host_define(key as *mut c_void, v);
                __torajs_str_drop(key as *mut c_void);
                __torajs_anyv_rc_dec(v);
            }
        }
    }
}

unsafe extern "C" fn set_timeout(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { __torajs_timer_set(argv, argc, 0) }
}

unsafe extern "C" fn set_interval(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { __torajs_timer_set(argv, argc, 1) }
}

unsafe extern "C" fn clear(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { __torajs_timer_clear(argv, argc) };
    torajs_abi::nanbox::VALUE_UNDEFINED
}

unsafe extern "C" fn set_immediate(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { __torajs_immediate_set(argv, argc) }
}

unsafe extern "C" fn clear_immediate(_env: *mut c_void, argv: *const u64, argc: i64) -> u64 {
    unsafe { __torajs_immediate_clear(argv, argc) };
    torajs_abi::nanbox::VALUE_UNDEFINED
}

/// The typed entry: an any → typed fn-slot cast that direct-calls the
/// cell throws instead of jumping into a body of the boxed ABI, as the
/// namespace-static cells do.
unsafe extern "C" fn typed_entry() -> u64 {
    unsafe { __torajs_throw_type_error(c"timer function called through a typed fn slot".as_ptr()) };
    0
}

/// The drop function: the static's reference is never released.
unsafe extern "C" fn never_dropped(_cell: *mut c_void) {}
