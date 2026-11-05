//! Builtin `<Ctor>.prototype` singleton faces — support / own /
//! accessor probes + the extern method-value & gOPD cells
//! (split from `method_support.rs`, file-size limit; RFC
//! 20260713-array-proto-residual blade 2 grew the alias face past
//! 500). The per-receiver-shape `*_supports` id tables stay in the
//! parent file — extend the two together.

mod owns;

use owns::proto_tag_supports;
pub(crate) use owns::{proto_tag_family_owns, proto_tag_owns};

use core::ffi::c_void;

use torajs_rc::{
    ANY_METHOD_HAS_OWN_PROPERTY, ANY_METHOD_IS_PROTOTYPE_OF, ANY_METHOD_PROPERTY_IS_ENUMERABLE,
    ANY_METHOD_TO_LOCALE_STRING, ANY_METHOD_TO_STRING, ANY_METHOD_UNKNOWN, ANY_METHOD_VALUE_OF,
};

use crate::method_support::{
    arr_supports, closure_supports, date_supports, map_supports, num_supports, regexp_supports,
    set_supports, str_supports, weakmap_supports, weakref_supports, weakset_supports,
};
use crate::nanbox::{AnyValue, VALUE_UNDEFINED};
use crate::{method_support_proto_alias::proto_cell_key, method_value::REGEXP_PROTO_FAMILY};

unsafe extern "C" {
    /// torajs-dynobj — own-property probe pair ((5, 0) = absent).
    fn __torajs_dynobj_get_tag(obj: *const c_void, key: *const c_void) -> u64;
    fn __torajs_dynobj_get_value(obj: *const c_void, key: *const c_void) -> u64;
    /// torajs-arr — the same pair against an array's side props
    /// (`Array.prototype` is an Arr cell, so its monkey-patches land
    /// there instead of in a dynobj).
    fn __torajs_arrprops_get_tag(arr: *mut c_void, key: *const c_void) -> u64;
    fn __torajs_arrprops_get_value(arr: *mut c_void, key: *const c_void) -> u64;
    /// torajs-dynobj — invoke an accessor pair's getter face
    /// against a receiver (owned AnyValue return).
    fn __torajs_accessor_invoke_getter(pair: *const c_void, recv_anyv: u64) -> u64;
    /// torajs-dynobj / torajs-arr — own-key membership probes for
    /// the chain-face expando check (digit keys and other
    /// non-mid-named singleton entries).
    fn __torajs_dynobj_has(obj: *const c_void, key: *const c_void) -> i32;
    fn __torajs_arrprops_has(arr: *mut c_void, key: *const c_void) -> i32;
    /// torajs-arr — index attribute probe (bit 3 = hole tombstone);
    /// the 刀 5 G3 element-face leg of the chain expando check.
    fn __torajs_arr_index_flags(arr: *const c_void, idx: u64) -> u64;
}

/// Accessor-entry sentinel in the dynobj probe's tag channel —
/// mirror of `method_call_dynobj.rs::ANY_ACCESSOR_TAG`.
const ANY_ACCESSOR_TAG: u64 = torajs_abi::ANY_ACCESSOR_TAG;

/// Offset of the `len` slot in an Array heap block
/// (`torajs_arr::layout::ARR_LEN_OFF`).
const ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;

/// `Array.prototype` is the one builtin prototype backed by an Arr
/// cell (ES §23.1.3) rather than a dynobj.
///
/// # Safety
/// `proto` is a live heap cell.
pub(crate) unsafe fn proto_is_arr(proto: *mut c_void) -> bool {
    // HeapHeader: rc @ +0 (u32), type_tag @ +4 (u16).
    let cell_tag = unsafe { proto.cast::<u8>().add(4).cast::<u16>().read() };
    cell_tag == torajs_rc::Tag::Arr as u16
}

