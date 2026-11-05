//! Layout / tag mirror constants for the enumeration choosers —
//! split out of [`crate::obj_own_keys`] (rotation 354: the promise
//! arm pushed the parent over the 500-line file cap; constants moved
//! verbatim, the parent re-exports the whole face).

/// `HeapHeader::type_tag` mirror of `torajs_rc::Tag::DynObj` (locked
/// there); header field lives at byte offset 4. Shared with the
/// values/entries chooser twin (`obj_own_values.rs`).
pub(crate) const TAG_DYNOBJ: u16 = torajs_abi::Tag::DynObj as u16;
pub(crate) const HDR_TYPE_TAG_OFF: usize = torajs_abi::HEADER_TAG_OFF;

/// `torajs_rc::Tag` mirrors for the ToObject dispatch arms
/// (chunk B1 — for-in RFC): Str / Arr / Closure / Obj cells each get
/// their own own-keys shape instead of the former non-struct throw.
pub(crate) const TAG_STR_CELL: u16 = torajs_abi::Tag::Str as u16;
pub(crate) const TAG_OBJ_CELL: u16 = torajs_abi::Tag::Obj as u16;
pub(crate) const TAG_ARR_CELL: u16 = torajs_abi::Tag::Arr as u16;
pub(crate) const TAG_CLOSURE_CELL: u16 = torajs_abi::Tag::Closure as u16;
/// `Tag::Promise` mirror — the enumeration arm walks the +32 expando
/// bag (rotation 354).
pub(crate) const TAG_PROMISE_CELL: u16 = torajs_abi::Tag::Promise as u16;

/// ArrayBuffer cell (torajs-rc `Tag::ArrayBuffer`; expando bag at
/// +32, torajs-buffer `arraybuffer.rs::PROPS_OFF` mirror).
pub(crate) const TAG_ARRAYBUFFER_CELL: u16 = torajs_abi::Tag::ArrayBuffer as u16;
pub(crate) const ARRAYBUFFER_PROPS_OFF: usize = 32;

/// TypedArray cell (torajs-rc `Tag::TypedArray`; expando bag at
/// +40, torajs-buffer `typedarray.rs::PROPS_OFF` mirror).
pub(crate) const TAG_TYPEDARRAY_CELL: u16 = torajs_abi::Tag::TypedArray as u16;
pub(crate) const TYPEDARRAY_PROPS_OFF: usize = 40;

/// DataView cell (torajs-rc `Tag::DataView`; expando bag at +32 —
/// deliberately the ArrayBuffer offset, so the two share every
/// off-32 bag consumer).
pub(crate) const TAG_DATAVIEW_CELL: u16 = torajs_abi::Tag::DataView as u16;

/// Promise-cell lazy expando slot (`torajs_dynobj::layout::
/// PROMISE_PROPS_OFF` mirror — +24 is the callback list).
pub(crate) const PROMISE_PROPS_OFF: usize = torajs_abi::promise::PROPS_OFF;
/// RFC 20260716 刀 5 (rotation 121 chunk 5) — primitive-wrapper cell
/// tags (`torajs_rc::Tag::{NumberWrapper,StringWrapper,BooleanWrapper}`
/// mirrors). Every wrapper carries a lazy expando dynobj at
/// `WRAPPER_PROPS_OFF` (mirror of the closure `+24` slot).
pub(crate) const TAG_NUMBER_WRAPPER: u16 = torajs_abi::Tag::NumberWrapper as u16;
pub(crate) const TAG_STRING_WRAPPER: u16 = torajs_abi::Tag::StringWrapper as u16;
pub(crate) const TAG_BOOLEAN_WRAPPER: u16 = torajs_abi::Tag::BooleanWrapper as u16;
/// `torajs_rc::Tag::SymbolWrapper` — `[header:8][sym_cell:8][props:8]`,
/// the same lazy bag at +16 as the other three.
pub(crate) const TAG_SYMBOL_WRAPPER: u16 = torajs_abi::Tag::SymbolWrapper as u16;
pub(crate) const WRAPPER_PROPS_OFF: usize = torajs_abi::wrapper::PROPS_OFF;
/// Wrapper `[[StringData]]` inner Str-cell ptr slot
/// (`torajs_rc::Tag::StringWrapper` layout: `[header:8][str_cell:8]`).
pub(crate) const WRAPPER_INNER_OFF: usize = torajs_abi::wrapper::VALUE_OFF;

