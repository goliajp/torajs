//! RFC C5b — `Object.preventExtensions` / `isExtensible` / `seal` /
//! `freeze` reflection family, split out of [`crate::reflect`]
//! (file-size). The header-flag pair (`FLAG_NON_EXTENSIBLE` +
//! `FLAG_SEALED`) lives on the universal heap header via torajs-rc;
//! the per-entry configurable walk lives in the DynObj substrate. The
//! two predicates (`isSealed` / `isFrozen`) are §7.3.16
//! TestIntegrityLevel in [`crate::integrity_level`].

use core::ffi::c_void;

use crate::reflect::{TAG_BIGINT, TAG_STR, TAG_SYMBOL, heap_type_tag, is_cell_imm};

/// Str / Symbol / BigInt are primitive in the spec sense — they live
/// as heap cells for representation but §7.3.15 `Object.isExtensible`
/// and §7.3.16 `Object.isSealed` treat them like any non-Object
/// (Extensible → false, Sealed → true). Keep the tag list in one
/// place so the two anyv predicates below stay in lockstep.
#[inline]
pub(crate) unsafe fn is_primitive_heap_tag(p: *const c_void) -> bool {
    // SAFETY: caller has already passed is_cell_imm — `p` points at
    // a live heap block with the universal header prefix.
    let tag = unsafe { heap_type_tag(p) };
    matches!(tag, TAG_STR | TAG_SYMBOL | TAG_BIGINT)
}

unsafe extern "C" {
    // RFC C5b — raw-pointer layer FLAG_NON_EXTENSIBLE / FLAG_SEALED
    // setters and readers from torajs-rc/src/extensible.rs. Cell-only
    // — caller filters out primitive imms first.
    fn __torajs_obj_prevent_extensions(p: *mut c_void) -> *mut c_void;
    /// torajs-anyvalue — §10.5.3 / §10.5.4 on a Proxy.
    fn __torajs_proxy_is_extensible(obj_any: u64) -> bool;
    fn __torajs_proxy_prevent_extensions(obj_any: u64) -> i64;
    /// torajs-throw — pending-throw probe + the refusal TypeError.
    fn __torajs_throw_check() -> i64;
    fn __torajs_throw_type_error(msg: *const core::ffi::c_char);
    fn __torajs_obj_is_extensible(p: *const c_void) -> bool;
    fn __torajs_obj_seal_mark(p: *mut c_void) -> *mut c_void;
    // `Object.freeze` low-level FLAG_FROZEN setter from
    // torajs-rc/src/freeze.rs. FLAG_STATIC_LITERAL cells short-circuit
    // inside the helper (writing to `.rodata` would SIGBUS).
    fn __torajs_obj_freeze(p: *mut c_void) -> *mut c_void;
    /// torajs-buffer — a typed array's element count (§10.4.5.11).
    fn __torajs_typedarray_length(av: u64) -> i64;
    /// torajs-buffer — 1 when the view's buffer is immutable.
    fn __torajs_typedarray_is_immutable(av: u64) -> i64;
    // torajs-anyvalue — the dynobj a cell keeps its own expando
    // properties in (itself for a DynObj; an Arr's side props; the
    // lazy slot of a struct / closure / wrapper / stateful bag), NULL
    // when it has none. §7.3.14 SetIntegrityLevel walks every own
    // property, and for a non-DynObj cell those live in this table.
    fn __torajs_cell_expando_bag(p: *mut c_void) -> *mut c_void;
    // DynObj entry-table walk from torajs-dynobj/src/seal.rs. Clears
    // BUCKET_FLAG_CONFIGURABLE on every live entry; NULL / non-DynObj
    // input is a no-op.
    fn __torajs_dynobj_seal_entries(obj: *mut c_void);
    // `Object.freeze` DynObj entry-table walk from
    // torajs-dynobj/src/seal.rs — clears BUCKET_FLAG_WRITABLE +
    // BUCKET_FLAG_CONFIGURABLE (frozen = sealed + non-writable) on
    // every live entry. NULL / non-DynObj input is a no-op.
    fn __torajs_dynobj_freeze_entries(obj: *mut c_void);
}

/// RFC C5b — `Object.preventExtensions(O)`. Spec ES §20.1.2.16 step 1
/// `If Type(O) is not Object, return O.` Real objects route through
/// the raw-pointer setter that flips [`torajs_rc::FLAG_NON_EXTENSIBLE`]
/// on the universal heap header. The same boxed AnyValue is returned
/// (identity-preserving — `Object.preventExtensions(o) === o` holds at
/// the JS level because the cell still points at the same heap block).
///
/// # Safety
///
/// `obj_any` must carry a valid AnyValue bit pattern.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_prevent_extensions(obj_any: u64) -> u64 {
    if !is_cell_imm(obj_any) {
        // primitive imm / null / undef — spec returns the value as-is.
        return obj_any;
    }
    // §10.5.4 — a Proxy answers the request itself; a refusal is
    // §20.1.2.19 step 3's TypeError (RFC 20260823 刀 5).
    if unsafe { heap_type_tag(obj_any as *const c_void) } == crate::reflect::TAG_PROXY {
        unsafe {
            if __torajs_proxy_prevent_extensions(obj_any) == 0 && __torajs_throw_check() == 0 {
                __torajs_throw_type_error(
                    c"proxy 'preventExtensions' trap returned falsish".as_ptr(),
                );
            }
        }
        return obj_any;
    }
    // SAFETY: cell pointer to a valid heap object per invariant.
    unsafe { __torajs_obj_prevent_extensions(obj_any as *mut c_void) };
    obj_any
}