/// The entry table a builtin prototype's non-index own properties
/// live in. Two of the singletons are not ordinary objects and so do
/// not keep their entries in themselves: §23.1.3 makes
/// `Array.prototype` an Array exotic (handled by the `proto_is_arr`
/// branches, which have an index domain to consider as well) and
/// §20.2.3 makes `Function.prototype` a built-in function object,
/// whose entries live in the closure expando like any other
/// function's. Probing the closure cell directly walked `fn_addr` as
/// an entry count.
///
/// # Safety
/// `proto` is a live builtin-prototype singleton cell.
pub(crate) unsafe fn proto_dict(proto: *mut c_void) -> *mut c_void {
    // HeapHeader: type_tag @ +4 (u16); closure expando @ +24.
    let cell_tag = unsafe { proto.cast::<u8>().add(4).cast::<u16>().read() };
    if cell_tag == torajs_rc::Tag::Closure as u16 {
        return unsafe {
            *(proto
                .cast::<u8>()
                .add(crate::member_get_layout::CLOSURE_PROPS_OFF)
                as *const *mut c_void)
        };
    }
    proto
}

/// Own-property probe pair against a builtin prototype, whichever
/// cell shape backs it — `Array.prototype` is an Arr (ES §23.1.3),
/// the rest are dynobjs. Reading an Arr through the dynobj probe
/// would walk an entry table that isn't there.
pub(crate) unsafe fn proto_own_probe(proto: *mut c_void, key: *const c_void) -> (i64, i64) {
    let is_arr = unsafe { proto_is_arr(proto) };
    let (tag, value) = if is_arr {
        unsafe {
            (
                __torajs_arrprops_get_tag(proto, key),
                __torajs_arrprops_get_value(proto, key),
            )
        }
    } else {
        let dict = unsafe { proto_dict(proto) };
        if dict.is_null() {
            return (5, 0);
        }
        unsafe {
            (
                __torajs_dynobj_get_tag(dict, key),
                __torajs_dynobj_get_value(dict, key),
            )
        }
    };
    (tag as i64, value as i64)
}

/// Own-key membership against a builtin prototype, whichever cell
/// shape backs it — what [`proto_own_probe`]'s tag channel cannot
/// tell: ANY_UNDEF answers both an absent key and an own entry storing
/// undefined, and `Map.prototype.get = undefined` shadows the method
/// surface (§10.1.8.1 OrdinaryGet) where an absent key does not.
/// # Safety
/// `proto` is a live builtin prototype cell; `key` a live Str cell.
#[inline]
pub unsafe fn proto_own_has(proto: *mut c_void, key: *const c_void) -> bool {
    if unsafe { proto_is_arr(proto) } {
        return unsafe { __torajs_arrprops_has(proto, key) } != 0;
    }
    let dict = unsafe { proto_dict(proto) };
    !dict.is_null() && unsafe { __torajs_dynobj_has(dict, key) != 0 }
}

/// 1 = `<proto tag>`'s virtual `constructor` own face has not been
/// delete-tombstoned (RFC 20260721 刀 11 G11 — the slot bit shades
/// every consumer: prop_has / gOPD / member read / HasProperty
/// chain; a defineProperty / set restore lands in the singleton's
/// expando, which every path probes first).
pub(crate) fn constructor_live(tag: i64) -> bool {
    if !torajs_rc::builtin_proto::proto_owns_constructor(tag) {
        return false;
    }
    unsafe {
        torajs_rc::builtin_proto::__torajs_builtin_proto_is_deleted(
            tag,
            torajs_rc::ANY_METHOD_CONSTRUCTOR_SLOT,
        ) == 0
    }
}

/// gOPD own-entry synthesis probe (RFC 20260712 chunk 2) — when a
/// dynobj turns out to be a builtin `<Ctor>.prototype` singleton and
/// `key` interns to a method its family owns, hand out the immortal
/// interned cell so torajs-meta can synthesize the spec method
/// descriptor `{value: cell, writable: true, enumerable: false,
/// configurable: true}`. 0 = not a builtin proto / not an owned
/// method (the caller keeps its undefined answer).
///
/// # Safety
/// `dynobj` is NULL or a live heap cell; `key` is NULL or a live
/// Str cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_builtin_proto_own_method_cell(
    dynobj: *const c_void,
    key: *const c_void,
) -> u64 {
    let tag = unsafe { torajs_rc::builtin_proto::__torajs_builtin_proto_tag_of(dynobj) };
    if tag < 0 {
        return 0;
    }
    // Every probe below reads the key as a STRING, and a symbol cell
    // has different bytes at those offsets — a 16-byte cell read
    // through the Str payload offsets answers a garbage length and
    // data pointer, and the compare walks off the end of the heap.
    // The sibling hook `__torajs_builtin_proto_note_key` guards
    // the same way (it reads a Str payload only behind the key's tag
    // check); this one was reachable with a
    // symbol key through the same insert, which is how
    // `p[Symbol()] = v` on any `<Ctor>.prototype` read freed memory.
    // A symbol names no builtin method, so there is nothing to answer.
    if unsafe { crate::member_get_symbol::key_is_symbol(key) } {
        return 0;
    }
    // `constructor` is an own property of every builtin prototype
    // (§20.x.3.1 family) — one interned identity per tag, so gOPD's
    // desc.value and a member read answer the SAME cell. Probed
    // before the method-id intern (constructor has no mid);
    // tombstoned through its slot bit (RFC 20260721 刀 11 G11).
    if unsafe { crate::prop_has::key_is(key, b"constructor") } && constructor_live(tag) {
        return crate::method_value::builtin_ctor_cell(tag) as u64;
    }
    let mid = unsafe { crate::method_value::key_method_id(key) };
    if mid == ANY_METHOD_UNKNOWN
        || (mid as usize) >= crate::method_value::TABLE_SIZE
        || !proto_tag_owns(tag, mid)
    {
        return 0;
    }
    // Immortal interned cell — rc traffic no-ops.
    let (fam, cell_mid) = proto_cell_key(tag, mid);
    crate::method_value::builtin_method_cell(fam, cell_mid) as u64
}