/// torajs-arr layout mirrors — `len` u64 at +8, inline props-dynobj
/// slot at +24 (`torajs_arr::layout::ARR_PROPS_OFF`).
pub(crate) const ARR_LEN_OFF: usize = torajs_abi::arr::ARR_LEN_OFF;
pub(crate) const ARR_PROPS_OFF: usize = torajs_abi::arr::ARR_PROPS_OFF;
/// Element storage pointer (`torajs_arr::layout::ARR_DATA_PTR_OFF`).
pub(crate) const ARR_DATA_PTR_OFF: usize = torajs_abi::arr::ARR_DATA_PTR_OFF;
/// Closure env-cell props-dynobj slot (T-27 Function-as-Object,
/// mirror `torajs_anyvalue::member_get::CLOSURE_PROPS_OFF`).
pub(crate) const CLOSURE_PROPS_OFF: usize = torajs_abi::closure::PROPS_OFF;
/// Str payload length u32 at +8 (`torajs-str` layout).
pub(crate) const STR_LEN_OFF: usize = torajs_abi::str::STR_LEN_OFF;

/// ShortStr NaN-box marker (`top16 == 0x0001`) + len bits 47..40
/// (mirror `torajs_anyvalue::nanbox` SSO layout).
pub(crate) const SHORT_STR_TOP16: u64 = 0x0001;

/// Map / Set cells (`torajs_rc::Tag::{Map,Set}`; Set is layout-
/// identical to Map, so both read the same slot — torajs-collections
/// `layout::MAP_PROPS_OFF` mirror).
pub(crate) const TAG_MAP_CELL: u16 = torajs_abi::Tag::Map as u16;
pub(crate) const TAG_SET_CELL: u16 = torajs_abi::Tag::Set as u16;
pub(crate) const MAP_PROPS_OFF: usize = 48;

/// Date cell (`torajs_rc::Tag::Date`; torajs-date `DATE_PROPS_OFF`
/// mirror).
pub(crate) const TAG_DATE_CELL: u16 = torajs_abi::Tag::Date as u16;
pub(crate) const DATE_PROPS_OFF: usize = 16;

/// RegExp cell (`torajs_rc::Tag::RegExp`; torajs-regex
/// `regex::REGEX_PROPS_OFF` mirror — the bag sits directly after the
/// header).
pub(crate) const TAG_REGEXP_CELL: u16 = torajs_abi::Tag::RegExp as u16;
pub(crate) const REGEX_PROPS_OFF: usize = 8;

/// The three weak cell tags (`torajs_rc::Tag::{WeakRef, WeakMap,
/// WeakSet}`; `torajs_weak::layout::{WEAKREF_PROPS_OFF,
/// WEAKCOLL_PROPS_OFF}` mirrors). WeakMap and WeakSet share a
/// four-field prefix so one offset serves both, the way Map and Set
/// already do; WeakRef's bag sits right after its observed target.
///
/// Rotation 611 added the slots and admitted them to
/// torajs-anyvalue's twin table in the same commit — but not to this
/// one, and the divergence was immediately observable: `wm.a = 1`
/// stored and read back, while `for (const k in wm)` enumerated
/// nothing. Two tables mirroring each other by hand is exactly the
/// shape that drifts, which is why both now carry the same doc
/// pointing at the other.
pub(crate) const TAG_WEAKREF_CELL: u16 = torajs_abi::Tag::WeakRef as u16;
pub(crate) const TAG_WEAKMAP_CELL: u16 = torajs_abi::Tag::WeakMap as u16;
pub(crate) const TAG_WEAKSET_CELL: u16 = torajs_abi::Tag::WeakSet as u16;
pub(crate) const WEAKREF_PROPS_OFF: usize = 16;
pub(crate) const WEAKCOLL_PROPS_OFF: usize = 24;
/// `torajs_rc::Tag::FinalizationRegistry` and `torajs_weak::finreg::FINREG_PROPS_OFF`.
pub(crate) const TAG_FINREG_CELL: u16 = torajs_abi::Tag::FinalizationRegistry as u16;
pub(crate) const FINREG_PROPS_OFF: usize = 32;

