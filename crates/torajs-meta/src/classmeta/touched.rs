//! Which class a user write to a watched class prototype changed.
//!
//! A program whose writes can reach a class prototype (the shadow
//! census: an any-lane write, a definer, a delete, or a re-parent)
//! watches every class prototype (`DYNOBJ_HDR_FLAG_CLASS_WATCH`) from the
//! moment its class is wired: the prologue calls [`__torajs_class_watch`]
//! beside each prototype register and each unit-class wiring. The
//! first user write, define or delete torajs-dynobj sees on one lands
//! in [`__torajs_class_watch_note`], which raises bits in torajs-rc's
//! class-touched table and clears the watch bit: a raised bit is never
//! cleared, so later writes to the same object have nothing to add. A
//! program the census clears calls neither, links neither, and reads
//! a table that stays zero.
//!
//! A write to prototype `P` of class `T` can change what [[Get]] finds
//! for an instance of every class whose prototype chain passes through
//! `P` (T and the classes below it) and, since a typed call answers by
//! its receiver's static class, for every static class above `T` an
//! instance of `T` can be typed as. So the note raises `T`, each class
//! on `P`'s chain and each class whose chain reaches `P`; a unit class
//! (one prototype per evaluation, none of them in the registry) is
//! raised whenever any class is, and so is one wired after a write
//! (its prototype may sit below the written one); a generic
//! specialization tag follows the class it specializes. An object it
//! cannot place raises every slot. Each answer can only be too wide,
//! which costs a [[Get]], never a wrong method.

use core::ffi::c_void;
use core::sync::atomic::{AtomicU32, Ordering};

use torajs_abi::HEADER_FLAGS_OFF;
use torajs_abi::dynobj::{
    CLASS_TOUCHED_ANY, CLASS_TOUCHED_LEN, CLASS_TOUCHED_PROTO, DYNOBJ_HDR_FLAG_CLASS_WATCH,
};

use super::*;

// a tag past the registry reads the shared last slot
const _: () = assert!(CLASS_TOUCHED_ANY == MAX_CLASSES);

unsafe extern "C" {
    /// torajs-rc `class_touched::CLASS_TOUCHED`.
    static __torajs_class_touched: [AtomicU32; CLASS_TOUCHED_LEN];
    fn __torajs_dynobj_get_tag(obj: *const c_void, key: *const u8) -> u64;
    fn __torajs_dynobj_get_value(obj: *const c_void, key: *const u8) -> u64;
    fn __torajs_dynobj_delete(obj: *mut c_void, key: *const c_void) -> i32;
    /// torajs-rc `class_touched` — raise the watch bit of `cell` and
    /// send its user writes to `note`.
    fn __torajs_class_watch_arm(cell: *mut c_void, note: usize);
}

/// A chain longer than this is no class chain a program declared; the
/// walk stops there.
const MAX_CHAIN: usize = 4096;

/// Watch prototype `proto_anyv` of class `tag`, just minted: its first
/// user write from here on reaches [`__torajs_class_watch_note`]. The
/// prologue calls this before `__torajs_anyv_proto_register` or
/// `__torajs_class_unit_wire` for the same prototype, whatever the
/// tag: a class past the registry is watched as well, and its note
/// raises every slot.
///
/// # Safety
/// `proto_anyv` is any AnyValue word; a cell is live; runs on the JS
/// thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_class_watch(tag: i64, proto_anyv: u64) {
    if !is_cell_imm(proto_anyv)
        || unsafe { heap_type_tag(proto_anyv as *const c_void) } != TAG_DYNOBJ
    {
        return;
    }
    let note: unsafe extern "C" fn(*mut c_void) = __torajs_class_watch_note;
    unsafe { __torajs_class_watch_arm(proto_anyv as *mut c_void, note as usize) };
    // SAFETY: an atomic table; no reference outlives the read.
    let any = unsafe { &__torajs_class_touched[CLASS_TOUCHED_ANY] };
    if any.load(Ordering::Relaxed) & CLASS_TOUCHED_PROTO != 0
        && (1..MAX_CLASSES as i64).contains(&tag)
    {
        // a prototype written before this evaluation: the class may
        // sit below it, and the note that raised the others could not
        // see a class not yet wired
        let mut marks = Marks::new();
        marks.raise(tag as usize, CLASS_TOUCHED_PROTO);
        marks.raise_specializations(CLASS_TOUCHED_PROTO);
    }
}