/// The per-family accessor probe: `Map.prototype` (tag 11) and
/// `Set.prototype` (tag 12) own a `size` accessor (§24.1.3.10 /
/// §24.2.3.9); `Symbol.prototype` (tag 5) owns a `description`
/// accessor (§20.4.3.2). Answers the carried accessor id for the
/// tombstone bitmask; `None` for every other (tag, key) pair.
///
/// # Safety
/// `key` is NULL or a live Str cell.
pub(crate) unsafe fn proto_tag_accessor_mid(tag: i64, key: *const c_void) -> Option<i64> {
    if key.is_null() {
        return None;
    }
    match tag {
        11 | 12 if unsafe { crate::prop_has::key_is(key, b"size") } => {
            Some(torajs_rc::ANY_METHOD_GET_SIZE)
        }
        5 if unsafe { crate::prop_has::key_is(key, b"description") } => {
            Some(torajs_rc::ANY_METHOD_GET_DESCRIPTION)
        }
        // §22.2.6 — `RegExp.prototype` owns `flags`, the eight flag
        // booleans and `source`.
        REGEXP_PROTO_FAMILY => unsafe { crate::regexp_proto_accessors::regexp_accessor_mid(key) },
        // §25.1.6 / §25.3.4 — `ArrayBuffer.prototype` (tag 19) and
        // `DataView.prototype` (tag 32) own four and three.
        19 => unsafe {
            crate::buffer_proto_accessors::accessor_mid(
                crate::buffer_proto_accessors::ARRAYBUFFER_ACCESSORS,
                key,
            )
        },
        32 => unsafe {
            crate::buffer_proto_accessors::accessor_mid(
                crate::buffer_proto_accessors::DATAVIEW_ACCESSORS,
                key,
            )
        },
        // §23.2.3 — %TypedArray.prototype% (tag 39) owns four.
        39 => unsafe { crate::member_get_buffer::typedarray_accessor_mid(key) },
        _ => None,
    }
}

/// gOPD accessor-entry synthesis probe (set-proto-cluster C2-size)
/// — when a dynobj is a builtin proto singleton and `key` is an
/// accessor its family owns (Map/Set `size`, Symbol `description`)
/// and no `delete` tombstone hides it, hand out the immortal getter
/// cell so torajs-meta can synthesize the spec accessor descriptor
/// `{get: cell, set: undefined, enumerable: false, configurable:
/// true}`. 0 = not applicable (the caller keeps its answer).
///
/// # Safety
/// `dynobj` is NULL or a live heap cell; `key` is NULL or a live
/// Str cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_builtin_proto_own_accessor_getter(
    dynobj: *const c_void,
    key: *const c_void,
) -> u64 {
    let tag = unsafe { torajs_rc::builtin_proto::__torajs_builtin_proto_tag_of(dynobj) };
    if tag < 0 {
        return 0;
    }
    let Some(mid) = (unsafe { proto_tag_accessor_mid(tag, key) }) else {
        return 0;
    };
    if unsafe { torajs_rc::builtin_proto::__torajs_builtin_proto_is_deleted(tag, mid) } != 0 {
        return 0;
    }
    crate::method_value::proto_accessor_getter_cell(tag, mid) as u64
}