/// The three iterator cell tags (`torajs_rc::Tag::{MapIter, ArrIter,
/// IterHelper}`). ArrIter and MapIter share a layout shape, so their
/// bags sit at the same offset (`torajs_arr::iter::ARR_ITER_PROPS_OFF`
/// / `torajs_collections::iter::MAP_ITER_PROPS_OFF`); the helper cell
/// carries more state and keeps its bag past it
/// (`torajs_anyvalue::iter_helper::PROPS_OFF`).
pub(crate) const TAG_MAP_ITER_CELL: u16 = torajs_abi::Tag::MapIter as u16;
pub(crate) const TAG_ARR_ITER_CELL: u16 = torajs_abi::Tag::ArrIter as u16;
pub(crate) const TAG_ITER_HELPER_CELL: u16 = torajs_abi::Tag::IterHelper as u16;
pub(crate) const ITER_PROPS_OFF: usize = 32;
pub(crate) const ITER_HELPER_PROPS_OFF: usize = 56;

/// Where a cell shape keeps its lazy own-property bag, `None` when
/// the shape carries none. Twin of torajs-anyvalue's
/// `member_get_layout::expando_props_off` (the two tiers mirror
/// constants rather than share a crate, the same narrow-ABI pattern
/// every layout constant in this file follows) — the enumeration and
/// descriptor surfaces read it so they answer exactly the keys the
/// member-get channels do.
pub(crate) fn expando_props_off(tag: u16) -> Option<usize> {
    match tag {
        TAG_ARR_CELL | TAG_CLOSURE_CELL | TAG_OBJ_CELL => Some(CLOSURE_PROPS_OFF),
        TAG_NUMBER_WRAPPER | TAG_STRING_WRAPPER | TAG_BOOLEAN_WRAPPER | TAG_SYMBOL_WRAPPER => {
            Some(WRAPPER_PROPS_OFF)
        }
        TAG_PROMISE_CELL => Some(PROMISE_PROPS_OFF),
        TAG_TYPEDARRAY_CELL => Some(TYPEDARRAY_PROPS_OFF),
        TAG_ARRAYBUFFER_CELL | TAG_DATAVIEW_CELL => Some(ARRAYBUFFER_PROPS_OFF),
        TAG_MAP_CELL | TAG_SET_CELL => Some(MAP_PROPS_OFF),
        TAG_DATE_CELL => Some(DATE_PROPS_OFF),
        TAG_REGEXP_CELL => Some(REGEX_PROPS_OFF),
        TAG_MAP_ITER_CELL | TAG_ARR_ITER_CELL => Some(ITER_PROPS_OFF),
        TAG_WEAKREF_CELL => Some(WEAKREF_PROPS_OFF),
        TAG_FINREG_CELL => Some(FINREG_PROPS_OFF),
        TAG_WEAKMAP_CELL | TAG_WEAKSET_CELL => Some(WEAKCOLL_PROPS_OFF),
        TAG_ITER_HELPER_CELL => Some(ITER_HELPER_PROPS_OFF),
        _ => None,
    }
}