/// §28.1.10 Reflect.preventExtensions step 2 — `O.[[PreventExtensions]]()`
/// as the boolean it is: an ordinary object always accepts, a Proxy
/// answers its trap's verdict (a refusal is `false`, not the TypeError
/// `Object.preventExtensions` raises). The caller has already gated
/// IsObject.
///
/// # Safety
///
/// `obj_any` must carry a valid AnyValue bit pattern.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_reflect_prevent_extensions(obj_any: u64) -> bool {
    if !is_cell_imm(obj_any) {
        return false;
    }
    if unsafe { heap_type_tag(obj_any as *const c_void) } == crate::reflect::TAG_PROXY {
        return unsafe { __torajs_proxy_prevent_extensions(obj_any) } != 0;
    }
    unsafe { __torajs_obj_prevent_extensions(obj_any as *mut c_void) };
    true
}

/// RFC C5b — `Object.isExtensible(O)`. Spec ES §20.1.2.13 step 1
/// `If Type(O) is not Object, return false.` Primitives, null, and
/// undefined report `false`; primitive-in-spec heap cells (Str /
/// Symbol / BigInt) also report `false`; real object cells (DynObj /
/// Tag::Obj struct / Arr / Closure / Map / Set / Date / …) delegate
/// to the raw-pointer reader that inspects
/// [`torajs_rc::FLAG_NON_EXTENSIBLE`]. Reified builtin method cells
/// (Tag::Closure with STATIC_LITERAL — rc immortality, orthogonal to
/// extensibility) therefore answer `true` by default, matching bun
/// for `Object.isExtensible(Set.prototype.difference)` etc.
///
/// # Safety
///
/// `obj_any` must carry a valid AnyValue bit pattern.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_is_extensible(obj_any: u64) -> bool {
    if !is_cell_imm(obj_any) {
        return false;
    }
    let p = obj_any as *const c_void;
    // §10.5.3 — a Proxy answers extensibility itself.
    if unsafe { heap_type_tag(p) } == crate::reflect::TAG_PROXY {
        return unsafe { __torajs_proxy_is_extensible(obj_any) };
    }
    // SAFETY: is_cell_imm guarantees a live heap pointer.
    if unsafe { is_primitive_heap_tag(p) } {
        return false;
    }
    // SAFETY: cell pointer to a valid heap object.
    unsafe { __torajs_obj_is_extensible(p) }
}

/// RFC C5b — `Object.seal(O)`. Spec ES §20.1.2.20: real objects flip
/// `[[Extensible]] = false` AND every own property's
/// `[[Configurable]] = false`. tora splits the work: the header-flag
/// pair (`FLAG_NON_EXTENSIBLE` + `FLAG_SEALED`) is set via
/// [`__torajs_obj_seal_mark`]; the per-entry configurable walk lives
/// in the DynObj substrate and runs over the cell's expando bag. A
/// typed cell's layout fields (struct slots, array elements) have no
/// per-entry bit — the SEALED marker answers for them — but the
/// expando properties it grew through `any` are dynobj entries like
/// any other, and before this the walk never reached them:
/// `Object.seal(xs)` left `xs.foo` configurable and `delete xs.foo`
/// succeeding behind a header that said sealed.
///
/// # Safety
///
/// `obj_any` must carry a valid AnyValue bit pattern.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_seal(obj_any: u64) -> u64 {
    if !is_cell_imm(obj_any) {
        return obj_any;
    }
    let p = obj_any as *mut c_void;
    // SetIntegrityLevel opens on `[[PreventExtensions]]`, before it
    // looks at a single key — see `prevent_extensions_refuses`.
    if unsafe { prevent_extensions_refuses(obj_any) } {
        return obj_any;
    }
    if unsafe { typed_array_elements_refuse(obj_any) } {
        return obj_any;
    }
    // SAFETY: cell pointer to a valid heap object.
    unsafe { __torajs_obj_seal_mark(p) };
    // SAFETY: a NULL bag (no expando ever written) is a no-op inside.
    unsafe { __torajs_dynobj_seal_entries(__torajs_cell_expando_bag(p)) };
    obj_any
}