/// Delete `key` from class object `cell` as the class's own
/// definition does (a computed member moves the rows declared after
/// it behind it): no user write, so the watch stays as it was.
///
/// # Safety
/// `cell` is a live dynobj cell; `key` a live Str or Symbol cell.
pub(super) unsafe fn own_delete(cell: *mut c_void, key: *const c_void) {
    let flags = unsafe { cell.cast::<u8>().add(HEADER_FLAGS_OFF).cast::<u16>() };
    let watched = unsafe { *flags } & DYNOBJ_HDR_FLAG_CLASS_WATCH;
    unsafe {
        *flags &= !DYNOBJ_HDR_FLAG_CLASS_WATCH;
        __torajs_dynobj_delete(cell, key);
        *flags |= watched;
    }
}

/// The first user write reached watched class object `obj` (torajs-
/// dynobj's set, define and delete kernels, before they change it).
///
/// # Safety
/// `obj` is a live dynobj cell; runs on the JS thread.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_class_watch_note(obj: *mut c_void) {
    let flags = unsafe { obj.cast::<u8>().add(HEADER_FLAGS_OFF).cast::<u16>() };
    unsafe { *flags &= !DYNOBJ_HDR_FLAG_CLASS_WATCH };
    let mut marks = Marks::new();
    match unsafe { proto_tag(obj) } {
        Some(tag) => unsafe { marks.raise_proto_line(obj, tag) },
        None => marks.raise_all(CLASS_TOUCHED_PROTO),
    }
}

/// The classes one note raised, so that their generic specializations
/// follow them.
struct Marks {
    raised: [bool; MAX_CLASSES],
}

impl Marks {
    fn new() -> Self {
        Marks {
            raised: [false; MAX_CLASSES],
        }
    }

    fn raise(&mut self, tag: usize, bits: u32) {
        self.raised[tag] = true;
        // SAFETY: an atomic table; no reference outlives the call.
        let table = unsafe { &__torajs_class_touched };
        table[tag].fetch_or(bits, Ordering::Relaxed);
        table[CLASS_TOUCHED_ANY].fetch_or(bits, Ordering::Relaxed);
    }

    fn raise_all(&mut self, bits: u32) {
        // SAFETY: as in `raise`.
        let table = unsafe { &__torajs_class_touched };
        for slot in table {
            slot.fetch_or(bits, Ordering::Relaxed);
        }
    }

    /// Prototype `p` of class `tag` changed.
    ///
    /// # Safety
    /// `p` is a live dynobj cell; runs on the JS thread.
    unsafe fn raise_proto_line(&mut self, p: *mut c_void, tag: usize) {
        let bit = CLASS_TOUCHED_PROTO;
        self.raise(tag, bit);
        let key = unsafe { alloc_str_key(crate::reflect::PROTO_SLOT_KEY) };
        // the classes above: each prototype on `p`'s chain
        let mut q = unsafe { parent(p, key) };
        for _ in 0..MAX_CHAIN {
            let Some(cell) = q else { break };
            if let Some(t) = unsafe { proto_tag(cell) } {
                self.raise(t, bit);
            }
            q = unsafe { parent(cell, key) };
        }
        // the classes below: each registered prototype whose chain
        // reaches `p`, and every unit class
        // `u` also keys unit_slot_at and raise, not only the table read
        #[allow(clippy::needless_range_loop)]
        for u in 1..MAX_CLASSES {
            // SAFETY: single-threaded JS runtime, a plain indexed read.
            let pu = unsafe { PROTOS_BY_TAG_IMM[u] };
            if unit::unit_slot_at(u) != 0 || unsafe { chain_reaches(pu, p, key) } {
                self.raise(u, bit);
            }
        }
        unsafe { __torajs_str_drop(key) };
        self.raise_specializations(bit);
    }

