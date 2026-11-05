//! §6.2.6.5 ToPropertyDescriptor — reading the six fields off the
//! descriptor object. Each field is `HasProperty` then `Get`, so a
//! field the descriptor does not own is still read off its prototype
//! chain (`Object.prototype.value = v; defineProperty(o, k, Math)`).
//!
//! The own store answers first, inline. Past it the chain belongs to
//! the generic kernels (`in` and the receiver-aware member read),
//! entered only when the chain can hold the name. A descriptor whose
//! prototype is %Object.prototype% (every plain object, typed or not)
//! inherits nothing while the program has not written to that
//! singleton, and what one pass over its keys finds otherwise; a class
//! instance whose class declares no methods or accessors adds a pass
//! over its class prototype's keys. Telling these apart reads header
//! bits and the class's layout row, so the common case calls none of
//! the generic kernels.
//!
//! Only a program that defines from a runtime descriptor links any of
//! this; the classification costs each such define a few header reads
//! and at most three registry calls.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::layout::{
    DYNOBJ_HDR_FLAG_NULL_PROTO, DYNOBJ_HDR_FLAG_PROTO_LINK, DYNOBJ_KEY_HOLE, TAG_DYNOBJ, TAG_OBJ,
    TAG_PROXY,
};
use crate::nanbox;
use crate::probe::{bucket_key_ptr, entries, entries_len, key_str_bytes, probe};
use crate::proto_chain::PROTO_SLOT_KEY;

use super::{
    __torajs_throw_check, __torajs_value_drop_heap, DescStore, FakeStrKey, desc_field,
    release_desc_field,
};

unsafe extern "C" {
    /// torajs-str — a fresh Latin-1 Str at rc = 1.
    fn __torajs_str_alloc_latin1(src: *const u8, len: i64) -> *mut u8;
    /// torajs-rc — §7.3.11 HasProperty over a boxed object, the whole
    /// chain (a Proxy's `has` trap included).
    fn __torajs_in_op_any_str(v: i64, key: *const u8) -> bool;
    /// torajs-anyvalue — §10.1.8.1 [[Get]]; the answer is OWNED.
    fn __torajs_any_member_get_with_receiver(target: u64, key: *const c_void, receiver: u64)
    -> u64;
    /// torajs-meta — `Object.getPrototypeOf`; the answer is OWNED.
    fn __torajs_anyv_get_proto_of_any(v: u64) -> u64;
    /// torajs-meta — a `Tag::Obj` cell's [[Prototype]], borrowed; 0
    /// for a shape with no registered class, and for a class whose
    /// registration the link judgment assumed away.
    fn __torajs_obj_chain_proto(cell: *const c_void) -> u64;
    /// torajs-structmeta — what a class tag's layout row says its
    /// instances can inherit (`PROTO_FACE_*`).
    fn __torajs_struct_row_proto_face(class_tag: u32) -> u32;
    /// torajs-rc — the builtin-proto registry: a slot's singleton
    /// without minting it, the slot a cell is the singleton of (-1 for
    /// none), and whether a slot's entries changed after its mint.
    fn __torajs_peek_builtin_prototype(tag: i64) -> *mut c_void;
    fn __torajs_builtin_proto_tag_of(p: *const c_void) -> i64;
    fn __torajs_singleton_touched(tag: i64) -> i64;
}

const OBJECT_PROTO_TAG: i64 = crate::delete::OBJECT_PROTO_TAG as i64;

/// `Tag::Obj` header flag: the instance was re-parented.
const FLAG_OBJ_USER_PROTO: u16 = torajs_abi::FLAG_OBJ_USER_PROTO;

/// Class tag of a `Tag::Obj` cell (u32 at +8).
const OBJ_CLASS_TAG_OFF: usize = 8;

/// Mirrors of `torajs_structmeta::PROTO_FACE_ANON` / `_MEMBERS`.
const PROTO_FACE_ANON: u32 = 1;
const PROTO_FACE_MEMBERS: u32 = 3;

/// The fields in §6.2.6.5's read order (steps 3 to 14).
const FIELDS: [&str; 6] = [
    "enumerable",
    "configurable",
    "value",
    "writable",
    "get",
    "set",
];
pub(super) const ENUMERABLE: usize = 0;
pub(super) const CONFIGURABLE: usize = 1;
pub(super) const VALUE: usize = 2;
pub(super) const WRITABLE: usize = 3;
pub(super) const GET: usize = 4;
pub(super) const SET: usize = 5;

/// Str key cells for [`FIELDS`], minted on first use and held for the
/// life of the process.
static KEYS: [AtomicPtr<c_void>; 6] = [const { AtomicPtr::new(core::ptr::null_mut()) }; 6];

/// What lies past the descriptor's own store.
#[derive(Clone, Copy)]
enum Inherit {
    /// a chain of plain objects ending at %Object.prototype% or null,
    /// at most a class prototype and the root: bit `i` set when one of
    /// them may own field `i`
    Fields(u8),
    /// anything else: a user or builtin prototype, or a Proxy
    Chain,
}

