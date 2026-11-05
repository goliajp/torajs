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
//! singleton, and one probe of it otherwise; telling such a plain
//! descriptor apart reads its header and one own probe, so the common
//! case calls none of the generic kernels.

use core::ffi::c_void;
use core::sync::atomic::{AtomicPtr, Ordering};

use crate::layout::{DYNOBJ_HDR_FLAG_NULL_PROTO, TAG_DYNOBJ, TAG_OBJ, TAG_PROXY};
use crate::nanbox;
use crate::probe::probe;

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
    /// for a shape with no registered class (its prototype is the
    /// Object root).
    fn __torajs_obj_proto_borrowed(cell: *const c_void) -> u64;
    /// torajs-rc — the builtin-proto registry: a slot's singleton
    /// without minting it, the slot a cell is the singleton of (-1 for
    /// none), and whether a slot's entries changed after its mint.
    fn __torajs_peek_builtin_prototype(tag: i64) -> *mut c_void;
    fn __torajs_builtin_proto_tag_of(p: *const c_void) -> i64;
    fn __torajs_singleton_touched(tag: i64) -> i64;
}

/// `torajs-meta::reflect::PROTO_SLOT_KEY` — a dynobj's user
/// [[Prototype]] link entry.
const PROTO_SLOT_KEY: &str = "\0proto";

/// Mirror of `torajs_rc::builtin_proto::OBJECT_PROTO_TAG`.
const OBJECT_PROTO_TAG: i64 = 1;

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
    /// a null prototype
    Nothing,
    /// %Object.prototype% (the dynobj singleton) and nothing else
    Root(*const c_void),
    /// anything else: a user or builtin prototype, or a Proxy
    Chain,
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

/// What a descriptor whose prototype is %Object.prototype% inherits.
unsafe fn root_face() -> Inherit {
    let root = unsafe { __torajs_peek_builtin_prototype(OBJECT_PROTO_TAG) };
    // a root never written to holds what its mint installed, none of
    // which is a descriptor field name
    if root.is_null() || unsafe { __torajs_singleton_touched(OBJECT_PROTO_TAG) } == 0 {
        Inherit::Nothing
    } else {
        Inherit::Root(root)
    }
}

/// Classify the chain above `desc` once per descriptor.
///
/// # Safety
/// `desc` is a live heap cell; `recv` is its box.
unsafe fn inherit_face(desc: *const c_void, recv: u64) -> Inherit {
    let hdr = desc.cast::<u8>();
    match unsafe { hdr.add(4).cast::<u16>().read() } {
        // a Proxy's [[GetPrototypeOf]] is a trap; §6.2.6.5 never calls it
        TAG_PROXY => Inherit::Chain,
        TAG_DYNOBJ => {
            if unsafe { hdr.add(6).cast::<u16>().read() } & DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
                return Inherit::Nothing;
            }
            let link = FakeStrKey::new(PROTO_SLOT_KEY);
            if unsafe { probe(desc, (&raw const link).cast()) }.found
                || unsafe { __torajs_builtin_proto_tag_of(desc) } >= 0
            {
                return Inherit::Chain;
            }
            unsafe { root_face() }
        }
        TAG_OBJ if unsafe { __torajs_obj_proto_borrowed(desc) } == 0 => unsafe { root_face() },
        _ => {
            let proto = unsafe { __torajs_anyv_get_proto_of_any(recv) };
            let cell = nanbox::cell_ptr(proto) as *mut c_void;
            if cell.is_null() {
                return Inherit::Nothing;
            }
            // the descriptor still holds its prototype, so this never frees
            unsafe { __torajs_value_drop_heap(cell) };
            let root = unsafe { __torajs_peek_builtin_prototype(OBJECT_PROTO_TAG) };
            if core::ptr::eq(cell, root) {
                unsafe { root_face() }
            } else {
                Inherit::Chain
            }
        }
    }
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
            None => match inherit {
                Inherit::Nothing => None,
                Inherit::Root(root) => {
                    let probe_key = FakeStrKey::new(name);
                    let pr = unsafe { probe(root, (&raw const probe_key).cast()) };
                    if pr.found {
                        unsafe { chain_field(recv, i) }
                    } else {
                        None
                    }
                }
                Inherit::Chain => unsafe { chain_field(recv, i) },
            },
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