    /// Raise each generic specialization tag of a class raised so far.
    fn raise_specializations(&mut self, bits: u32) {
        for t in 1..MAX_CLASSES {
            if let Some(main) = generic_alias::main_tag_of(t as i64)
                && self.raised[main]
            {
                self.raise(t, bits);
            }
        }
    }
}

/// The [[Prototype]] of dynobj `cell` when it is another dynobj cell.
///
/// # Safety
/// `cell` is a live dynobj cell; `key` the live `\0proto` key.
unsafe fn parent(cell: *mut c_void, key: *const u8) -> Option<*mut c_void> {
    let v = unsafe { crate::reflect_proto_set::current_proto(cell, key) };
    (is_cell_imm(v) && unsafe { heap_type_tag(v as *const c_void) } == TAG_DYNOBJ)
        .then_some(v as *mut c_void)
}

/// Whether registered prototype `pu` has `p` on its chain (`pu`
/// itself not counted).
///
/// # Safety
/// `pu` is any AnyValue word; `p` a live cell; `key` the `\0proto` key.
unsafe fn chain_reaches(pu: u64, p: *mut c_void, key: *const u8) -> bool {
    if !is_cell_imm(pu) || unsafe { heap_type_tag(pu as *const c_void) } != TAG_DYNOBJ {
        return false;
    }
    let mut q = unsafe { parent(pu as *mut c_void, key) };
    for _ in 0..MAX_CHAIN {
        match q {
            Some(cell) if cell == p => return true,
            Some(cell) => q = unsafe { parent(cell, key) },
            None => return false,
        }
    }
    false
}

/// The class whose prototype `p` is: a registered one, or a unit
/// class's evaluation, found through its own `constructor` entry.
///
/// # Safety
/// `p` is a live dynobj cell; runs on the JS thread.
unsafe fn proto_tag(p: *mut c_void) -> Option<usize> {
    if let Some(t) = registry_index(p, |i| unsafe { PROTOS_BY_TAG_IMM[i] }) {
        return Some(t);
    }
    let key = unsafe { alloc_str_key(b"constructor") };
    let (t, v) = unsafe {
        let r = (
            __torajs_dynobj_get_tag(p, key.cast_const()),
            __torajs_dynobj_get_value(p, key.cast_const()),
        );
        __torajs_str_drop(key);
        r
    };
    if t != ANY_HEAP as u64 || !is_cell_imm(v) {
        return None;
    }
    let ctor = v as *mut c_void;
    // the constructor's `prototype` must lead back here: an object
    // that merely holds a class in `constructor` is no prototype of it
    let tag = unsafe { ctor_tag(ctor) }?;
    (unsafe { unit::unit_class_prototype(v) } == p as u64).then_some(tag)
}

/// The class class-constructor object `c` is.
///
/// # Safety
/// `c` is a live heap cell; runs on the JS thread.
unsafe fn ctor_tag(c: *mut c_void) -> Option<usize> {
    if let Some(t) = registry_index(c, |i| unsafe { CLASSES_BY_TAG_IMM[i] }) {
        return Some(t);
    }
    let tag = unsafe { unit::__torajs_class_unit_tag_of(c) };
    (tag >= 0).then_some(tag as usize)
}

/// The registry index whose slot (`slot(i)`) holds `cell`.
fn registry_index(cell: *mut c_void, slot: impl Fn(usize) -> u64) -> Option<usize> {
    (1..MAX_CLASSES).find(|&i| slot(i) == cell as u64)
}