/// ONE level of the walk in [`crate::method_support_proto_chain`] —
/// what a single builtin-proto singleton answers for `key`.
/// `None` = this level has nothing to say and the walk continues to
/// its [[Prototype]]; `Some(v)` = it answers, and a `Some` holding
/// undefined is a real answer (an own entry storing undefined
/// shadows everything above it).
///
/// Own-entry probe on the singleton dynobj first — a user
/// monkey-patch (`String.prototype.foo = …`) wins over the interned
/// builtin cell, matching ES own-property-before-intrinsic order.
/// Data-tagged hits (null/bool/i64/f64/heap) box out under the
/// owned protocol; absent (5, 0) and accessor-sentinel entries fall
/// through to the method-cell table.
///
/// # Safety
/// `key` is NULL or a live Str cell.
pub(crate) unsafe fn proto_level_value(tag: i64, key: *const c_void) -> Option<AnyValue> {
    if key.is_null() {
        return Some(VALUE_UNDEFINED);
    }
    let proto = unsafe { torajs_rc::builtin_proto::__torajs_get_builtin_prototype(tag) };
    if !proto.is_null() {
        let (dtag, dval) = unsafe { proto_own_probe(proto, key) };
        if (0..=4).contains(&dtag) {
            // The probe pair is a borrow — the returned box owns
            // its own reference.
            crate::payload_rc_inc(dtag, dval);
            return Some(unsafe { crate::nanbox_encode::__torajs_anyv_box_from_pair(dtag, dval) });
        }
        // ANY_UNDEF is the probe's answer for BOTH an absent key and
        // an own entry holding undefined, and only the membership
        // probe tells them apart. `Array.prototype.join = undefined`
        // is a real entry that shadows the builtin surface, where an
        // absent key leaves the surface showing through — reading the
        // tag alone handed back the interned `join` cell for a
        // property whose value is undefined.
        if dtag == 5 && unsafe { proto_own_has(proto, key) } {
            return Some(VALUE_UNDEFINED);
        }
        // Accessor own entry (RFC 20260718-accessor-reify 刀 1 —
        // e.g. `Object.prototype.__proto__`): §10.1.8.1 [[Get]]
        // invokes the getter with the singleton itself as receiver.
        if dtag == ANY_ACCESSOR_TAG as i64 {
            let recv = unsafe { crate::nanbox_encode::__torajs_anyv_box_pointer(proto) };
            return Some(unsafe {
                __torajs_accessor_invoke_getter(dval as u64 as *const c_void, recv)
            });
        }
        // `Array.prototype.length` is the Arr cell's own length, not a
        // method name — and it moves (`Array.prototype[0] = false`
        // grows it to 1, which is how test262 sets up an inherited
        // index property). Every other prototype falls through to the
        // method table.
        if unsafe { proto_is_arr(proto) } && unsafe { crate::prop_has::key_is(key, b"length") } {
            let len = unsafe { proto.cast::<u8>().add(ARR_LEN_OFF).cast::<u64>().read() };
            return Some(crate::nanbox_encode::__torajs_anyv_box_i64(len as i64));
        }
    }
    // A virtual accessor entry read DIRECTLY off its prototype —
    // §10.1.8.1 [[Get]] runs the getter with the singleton itself as
    // receiver. What that answers is the getter's business:
    // `Map.prototype.size` brand-checks and throws,
    // `RegExp.prototype.global` answers undefined.
    if !proto.is_null()
        && let Some(mid) =
            unsafe { crate::method_support_proto_accessor::live_accessor_mid(tag, key) }
    {
        return Some(unsafe {
            crate::method_support_proto_accessor::run_foreign_accessor(
                crate::nanbox::box_void_ptr(proto),
                mid,
            )
        });
    }
    // `constructor` is an own property of every builtin prototype
    // (§20.x.3.1 family) — the same interned identity the gOPD
    // own-cell probe hands out, so `X.prototype.constructor === X`
    // holds. Probed before the method-id intern (constructor has no
    // mid); tombstoned through its slot bit (刀 11 G11).
    if unsafe { crate::prop_has::key_is(key, b"constructor") }
        && (0..torajs_rc::builtin_proto::NUM_BUILTIN_PROTOS as i64).contains(&tag)
        && constructor_live(tag)
    {
        let cell = crate::method_value::builtin_ctor_cell(tag);
        return Some(unsafe { crate::nanbox_encode::__torajs_anyv_box_pointer(cell.cast()) });
    }
    let mid = unsafe { crate::method_value::key_method_id(key) };
    if mid == ANY_METHOD_UNKNOWN
        || (mid as usize) >= crate::method_value::TABLE_SIZE
        || !proto_tag_supports(tag, mid)
    {
        return None;
    }
    // Immortal interned cell — rc traffic no-ops, hand out as-is.
    let (fam, cell_mid) = proto_cell_key(tag, mid);
    Some(crate::method_value::builtin_method_cell(fam, cell_mid) as AnyValue)
}

