//! `__torajs_dynobj_define_from_desc(obj_slot, key, desc)` — the
//! runtime-descriptor path for `Object.defineProperty`, split out of
//! `define.rs` (file-size hard limit; RFC 20260712-arr-exotic-define
//! chunk B pushed the shared file over 500). Reads the descriptor
//! fields off the `desc` dynobj at runtime (§6.2.6.5
//! ToPropertyDescriptor, accessor pairs included) and applies via
//! [`crate::define::define_apply`] — which also carries the Arr
//! receiver dispatch, so this path inherits it.

use core::ffi::c_void;

use crate::nanbox;

use crate::define::define_apply;
use crate::layout::{
    CELL_PROPS_OFF, DEFINE_FLAG_CONFIGURABLE, DEFINE_FLAG_ENUMERABLE, DEFINE_FLAG_WRITABLE,
    DEFINE_PRESENT_CONFIGURABLE, DEFINE_PRESENT_ENUMERABLE, DEFINE_PRESENT_VALUE,
    DEFINE_PRESENT_WRITABLE, TAG_ARR_HDR, TAG_CLOSURE_HDR, TAG_DYNOBJ, TAG_OBJ, TAG_PROXY,
};
use crate::probe::{entries, probe};

mod face;
mod read;
use face::try_define_accessor;

/// Wrapper-cell lazy expando slot — mirror of
/// `torajs-wrapper::WRAPPER_PROPS_OFF` (layout
/// `[header:8][value:8][props:8]`).
const WRAPPER_PROPS_OFF: usize = torajs_abi::wrapper::PROPS_OFF;

unsafe extern "C" {
    fn __torajs_rc_inc(p: *mut c_void);
    fn __torajs_throw_type_error(msg: *const u8);
    /// torajs-throw — non-zero iff a throw is in flight.
    fn __torajs_throw_check() -> i64;
    /// torajs-anyvalue — §10.5.6 [[DefineOwnProperty]] on a Proxy.
    fn __torajs_proxy_define_own(recv: u64, key: *mut c_void, desc: *const c_void) -> i64;
    fn __torajs_value_drop_heap(child: *mut c_void);
    /// torajs-anyvalue — owned payload decode: cell +1, ShortStr
    /// materialized at rc=1 (the materialization IS the stake),
    /// immediates raw.
    fn __torajs_anyv_unbox_value_owned(v: u64) -> i64;
    fn __torajs_anyv_to_bool(v: u64) -> bool;
    /// torajs-anyvalue — the expando bag of ANY cell kind (the cell
    /// itself for a dynobj), NULL when the shape has none or never
    /// attached one.
    fn __torajs_cell_expando_bag(p: *mut c_void) -> *mut c_void;
    /// torajs-anyvalue — class-layout struct field read as a
    /// borrowed NaN-box (the §6.2.6.5 struct-desc lane).
    fn __torajs_struct_field_read_anyv(
        obj: *mut c_void,
        name: *const u8,
        name_len: u32,
        out_anyv: *mut u64,
    ) -> i64;
}

/// The two own-property stores a runtime descriptor object can live
/// in: a dynobj entry table (DynObj itself, or a Closure / Arr
/// expando) vs a static-layout class instance (`Tag::Obj` — an
/// ObjectLit descriptor the checker typed structurally). Pre-fix the
/// dispatcher's `_ => null` fallback read every struct-shaped desc
/// as an EMPTY descriptor: `Object.defineProperties(o, props)` with
/// `props.p = { value: 42, enumerable: true }` defined `p` as
/// `{ value: undefined, all-false }`. Only the OWN face lives here;
/// what the descriptor inherits is `read`'s.
#[derive(Clone, Copy)]
enum DescStore {
    Dyn(*const c_void),
    Struct(*const c_void),
}

/// Stack-allocated Str-shaped probe key. [`probe`] / `hash_str` /
/// `str_eq` read `len` (offset 8), the inline payload (offset 16)
/// and the header's `IS_LATIN1` bit (flags u16 at offset 6), so a
/// non-heap buffer with those fields suffices to look a property
/// name up in a dynobj without allocating (or interning) a real
/// Str. Field names are short; a 16-byte inline payload covers
/// every descriptor key.
#[repr(C, align(8))]
struct FakeStrKey {
    /// `flags u16 @6` = `IS_LATIN1`, the rest zero.
    header: u64,
    len: u64,
    data: [u8; 16],
}

impl FakeStrKey {
    #[inline]
    fn new(name: &str) -> FakeStrKey {
        let mut k = FakeStrKey {
            header: (crate::probe::KEY_STR_FLAG_IS_LATIN1 as u64) << 48,
            len: name.len() as u64,
            data: [0u8; 16],
        };
        k.data[..name.len()].copy_from_slice(name.as_bytes());
        k
    }
}