/// Every field bit.
const ALL_FIELDS: u8 = (1 << FIELDS.len()) - 1;

/// The fields the dynobj `obj` may own: one pass over a small object's
/// keys, every field for a large one or a key stored two bytes wide.
///
/// # Safety
/// `obj` is a live dynobj.
unsafe fn field_mask(obj: *const c_void) -> u8 {
    let len = unsafe { entries_len(obj) } as usize;
    if len > 8 {
        return ALL_FIELDS;
    }
    let ent = unsafe { entries(obj) };
    let mut mask = 0;
    for e in 0..len {
        let tagged = unsafe { (*ent.add(e)).key_ptr_tagged };
        if tagged == DYNOBJ_KEY_HOLE {
            continue;
        }
        let Some((p, n, latin1)) = (unsafe { key_str_bytes(bucket_key_ptr(tagged)) }) else {
            continue;
        };
        if !latin1 {
            return ALL_FIELDS;
        }
        let key = unsafe { core::slice::from_raw_parts(p, n as usize) };
        // first byte and length tell the six names apart
        let i = match (key.first(), key.len()) {
            (Some(b'e'), 10) => ENUMERABLE,
            (Some(b'c'), 12) => CONFIGURABLE,
            (Some(b'v'), 5) => VALUE,
            (Some(b'w'), 8) => WRITABLE,
            (Some(b'g'), 3) => GET,
            (Some(b's'), 3) => SET,
            _ => continue,
        };
        if key == FIELDS[i].as_bytes() {
            mask |= 1 << i;
        }
    }
    mask
}

/// Each field as `(anyv, owned)`, `None` when absent. `owned` marks a
/// getter product whose reference the consumer takes or drops; a data
/// field read off the own store is a borrow.
pub(super) struct DescFields(pub(super) [Option<(u64, bool)>; 6]);

impl DescFields {
    /// Take field `i` out, leaving it absent.
    pub(super) fn take(&mut self, i: usize) -> Option<(u64, bool)> {
        self.0[i].take()
    }

    pub(super) fn has(&self, i: usize) -> bool {
        self.0[i].is_some()
    }

    /// Drop every field still held.
    pub(super) unsafe fn release(&mut self) {
        for f in self.0.iter_mut() {
            if let Some((v, o)) = f.take() {
                unsafe { release_desc_field(v, o) };
            }
        }
    }
}

/// The Str key cell for field `i`.
unsafe fn field_key(i: usize) -> *const c_void {
    let k = KEYS[i].load(Ordering::Acquire);
    if !k.is_null() {
        return k;
    }
    let name = FIELDS[i];
    let fresh = unsafe { __torajs_str_alloc_latin1(name.as_ptr(), name.len() as i64) }.cast();
    match KEYS[i].compare_exchange(
        core::ptr::null_mut(),
        fresh,
        Ordering::AcqRel,
        Ordering::Acquire,
    ) {
        Ok(_) => fresh,
        Err(won) => {
            unsafe { __torajs_value_drop_heap(fresh) };
            won
        }
    }
}

/// The fields an object inheriting from %Object.prototype% may find
/// there: none while it is unminted or never written to (it then holds
/// what its mint installed, none of which is a descriptor field name).
unsafe fn root_mask() -> u8 {
    // an unminted singleton reads untouched
    if unsafe { __torajs_singleton_touched(OBJECT_PROTO_TAG) } == 0 {
        return 0;
    }
    let root = unsafe { __torajs_peek_builtin_prototype(OBJECT_PROTO_TAG) };
    if root.is_null() {
        0
    } else {
        unsafe { field_mask(root) }
    }
}

/// Header flags of a live cell.
unsafe fn hdr_flags(cell: *const c_void) -> u16 {
    unsafe { cell.cast::<u8>().add(6).cast::<u16>().read() }
}

/// The fields the dynobj `obj` may inherit when its chain is the
/// ordinary one: none for a null prototype, else the root's. `None`
/// when it has a [[Prototype]] link of its own or is a builtin
/// prototype.
unsafe fn past_dynobj(obj: *const c_void) -> Option<u8> {
    let flags = unsafe { hdr_flags(obj) };
    if flags & DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
        return Some(0);
    }
    // a clear bit proves the link entry was never written
    if flags & DYNOBJ_HDR_FLAG_PROTO_LINK != 0 && unsafe { owns(obj, PROTO_SLOT_KEY) } {
        return None;
    }
    if unsafe { __torajs_builtin_proto_tag_of(obj) } >= 0 {
        return None;
    }
    Some(unsafe { root_mask() })
}