/// §7.3.15 SetIntegrityLevel step 3-4 — "Let status be ?
/// O.[[PreventExtensions]](). If status is false, return false", and
/// §20.1.2.{6,20} turn that false into the TypeError `Object.freeze`
/// and `Object.seal` raise.
///
/// Both of those begin at this step, and the step is the one
/// [`__torajs_anyv_prevent_extensions`] already performs correctly a
/// few lines up, Proxy arm and all. Freeze and seal went straight to
/// the header markers instead, so a proxy whose trap refused was
/// marked frozen on the proxy cell itself and the call answered
/// normally — the rule was written once, for one of the three
/// surfaces that open with it.
///
/// `true` when the caller must stop; the throw is already recorded.
///
/// # Safety
/// `obj_any` is a live cell.
unsafe fn prevent_extensions_refuses(obj_any: u64) -> bool {
    // SAFETY: the caller pinned `obj_any` to a live cell.
    if unsafe { heap_type_tag(obj_any as *const c_void) } != crate::reflect::TAG_PROXY {
        // An ordinary object never refuses, so the step cannot fail
        // and the markers below are the whole of it.
        return false;
    }
    unsafe {
        if __torajs_proxy_prevent_extensions(obj_any) == 0 {
            if __torajs_throw_check() == 0 {
                __torajs_throw_type_error(
                    c"Cannot freeze or seal: proxy 'preventExtensions' trap returned falsish"
                        .as_ptr(),
                );
            }
            return true;
        }
    }
    false
}

/// §7.3.14 step 5 on a typed array: SetIntegrityLevel defines every
/// own key `{configurable: false}`, and §10.4.5.3 refuses that for an
/// integer index — so `Object.seal` / `Object.freeze` of a typed
/// array with at least one element is a TypeError (bun's wording),
/// while an empty one seals and freezes like any object. Records the
/// throw and answers `true` when the caller must stop. Before this
/// the typed array took the header markers and read as frozen with
/// writable elements.
///
/// # Safety
/// `obj_any` is a live cell.
unsafe fn typed_array_elements_refuse(obj_any: u64) -> bool {
    let p = obj_any as *const c_void;
    if unsafe { heap_type_tag(p) } != crate::reflect_get_property_descriptor::TAG_TYPEDARRAY {
        return false;
    }
    if unsafe { __torajs_typedarray_length(obj_any) } <= 0 {
        return false;
    }
    // over an immutable buffer each element already is non-writable and
    // non-configurable (immutable-arraybuffer §10.4.5.1): both levels hold
    if unsafe { __torajs_typedarray_is_immutable(obj_any) } != 0 {
        return false;
    }
    unsafe {
        __torajs_throw_type_error(
            c"Attempting to store non-configurable property on a typed array at index: 0".as_ptr(),
        );
    }
    true
}

/// `Object.freeze(O)` — spec ES §20.1.2.6 = SetIntegrityLevel(O, frozen).
/// The frozen level implies sealed which implies non-extensible, so the
/// header flips FLAG_FROZEN + FLAG_SEALED + FLAG_NON_EXTENSIBLE together;
/// the per-entry walk clears both writable AND configurable on every
/// live DynObj bucket. Pre-fix `Object.freeze` set only FLAG_FROZEN, so
/// `getOwnPropertyDescriptor` still reported `writable: true /
/// configurable: true` on frozen buckets (test262 Object/freeze/*),
/// `Object.isSealed` answered false on a frozen object (spec: sealed
/// via level implication), and `Object.isExtensible` answered true
/// (spec: not extensible via level implication).
///
/// A typed cell (Tag::Obj struct / Arr / Closure / …) carries the
/// header markers for its layout fields and walks its expando bag
/// for the rest (see [`__torajs_anyv_seal`]). Primitives and null /
/// undef return unchanged (spec: SetIntegrityLevel on a non-Object
/// is a no-op returning the value).
///
/// # Safety
/// `obj_any` must carry a valid AnyValue bit pattern.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_anyv_freeze(obj_any: u64) -> u64 {
    if !is_cell_imm(obj_any) {
        return obj_any;
    }
    let p = obj_any as *mut c_void;
    // SetIntegrityLevel opens on `[[PreventExtensions]]`, before it
    // looks at a single key — see `prevent_extensions_refuses`.
    if unsafe { prevent_extensions_refuses(obj_any) } {
        return obj_any;
    }
    if unsafe { typed_array_elements_refuse(obj_any) } {
        return obj_any;
    }
    // SAFETY: cell pointer to a valid heap object.
    unsafe { __torajs_obj_freeze(p) };
    // FLAG_SEALED + FLAG_NON_EXTENSIBLE — frozen ⇒ sealed ⇒ non-extensible.
    // SAFETY: same.
    unsafe { __torajs_obj_seal_mark(p) };
    // Entry walk over the cell's expando bag — clears writable +
    // configurable per bucket. A NULL bag is a no-op inside.
    // SAFETY: same.
    unsafe { __torajs_dynobj_freeze_entries(__torajs_cell_expando_bag(p)) };
    obj_any
}