/// The descriptor's own property `name` as a NaN-box, if present: an accessor pair as is, a
/// global cell (a class static field's) resolved to its slot's current value, borrowed.
///
/// # Safety
/// `desc`'s pointer is a live heap block of the matching shape.
#[inline]
unsafe fn desc_field(desc: DescStore, name: &str) -> Option<u64> {
    let table = match desc {
        DescStore::Dyn(d) => d,
        DescStore::Struct(s) => {
            let mut anyv: u64 = 0;
            let hit = unsafe {
                __torajs_struct_field_read_anyv(
                    s as *mut c_void,
                    name.as_ptr(),
                    name.len() as u32,
                    &mut anyv,
                )
            };
            if hit != 0 {
                return Some(anyv);
            }
            // A field the layout does not declare may still be an own
            // expando of the instance (`new Error("m")` with `value` /
            // `writable` assigned onto it — test262 Object/create
            // 15.2.3.5-4-11x; rotation 652): the `+24` bag is the
            // same own face `hasOwnProperty` answers from.
            let bag = unsafe { __torajs_cell_expando_bag(s as *mut c_void) };
            if bag.is_null() {
                return None;
            }
            bag
        }
    };
    let probe_key = FakeStrKey::new(name);
    let pr = unsafe { probe(table, &probe_key as *const FakeStrKey as *const c_void) };
    if !pr.found {
        return None;
    }
    let e = unsafe { entries(table).add(pr.entry as usize) };
    let key = unsafe { (*e).key_ptr_tagged & !0x7 } as *mut c_void;
    Some(unsafe { crate::global_cell::deref_global_cell((*e).value_anyv, key) })
}

/// Consume an `owned` flag from `read` after the value has been
/// read — drops a fresh heap product's surplus ref (immediates —
/// ShortStr included — no-op through the cell gate).
unsafe fn release_desc_field(anyv: u64, owned: bool) {
    if owned {
        let val = nanbox::cell_ptr(anyv);
        if val != 0 {
            unsafe { __torajs_value_drop_heap(val as *mut c_void) };
        }
    }
}

/// `__torajs_dynobj_define_from_desc(obj_slot, key, desc)` — the
/// runtime-descriptor path for `Object.defineProperty`. Reads the
/// data-descriptor fields (`value` / `writable` / `enumerable` /
/// `configurable`) off the `desc` dynobj at runtime, builds the
/// `flags_byte` + `(tag, value)` the compile-time literal path
/// produces, and applies via [`define_apply`].
///
/// Accessor descriptors (RFC 20260712 chunk 2): when `get` / `set` is
/// present, an `AccessorPair` is built (mirroring the compile-time
/// `emit_accessor_define` shape — each closure ref is inc'd since the
/// desc keeps its own, the pair's +1 transfers into the entry) and
/// stored as the property value; a descriptor mixing accessor and
/// `value` / `writable` fields throws per §10.1.6.3.
///
/// # Safety
/// `obj_slot` points at a live `*mut c_void` (dynobj or NULL). `key`
/// is a live Str. `desc` is a heap cell pointer or NULL. Caller must
/// check for pending throw after return.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_define_from_desc(
    obj_slot: *mut *mut c_void,
    key: *mut c_void,
    desc: *const c_void,
) {
    unsafe { define_from_desc_impl(obj_slot, key, desc, true) };
}

/// §28.1.2 Reflect.defineProperty flavor — identical
/// ToPropertyDescriptor + validate/apply walk, but a §10.1.6.3
/// refusal answers 0 with NO pending throw. A throw raised while
/// READING the descriptor (a getter-backed desc field per §6.2.6.5
/// [[Get]], or an accessor/data mix per §10.1.6.3) still records for
/// either flavor — those belong to ToPropertyDescriptor, not to
/// [[DefineOwnProperty]] — so the caller must still run its
/// throw-check before consuming the answer.
///
/// # Safety
/// Same contract as [`__torajs_dynobj_define_from_desc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_define_from_desc_soft(
    obj_slot: *mut *mut c_void,
    key: *mut c_void,
    desc: *const c_void,
) -> i64 {
    unsafe { define_from_desc_impl(obj_slot, key, desc, false) }
}

/// The soft flavor as the Proxy kernel's forward to its target
/// (§10.5.6 step 6.a) reaches it. A seam of its own, so a program
/// that never makes a Proxy links the descriptor read only through
/// the defines it does make.
///
/// # Safety
/// Same contract as [`__torajs_dynobj_define_from_desc`].
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_dynobj_define_from_desc_forward(
    obj_slot: *mut *mut c_void,
    key: *mut c_void,
    desc: *const c_void,
) -> i64 {
    unsafe { define_from_desc_impl(obj_slot, key, desc, false) }
}

