//! Numeric-key reads through dynobj own-property bags and prototype
//! chains: the decimal spelling of the index probes each host in turn.

use core::ffi::c_void;

use super::dec_key::i64_dec;
use super::layout_mirrors::INDEX_ANY_ACCESSOR_TAG;
use super::{
    __torajs_accessor_invoke_getter, __torajs_any_index_get, __torajs_dynobj_get_tag,
    __torajs_dynobj_get_value, __torajs_dynobj_has, __torajs_str_alloc, __torajs_str_drop,
};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED, as_void_ptr};
use torajs_rc::Tag;

/// §10.1.8.1 for a cell whose ordinary own properties live in a bag
/// at `props_off`: the bag's own entry, then the family prototype and
/// its chain. The cell is the receiver throughout, so a getter sees it
/// as `this` and the family prototype is not skipped.
pub(crate) unsafe fn bag_cell_index_get(recv: AnyValue, props_off: usize, idx: i64) -> AnyValue {
    let cell = as_void_ptr(recv);
    let props = unsafe { (cell.cast::<u8>().add(props_off) as *const u64).read() } as *mut c_void;
    if !props.is_null()
        && let Some(own) = unsafe { dynobj_index_own(props, idx, cell) }
    {
        return own;
    }
    unsafe { family_proto_index_get(recv, idx) }
}

/// The receiver's family prototype (`recv_proto_family` row space)
/// read under the decimal spelling of `idx`, with the receiver cell
/// as `this`; undefined for a family-less receiver.
pub(super) unsafe fn family_proto_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    let family = crate::method_value::family::recv_proto_family(recv);
    if family < 0 {
        return VALUE_UNDEFINED;
    }
    let proto = unsafe { torajs_rc::builtin_proto::__torajs_get_builtin_prototype(family) };
    if proto.is_null() {
        return VALUE_UNDEFINED;
    }
    unsafe { dynobj_index_get(proto, idx, as_void_ptr(recv)) }
}

/// `Tag::DynObj` get arm — decimal-stringify the key and probe own
/// properties (same borrow-then-own shape as the `"length"` probe
/// below); an accessor entry's getter answers its owned result. An
/// own miss continues per §10.1.8.1 OrdinaryGet step 3: the user
/// [[Prototype]] chain first (dynobj parents, the
/// member_get knife-2 shape), then the %Object.prototype% singleton
/// digit-key face — which is how test262 installs inherited index
/// props for the array-like generics. `recv` is the [[Get]] receiver a
/// getter sees as `this`; it is `obj` unless the walk starts at a bag
/// or prototype on behalf of another cell.
pub(super) unsafe fn dynobj_index_get(obj: *mut c_void, idx: i64, recv: *mut c_void) -> AnyValue {
    let mut buf = [0u8; 20];
    let (start, len) = i64_dec(&mut buf, idx);
    unsafe {
        let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
        let mut host = obj as *const c_void;
        let r = loop {
            if let Some(v) = dynobj_index_entry(host, key as *const c_void, recv) {
                break v;
            }
            // Walk to the parent; a null-proto host ends the chain,
            // an implicit-chain root falls to %Object.prototype%.
            // A non-dynobj parent (`Object.create(arr)`, a constructor
            // whose `prototype` is an array) answers through its own
            // inherent face and chain — the whole [[Get]] of the rest of
            // the walk, which is what §10.1.8.1 step 3 asks for.
            match crate::member_get_own::user_proto_cell(host) {
                Some(parent)
                    if (parent as *const u8).add(4).cast::<u16>().read() == Tag::DynObj as u16 =>
                {
                    host = parent as *const c_void;
                }
                Some(parent) => break __torajs_any_index_get(parent, idx),
                None => {
                    let flags = host.cast::<u8>().add(6).cast::<u16>().read();
                    if flags & crate::member_get_own::DYNOBJ_HDR_FLAG_NULL_PROTO != 0 {
                        break VALUE_UNDEFINED;
                    }
                    let proto = torajs_rc::builtin_proto::__torajs_get_builtin_prototype(
                        torajs_rc::builtin_proto::OBJECT_PROTO_TAG as i64,
                    );
                    if proto.is_null() || core::ptr::eq(proto.cast(), host) {
                        break VALUE_UNDEFINED;
                    }
                    break dynobj_index_entry(proto as *const c_void, key as *const c_void, recv)
                        .unwrap_or(VALUE_UNDEFINED);
                }
            }
        };
        __torajs_str_drop(key as *mut c_void);
        r
    }
}

/// Own-only digit-key probe over one dynobj host (key minted here) —
/// the wrapper expando read, which must NOT walk a chain of its own:
/// the dict is storage, not a spec object, and the receiver's real
/// chain (wrapper prototype → %Object.prototype%) is the caller's
/// next step. `recv` is the receiver a getter sees as `this`.
pub(super) unsafe fn dynobj_index_own(
    obj: *mut c_void,
    idx: i64,
    recv: *mut c_void,
) -> Option<AnyValue> {
    let mut buf = [0u8; 20];
    let (start, len) = i64_dec(&mut buf, idx);
    unsafe {
        let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
        let r = dynobj_index_entry(obj as *const c_void, key as *const c_void, recv);
        __torajs_str_drop(key as *mut c_void);
        r
    }
}

/// One-host own probe for the digit key: `None` = truly absent (the
/// has probe disambiguates an own entry STORING undefined, which
/// shadows the chain per the own-undefined-shadow family). Accessor
/// entries invoke with the ORIGINAL receiver per §10.1.8.1 [[Get]].
pub(crate) unsafe fn dynobj_index_entry(
    host: *const c_void,
    key: *const c_void,
    recv: *mut c_void,
) -> Option<AnyValue> {
    unsafe {
        let dtag = __torajs_dynobj_get_tag(host, key);
        if dtag == INDEX_ANY_ACCESSOR_TAG {
            let dval = __torajs_dynobj_get_value(host, key);
            return Some(__torajs_accessor_invoke_getter(
                dval as *const c_void,
                crate::nanbox_encode::__torajs_anyv_box_from_pair(4, recv as i64),
            ));
        }
        if dtag == 5 && __torajs_dynobj_has(host, key) == 0 {
            return None;
        }
        let dval = __torajs_dynobj_get_value(host, key);
        // The probe pair is a borrow — the returned box owns its own
        // reference.
        crate::payload_rc_inc(dtag as i64, dval as i64);
        Some(crate::nanbox_encode::__torajs_anyv_box_from_pair(
            dtag as i64,
            dval as i64,
        ))
    }
}

/// `recv[idx]` through the decimal spelling of `idx`, by the probe a
/// string key takes.
pub(super) unsafe fn named_index_get(recv: AnyValue, idx: i64) -> AnyValue {
    let mut buf = [0u8; 20];
    let (start, len) = i64_dec(&mut buf, idx);
    unsafe {
        let key = __torajs_str_alloc(buf[start..].as_ptr(), len as i64);
        let out = crate::index_any_keyed::probe_key_cell(recv, key as *const c_void);
        __torajs_str_drop(key as *mut c_void);
        out
    }
}