/// The chain above a struct descriptor.
///
/// # Safety
/// `desc` is a live `Tag::Obj` cell.
unsafe fn struct_face(desc: *const c_void) -> Inherit {
    if unsafe { hdr_flags(desc) } & FLAG_OBJ_USER_PROTO != 0 {
        return Inherit::Chain;
    }
    let tag = unsafe {
        desc.cast::<u8>()
            .add(OBJ_CLASS_TAG_OFF)
            .cast::<u32>()
            .read()
    };
    match unsafe { __torajs_struct_row_proto_face(tag) } {
        // an object literal's shape: no class, no registry entry
        PROTO_FACE_ANON => return Inherit::Fields(unsafe { root_mask() }),
        // methods and accessor halves are prototype members the
        // class's member table answers, whether or not it registered
        PROTO_FACE_MEMBERS => return Inherit::Chain,
        _ => {}
    }
    let p = unsafe { __torajs_obj_chain_proto(desc) };
    if p == 0 {
        return Inherit::Fields(unsafe { root_mask() });
    }
    let cell = nanbox::cell_ptr(p) as *const c_void;
    if cell.is_null() || unsafe { cell.cast::<u8>().add(4).cast::<u16>().read() } != TAG_DYNOBJ {
        return Inherit::Chain;
    }
    match unsafe { past_dynobj(cell) } {
        Some(past) => Inherit::Fields(unsafe { field_mask(cell) } | past),
        None => Inherit::Chain,
    }
}

/// Classify the chain above `desc` once per descriptor.
///
/// # Safety
/// `desc` is a live heap cell; `recv` is its box.
unsafe fn inherit_face(desc: *const c_void, recv: u64) -> Inherit {
    match unsafe { desc.cast::<u8>().add(4).cast::<u16>().read() } {
        // a Proxy's [[GetPrototypeOf]] is a trap; §6.2.6.5 never calls it
        TAG_PROXY => Inherit::Chain,
        TAG_DYNOBJ => match unsafe { past_dynobj(desc) } {
            Some(past) => Inherit::Fields(past),
            None => Inherit::Chain,
        },
        TAG_OBJ => unsafe { struct_face(desc) },
        _ => {
            let proto = unsafe { __torajs_anyv_get_proto_of_any(recv) };
            let cell = nanbox::cell_ptr(proto) as *mut c_void;
            if cell.is_null() {
                return Inherit::Fields(0);
            }
            // the descriptor still holds its prototype, so this never frees
            unsafe { __torajs_value_drop_heap(cell) };
            let root = unsafe { __torajs_peek_builtin_prototype(OBJECT_PROTO_TAG) };
            if core::ptr::eq(cell, root) {
                Inherit::Fields(unsafe { root_mask() })
            } else {
                Inherit::Chain
            }
        }
    }
}

/// Whether the dynobj `obj` has an own entry `name`.
unsafe fn owns(obj: *const c_void, name: &str) -> bool {
    let key = FakeStrKey::new(name);
    unsafe { probe(obj, (&raw const key).cast()) }.found
}

/// HasProperty + Get of field `i` through the generic kernels.
unsafe fn chain_field(recv: u64, i: usize) -> Option<(u64, bool)> {
    let key = unsafe { field_key(i) };
    if !unsafe { __torajs_in_op_any_str(recv as i64, key.cast()) } {
        return None;
    }
    Some((
        unsafe { __torajs_any_member_get_with_receiver(recv, key, recv) },
        true,
    ))
}

/// Read every field in §6.2.6.5 order. `Err` when a read threw (a
/// getter, a Proxy trap); the fields read before it are released.
///
/// # Safety
/// `desc` is a live heap cell; `store` is its own store.
pub(super) unsafe fn read_fields(
    desc: *const c_void,
    store: Option<DescStore>,
) -> Result<DescFields, ()> {
    // a heap cell boxes as its own address (`nanbox::cell_ptr`)
    let recv = desc as u64;
    let inherit = unsafe { inherit_face(desc, recv) };
    let mut out = DescFields([None; 6]);
    for (i, name) in FIELDS.iter().enumerate() {
        let own = match store {
            Some(s) => unsafe { desc_field(s, name) },
            None => None,
        };
        let field = match own {
            Some(raw) => unsafe { own_get(recv, raw) },
            None => {
                let inherited = match inherit {
                    // a set bit only says the name is there to ask for
                    Inherit::Fields(mask) => mask & (1 << i) != 0,
                    Inherit::Chain => true,
                };
                if inherited {
                    unsafe { chain_field(recv, i) }
                } else {
                    None
                }
            }
        };
        out.0[i] = field;
        // only a getter or a trap can have thrown
        if (matches!(field, Some((_, true))) || matches!(inherit, Inherit::Chain))
            && unsafe { __torajs_throw_check() } != 0
        {
            unsafe { out.release() };
            return Err(());
        }
    }
    Ok(out)
}

/// [[Get]] of an own field: a data field is a borrow, an accessor
/// field runs its getter against the descriptor.
unsafe fn own_get(recv: u64, raw: u64) -> Option<(u64, bool)> {
    if unsafe { crate::accessor::value_is_accessor(raw) } {
        let pair = nanbox::cell_ptr(raw) as *const c_void;
        let v = unsafe { crate::accessor::__torajs_accessor_invoke_getter(pair, recv) };
        return Some((v, true));
    }
    Some((raw, false))
}