/// §6.2.6.5 ToPropertyDescriptor reads off ANY object — the
/// descriptor's own-field store by cell kind (see [`DescStore`]).
/// `None` is an object that owns no field (what it inherits is read
/// separately).
///
/// # Safety
/// `desc` is a live heap cell.
unsafe fn resolve_desc_store(desc: *const c_void) -> Option<DescStore> {
    // Pre-fix a Closure descriptor (test262's `descObj =
    // function(){}; descObj.enumerable = true` idiom) was probed as a
    // dynobj — SIGSEGV. A NULL store (fresh Closure/Arr, or a shape
    // with no expando domain) owns nothing.
    let props_at = |off: usize| {
        let p = unsafe { desc.cast::<u8>().add(off).cast::<*const c_void>().read() };
        (!p.is_null()).then_some(DescStore::Dyn(p))
    };
    match unsafe { (desc.cast::<u8>().add(4) as *const u16).read() } {
        TAG_DYNOBJ => Some(DescStore::Dyn(desc)),
        TAG_CLOSURE_HDR | TAG_ARR_HDR => props_at(CELL_PROPS_OFF),
        TAG_OBJ => Some(DescStore::Struct(desc)),
        // a Proxy owns nothing but what its traps answer
        TAG_PROXY => None,
        // Rotation 131 — a primitive-wrapper descriptor (`new
        // String()` with expando desc fields) is a true object per
        // §6.2.6.5; its own fields live on the +16 lazy expando.
        t if t == crate::define_wrapper::TAG_NUMBER_WRAPPER
            || t == crate::define_wrapper::TAG_STRING_WRAPPER
            || t == crate::define_wrapper::TAG_BOOLEAN_WRAPPER =>
        {
            props_at(WRAPPER_PROPS_OFF)
        }
        // Rotation 652 — every other object kind (Date / RegExp /
        // Error / Promise / Map …) keeps its descriptor fields in the
        // bag its shape carries; the accept gate upstream already
        // refused the primitive cells.
        _ => {
            let bag = unsafe { __torajs_cell_expando_bag(desc as *mut c_void) };
            (!bag.is_null()).then_some(DescStore::Dyn(bag))
        }
    }
}

/// Fold one boolean attribute field into `flags_byte`, consuming it.
unsafe fn fold_flag(field: Option<(u64, bool)>, present: u64, set: u64, flags_byte: &mut u64) {
    if let Some((v, o)) = field {
        *flags_byte |= present;
        if unsafe { __torajs_anyv_to_bool(v) } {
            *flags_byte |= set;
        }
        unsafe { release_desc_field(v, o) };
    }
}

unsafe fn define_from_desc_impl(
    obj_slot: *mut *mut c_void,
    key: *mut c_void,
    desc: *const c_void,
    throw_on_refusal: bool,
) -> i64 {
    if desc.is_null() {
        return 1;
    }
    // §10.5.6 — a Proxy receiver answers the define itself (RFC
    // 20260823-proxy-substrate 刀 8). The slot holds a heap cell
    // pointer, which for a Proxy IS its AnyValue.
    let obj = unsafe { *obj_slot };
    if !obj.is_null() && unsafe { obj.cast::<u8>().add(4).cast::<u16>().read() } == TAG_PROXY {
        let r = unsafe { __torajs_proxy_define_own(obj as u64, key, desc) };
        if r == 0 && throw_on_refusal && unsafe { __torajs_throw_check() } == 0 {
            unsafe {
                __torajs_throw_type_error(
                    c"proxy 'defineProperty' trap returned falsish".as_ptr() as *const u8
                )
            };
        }
        return r;
    }
    let store = unsafe { resolve_desc_store(desc) };
    let Ok(mut fields) = (unsafe { read::read_fields(desc, store) }) else {
        return 0;
    };

    // Accessor half (R5b) — a §10.1.6.3 refusal answers per flavor;
    // a ToPropertyDescriptor rejection (face mix / non-callable face)
    // throws for either.
    if let Some(r) = unsafe { try_define_accessor(obj_slot, key, &mut fields, throw_on_refusal) } {
        return r;
    }

    let mut flags_byte: u64 = 0;
    let mut out_tag: u64 = 0;
    let mut out_value: u64 = 0;
    if let Some((v_anyv, v_owned)) = fields.take(read::VALUE) {
        // define_apply consumes one rc of a Heap value. A borrowed
        // field (still owned by `desc`) owned-unboxes — cell +1, a
        // ShortStr materializes at rc=1 (the stake; the pre-fix
        // unbox + unconditional inc left it at rc=2, one 32B Str
        // leaked per struct-desc define). A getter product transfers
        // its fresh ref as-is (its ShortStr materializes its own).
        out_tag = nanbox::unbox_tag(v_anyv) as u64;
        out_value = if v_owned {
            unsafe { nanbox::unbox_value(v_anyv) as u64 }
        } else {
            unsafe { __torajs_anyv_unbox_value_owned(v_anyv) as u64 }
        };
        flags_byte |= DEFINE_PRESENT_VALUE;
    }
    unsafe {
        fold_flag(
            fields.take(read::WRITABLE),
            DEFINE_PRESENT_WRITABLE,
            DEFINE_FLAG_WRITABLE,
            &mut flags_byte,
        );
        fold_flag(
            fields.take(read::ENUMERABLE),
            DEFINE_PRESENT_ENUMERABLE,
            DEFINE_FLAG_ENUMERABLE,
            &mut flags_byte,
        );
        fold_flag(
            fields.take(read::CONFIGURABLE),
            DEFINE_PRESENT_CONFIGURABLE,
            DEFINE_FLAG_CONFIGURABLE,
            &mut flags_byte,
        );
    }

    unsafe {
        define_apply(
            obj_slot,
            key,
            out_tag,
            out_value,
            flags_byte,
            throw_on_refusal,
        )
    }
}