/// `<Ctor>.prototype.<m>` static member read (chunk A) and the
/// family face of every typed receiver's member read — the WHOLE
/// chain, one level at a time (`method_support_proto_chain`).
/// Unknown / unsupported names answer undefined (bun's wrong-arm
/// shape).
///
/// # Safety
/// `key` is NULL or a live Str cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_builtin_proto_method_value(
    tag: i64,
    key: *const c_void,
) -> AnyValue {
    unsafe { crate::method_support_proto_chain::proto_chain_value(tag, key) }
}

/// The method id of an accessor the RECEIVER's family carries — `Map.prototype.size` reached through a live map, not
/// through the prototype singleton (that one brand-throws, and is
/// handled by `proto_virtual_accessor_throws`).
///
/// `None` = no such accessor, or a `delete` tombstoned it. The id is
/// the one the reified getter cell carries, so the [[Get]] is the
/// same dispatcher arm a `.call(recv)` on that cell reaches.
///
/// Three faces of this table were already asking it — the gOPD
/// descriptor synthesis, `getOwnPropertyNames` through the
/// enumeration twin, and (since the accessor arm landed in
/// `proto_chain_key_owned`) `in`. The member READ was not: `m.size`
/// answered through its own `__torajs_any_size_get` intrinsic, so the
/// gap only showed on the spellings that go through the general
/// cascade — a dynamic key (`m["si" + "ze"]`) and `Reflect.get(m,
/// "size")`, both undefined.
///
/// # Safety
/// `key` is NULL or a live Str cell.
pub(crate) unsafe fn recv_family_accessor_mid(recv: AnyValue, key: *const c_void) -> Option<i64> {
    let family = crate::method_value::recv_proto_family(recv);
    let mid = unsafe { proto_tag_accessor_mid(family, key) }?;
    if unsafe { torajs_rc::builtin_proto::__torajs_builtin_proto_is_deleted(family, mid) } != 0 {
        return None;
    }
    Some(mid)
}

/// `in` is HasProperty (§7.3.12): after the receiver's own face
/// misses, the answer comes from its prototype chain. For a builtin
/// family receiver that chain is `<Ctor>.prototype` →
/// `Object.prototype` → null, and both links resolve against the
/// same interned-method family tables every read consumer uses —
/// consistency by construction with the member-read dispatcher
/// (rotation 148: a supported-table drifting from its dispatcher is
/// the recorded failure mode).
///
/// `family_tag` is the receiver's builtin-proto tag
/// (`torajs-rc/builtin_proto.rs` order; Function=13 covers closure
/// receivers, Object=1 plain dynobjs). `constructor` is an own
/// property of every builtin prototype (§20.x.3.1 family). Delete
/// tombstones are consulted through `proto_tag_owns`, so `delete Array.prototype.map; "map" in xs`
/// stays false; any other key, method name or not, falls to the expandos (`"get" in new Date()`).
///
/// # Safety
/// `key` is NULL or a live Str cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_proto_chain_key_owned(
    family_tag: i64,
    key: *const c_void,
) -> i64 {
    if unsafe { crate::prop_has::key_is(key, b"constructor") } && constructor_live(family_tag) {
        return 1;
    }
    let mid = unsafe { crate::method_value::key_method_id(key) };
    if mid == ANY_METHOD_UNKNOWN || (mid as usize) >= crate::method_value::TABLE_SIZE {
        // An accessor-valued prototype member has no row in the
        // intern table — `size` is not a method name, so the walk
        // below never sees it. `proto_tag_accessor_mid` is the
        // authority on which accessors a family carries, and the
        // other two faces of that same fact were already asking it:
        // `Map.prototype.hasOwnProperty("size")` answered true and
        // `getOwnPropertyNames(Map.prototype)` listed it (through
        // this table's enumeration twin in
        // `method_support_proto_names`), while `"size" in m` said
        // false. Three faces of one fact, one of them not asking.
        let mut t = family_tag;
        while t >= 0 {
            if let Some(amid) = unsafe { proto_tag_accessor_mid(t, key) }
                && unsafe { torajs_rc::builtin_proto::__torajs_builtin_proto_is_deleted(t, amid) }
                    == 0
            {
                return 1;
            }
            t = torajs_rc::builtin_proto::proto_parent_tag(t);
        }
        // Not a method name and not an accessor — the singleton's
        // expando dynobj face still owns user-installed keys
        // (`Object.prototype[1] = …`, RFC 20260721 G2d digit keys
        // ride HasProperty through here).
        return unsafe {
            crate::method_support_proto_chain::proto_chain_expando_owns(family_tag, key)
        } as i64;
    }
    // The interned face, one link at a time. Two links were enough
    // while every builtin prototype hung straight off
    // %Object.prototype%; §23.1.5.2 gives an array iterator three.
    let mut t = family_tag;
    while t >= 0 {
        if proto_tag_owns(t, mid) {
            return 1;
        }
        t = torajs_rc::builtin_proto::proto_parent_tag(t);
    }
    unsafe { crate::method_support_proto_chain::proto_chain_expando_owns(family_tag, key) as i64 }
}