/// The shapes whose ENTIRE own face is the bag: a promise (§27.2 —
/// `then` / `catch` are prototype surface), a Map / Set (§24.1.6 /
/// §24.2.6 — the entry table is internal state), a Date (§21.4.4 —
/// so is [[DateValue]]) and the three iterator cells (§23.1.5.1 /
/// §24.1.5.1 / §27.1.4.x — so is the cursor). RegExp is deliberately
/// absent: it also owns `lastIndex` in the cell, so its arms lead
/// with that name.
#[inline]
pub(crate) fn is_bag_only_tag(tag: u16) -> bool {
    matches!(
        tag,
        TAG_PROMISE_CELL
            | TAG_MAP_CELL
            | TAG_SET_CELL
            | TAG_DATE_CELL
            | TAG_MAP_ITER_CELL
            | TAG_ARR_ITER_CELL
            | TAG_ITER_HELPER_CELL
            // §24.3 / §24.4 / §26.1 — the weak shapes keep their entry
            // table and observed target as registry-watched internal
            // state, never properties, so their whole own face is the
            // bag too.
            | TAG_WEAKREF_CELL
            | TAG_WEAKMAP_CELL
            | TAG_WEAKSET_CELL
            | TAG_FINREG_CELL
    )
}

/// The cell's own-property bag pointer — NULL both when the shape
/// has no bag and when nothing was written into it yet.
///
/// # Safety
/// `cell` is a live heap cell whose header tag is `tag`.
pub(crate) unsafe fn expando_props(
    cell: *const core::ffi::c_void,
    tag: u16,
) -> *const core::ffi::c_void {
    match expando_props_off(tag) {
        Some(off) => {
            let raw = unsafe { (cell.cast::<u8>().add(off) as *const u64).read() };
            raw as *const core::ffi::c_void
        }
        None => core::ptr::null(),
    }
}

/// `torajs_dynobj::layout::BUCKET_FLAG_ENUMERABLE` mirror (bit 1).
pub(crate) const FLAG_ENUMERABLE: u64 = 1 << 1;

/// `AnySlotTag` heap tag (mirror torajs-anyvalue) — the tag
/// `unbox_tag` reports for any heap cell, including an AccessorPair.
pub(crate) const ANY_HEAP_TAG: i64 = torajs_abi::AnySlotTag::Heap as i64;
/// `torajs_dynobj::accessor::TAG_ACCESSOR_PAIR` mirror.
pub(crate) const TAG_ACCESSOR_PAIR: u16 = torajs_abi::Tag::AccessorPair as u16;
/// Elem-kind chain stamping the entries outer array (`Arr<Arr<Any>>`:
/// heap elem = 4, inner FLAG_ARR_ANY blocks self-describe) so
/// kind-aware borrow readers (Object.fromEntries) decode the slots.
pub(crate) const KIND_CHAIN_HEAP: u64 = 4;

unsafe extern "C" {
    fn __torajs_throw_check() -> i64;
    fn __torajs_arr_mark_kind(arr: *mut core::ffi::c_void, chain: u64);
    fn __torajs_value_drop_heap(p: *mut core::ffi::c_void);
}

/// The answer of a walk that may have raised (a Proxy trap): with an
/// error pending the caller's throw edge releases nothing it was
/// handed, so the array is settled here and null goes back. `nested`
/// marks an `Arr` of inner pair arrays, whose slots carry no kind
/// until the caller stamps one.
///
/// # Safety
/// `arr` is null or an owned array.
pub(crate) unsafe fn settled(arr: *mut core::ffi::c_void, nested: bool) -> *mut core::ffi::c_void {
    if unsafe { __torajs_throw_check() } == 0 {
        return arr;
    }
    if !arr.is_null() {
        if nested {
            unsafe { __torajs_arr_mark_kind(arr, KIND_CHAIN_HEAP) };
        }
        unsafe { __torajs_value_drop_heap(arr) };
    }
    core::ptr::null_mut()
}
