//! §6.1.7 symbol-keyed member writes — the `o[sym] = v` lane.
//!
//! Twin of the read lane in [`crate::member_get_symbol`], and split
//! from [`crate::member_set`] for the same reason: every receiver arm
//! there is guarded by NAME tests — `key_is(key, "lastIndex")`,
//! `"name"` / `"length"` readonly refusals, a builtin ctor's
//! non-writable `prototype`, the Symbol constructor's well-known
//! statics, `length` resize, canonical-index element routing, the
//! Annex B `__proto__` setter. None of them can apply to a symbol key,
//! and each would read Str payload offsets off a 16-byte Symbol cell.
//!
//! What IS shared is the part that does not care how a key is spelled:
//! §10.1.9.2's prototype-chain consult on an own miss, via
//! [`crate::member_set::inherited_set_handled`]. An own hit needs no
//! special handling either — `__torajs_dynobj_set` already dispatches
//! an accessor entry's setter and refuses a non-writable data entry.
//!
//! So the whole lane is: find the receiver's property dict (allocating
//! the in-layout expando on first write), consult the chain on a miss,
//! then write. A receiver with nowhere to put a property — a
//! primitive, or a static-layout struct cell, which cannot grow
//! through `any` yet — rejects exactly as the string lane does.

use core::ffi::c_void;

use torajs_rc::Tag;

use crate::member_set::{drop_payload, dynobj_set_flavored, inherited_set_handled};
use crate::nanbox::AnyValue;
use crate::nanbox_encode::__torajs_anyv_box_from_pair;

unsafe extern "C" {
    fn __torajs_dynobj_alloc() -> *mut c_void;
    fn __torajs_dynobj_has(obj: *const c_void, key: *const c_void) -> i32;
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
}

/// `torajs_dynobj::layout::CELL_PROPS_OFF` mirror — Arr / Closure keep
/// their expando dict in the same `+24` slot.
const CELL_PROPS_OFF: usize = torajs_abi::closure::PROPS_OFF;

/// The in-layout expando-dict slot for a shape that carries one, or
/// `None` for a shape that cannot hold a symbol-keyed property.
pub(crate) fn props_slot_off(cell_tag: u16) -> Option<usize> {
    // An array is the one shape this lane and the string lane
    // disagree about: a symbol key never collides with the index
    // domain, so it lands in the +24 bag directly, while the string
    // lane must go through the `arrprops_*` kernels that own that
    // domain. Every other shape reads the one shared table
    // (`member_get_layout::expando_props_off`), which is also what
    // both get channels probe — so a shape that grows a bag becomes
    // symbol-keyable in the same line that makes it name-keyable.
    if cell_tag == Tag::Arr as u16 {
        return Some(CELL_PROPS_OFF);
    }
    crate::member_get_layout::expando_props_off(cell_tag)
}

/// `o[sym] = v`. Returns without writing (releasing the value stake and
/// recording a TypeError) when the receiver has nowhere to hold a
/// property.
///
/// # Safety
/// `recv_slot` points at a live AnyValue slot the caller owns; `ptr` is
/// the live cell `recv` boxes and `cell_tag` its `type_tag`; `key` is a
/// live Symbol cell; `(tag, value)` carries the caller's +1 on heap
/// payloads.
// the list is the member-set extern's own argument legs
#[allow(clippy::too_many_arguments)]
pub(crate) unsafe fn symbol_member_set(
    recv_slot: *mut AnyValue,
    recv: AnyValue,
    ptr: *mut c_void,
    cell_tag: u16,
    key: *mut c_void,
    tag: u64,
    value: u64,
    throw_on_refusal: bool,
) -> i64 {
    unsafe {
        if cell_tag == Tag::DynObj as u16 {
            if __torajs_dynobj_has(ptr, key as *const c_void) == 0
                && let Some(handled) =
                    inherited_set_handled(ptr, recv, key, tag, value, throw_on_refusal)
            {
                return handled;
            }
            let mut obj = ptr;
            let wrote = dynobj_set_flavored(&mut obj, key, tag, value, throw_on_refusal);
            if obj != ptr {
                // Relocated block — the NaN-box cell encoding is the
                // pointer bits; transfer, no rc traffic (same object
                // identity, moved storage).
                *recv_slot = __torajs_anyv_box_from_pair(4, obj as i64);
            }
            return wrote;
        }
        let Some(off) = props_slot_off(cell_tag) else {
            // A primitive receiver's write is discarded per §10.1.9,
            // and a static-layout struct cell cannot grow through
            // `any` yet — the string lane's boundary TypeError.
            drop_payload(tag, value);
            if throw_on_refusal {
                __torajs_throw_type_error(
                    c"cannot set a symbol-keyed property on this value".as_ptr(),
                );
            }
            return 0;
        };
        bag_write(ptr, cell_tag, off, key, tag, value, throw_on_refusal)
    }
}

/// One write into a cell's in-layout expando bag, allocating the bag
/// on first use. Shared with [`crate::member_set_own_face`], which
/// needs the same store for a name key.
///
/// # Safety
/// `ptr` is a live cell whose `type_tag` is `cell_tag` and whose
/// layout carries a props slot at `off`; `key` is a live key cell;
/// `(tag, value)` carries the caller's +1 on heap payloads.
pub(crate) unsafe fn bag_write(
    ptr: *mut c_void,
    cell_tag: u16,
    off: usize,
    key: *mut c_void,
    tag: u64,
    value: u64,
    throw_on_refusal: bool,
) -> i64 {
    unsafe {
        let props_slot = ptr.cast::<u8>().add(off) as *mut u64;
        let mut props = *props_slot as *mut c_void;
        let first = props.is_null();
        // §10.1.9.2 step 2.b — the cell owns the [[Extensible]] bit,
        // the bag does not; a symbol key was the one spelling that
        // reached the bag without asking (`xs[Symbol()] = 1` on a
        // frozen array wrote).
        let present = !first && __torajs_dynobj_has(props, key as *const c_void) != 0;
        if crate::member_set_closure::refuse_new_key_non_extensible(
            ptr,
            present,
            tag,
            value,
            throw_on_refusal,
        ) {
            return 0;
        }
        if first {
            props = __torajs_dynobj_alloc();
        }
        let wrote = dynobj_set_flavored(&mut props, key, tag, value, throw_on_refusal);
        // First-write alloc and resize relocation both land the fresh
        // table back in the slot; the host cell itself never moves.
        // r502 — a struct's / closure's FIRST attach goes through the
        // rc entry its drop seams are guarded on (a resize is not an
        // attach).
        if first && cell_tag == Tag::Obj as u16 {
            torajs_rc::obj_entry::__torajs_obj_props_attach(ptr.cast::<u8>(), props);
        } else if first && cell_tag == Tag::Closure as u16 {
            torajs_rc::closure_entry::__torajs_closure_props_attach(ptr.cast::<u8>(), props);
        } else {
            *props_slot = props as u64;
        }
        wrote
    }
}