/// Does the builtin prototype singleton `ptr` carry a live virtual
/// accessor under `key`? The probe pair then answers the accessor
/// sentinel with a zero value channel, and `__torajs_any_accessor_get`
/// runs the getter ONCE with the singleton as receiver.
pub(crate) unsafe fn proto_virtual_accessor_owned(ptr: *mut c_void, key: *const c_void) -> bool {
    unsafe {
        let tag = torajs_rc::builtin_proto::__torajs_builtin_proto_tag_of(ptr);
        tag >= 0 && crate::method_support_proto_accessor::live_accessor_mid(tag, key).is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_rc::{ANY_METHOD_CALL, ANY_METHOD_SLICE, ANY_METHOD_SPLIT};

    #[test]
    fn proto_tags_route_to_their_family() {
        // String proto answers str methods, not date's.
        assert!(proto_tag_supports(3, ANY_METHOD_SLICE));
        assert!(!proto_tag_supports(3, torajs_rc::ANY_METHOD_GET_TIME));
        // Date proto answers annexB getYear.
        assert!(proto_tag_supports(8, torajs_rc::ANY_METHOD_GET_YEAR));
        // Function proto answers call/apply/bind only.
        assert!(proto_tag_supports(13, ANY_METHOD_CALL));
        assert!(!proto_tag_supports(13, ANY_METHOD_SLICE));
        // A tag with no dispatch arm of its own answers false for
        // another family's method…
        assert!(!proto_tag_supports(9, ANY_METHOD_SLICE));
        // …but everything `Object.prototype` owns reads through the
        // chain on every prototype, arm or no arm.
        assert!(proto_tag_supports(9, ANY_METHOD_HAS_OWN_PROPERTY));
        assert!(proto_tag_supports(9, ANY_METHOD_TO_STRING));
        assert!(proto_tag_supports(11, ANY_METHOD_TO_LOCALE_STRING));
        assert!(proto_tag_supports(1, ANY_METHOD_PROPERTY_IS_ENUMERABLE));
    }

    #[test]
    fn tombstone_hides_owned_method() {
        assert!(proto_tag_owns(3, ANY_METHOD_SLICE));
        unsafe {
            torajs_rc::builtin_proto::__torajs_builtin_proto_mark_deleted(3, ANY_METHOD_SLICE)
        };
        assert!(!proto_tag_owns(3, ANY_METHOD_SLICE));
        // …the raw family half stays true (prop_delete's mark gate)…
        assert!(proto_tag_family_owns(3, ANY_METHOD_SLICE));
        // …and the readable surface funnels through the same check.
        assert!(!proto_tag_supports(3, ANY_METHOD_SLICE));
        // Sibling tag / sibling mid unaffected.
        assert!(proto_tag_owns(2, ANY_METHOD_SLICE));
        assert!(proto_tag_owns(3, ANY_METHOD_SPLIT));
    }
}
