//! `__torajs_key_cell_inspect_hidden` — the keys bun's inspect
//! leaves out. The object being printed (`own`) shows no
//! non-enumerable key at all; an object on its prototype chain shows
//! them, as a class's methods are, and so does a printed Error. All
//! leave out:
//!
//! - `constructor`, always — a class prototype's back-pointer, and a
//!   plain object's own `constructor: 1` goes with it;
//! - the runtime's own `\0proto` [[Prototype]] slot (an
//!   `Object.create(p)` object carries one; it is not a property);
//! - `__proto__` when it is non-enumerable — an enumerable own data
//!   property of that name (`defineProperty(o, "__proto__", …)`)
//!   still prints;
//! - the `@@toStringTag` key — its value becomes the block's name
//!   prefix (`X { … }`) instead of a row (`obj_name.rs`).
//!
//! That is bun's FAST walk (`structure->forEachProperty`). An object
//! bun cannot walk that way — one with an accessor property, an
//! array-index key, or an own `__proto__`
//! (`canPerformFastPropertyEnumerationForIterationBun`) — and an
//! object whose fast walk printed nothing at all (`anyHits`, the
//! `restart` label) take the SLOW walk (`getOwnPropertyNames`), which
//! hides `__proto__` and `@@toStringTag` only when they are
//! non-enumerable: `{ [Symbol.toStringTag]: "T" }` prints
//! `T { [Symbol(Symbol.toStringTag)]: "T" }`, and an array's
//! enumerable tag prints as a row. `slow` picks the walk.
//!
//! Shared by the dynobj, struct-expando and array-props walkers so
//! the three faces cannot drift on which keys they hide.

use core::ffi::c_void;

use torajs_rc::Tag;
use torajs_rc::str_wtf8::StrWtf8;

use super::formatters::heap_type_tag;

unsafe extern "C" {
    /// torajs-str — the well-known Symbol singleton by registry
    /// index (13 = `Symbol.toStringTag`).
    fn __torajs_symbol_well_known(idx: i64) -> *mut c_void;
}

const WK_TO_STRING_TAG: i64 = 13;
/// `enumerable` — bit 1 of the dynobj entry's W/E/C flags (mirror of
/// torajs-dynobj's `BUCKET_FLAG_ENUMERABLE`).
const FLAG_ENUMERABLE: u64 = 1 << 1;

/// 1 when `console.log` leaves this own key out, 0 when it prints.
/// `flags` are the entry's W/E/C bits (`__torajs_dynobj_iter_flags`);
/// `slow` is 1 on bun's slow walk (module doc), `own` is 1 when the
/// key belongs to the object being printed, 0 on its prototype chain
/// and for an Error, whose rows all print.
///
/// # Safety
///
/// `key` is NULL (answers 0) or a live Str / Substr / Symbol cell.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn __torajs_key_cell_inspect_hidden(
    key: *const c_void,
    flags: u64,
    slow: i32,
    own: i32,
) -> i32 {
    if key.is_null() {
        return 0;
    }
    if own != 0 && flags & FLAG_ENUMERABLE == 0 {
        return 1;
    }
    let dont_enum_only = slow != 0 && flags & FLAG_ENUMERABLE != 0;
    if unsafe { heap_type_tag(key) } == Tag::Symbol as u16 {
        let tag_sym = unsafe { __torajs_symbol_well_known(WK_TO_STRING_TAG) };
        return (!dont_enum_only && !tag_sym.is_null() && core::ptr::eq(key, tag_sym)) as i32;
    }
    let spelling = unsafe { StrWtf8::of(key) };
    let bytes = spelling.as_bytes();
    // `constructor` always; `\0proto` is the runtime's own
    // [[Prototype]] slot (`member_get_own::PROTO_SLOT_KEY`) and
    // `\0unit` a unit class object's tag record, never properties the
    // program can see. A `__priv_` row is a PRIVATE element: §7.3
    // keeps those off every reflection face, and inspect is one
    // (`console.log(new C())` printed `__priv_C__m` next to the real
    // methods). torajs-meta's own-keys walks answer a DIFFERENT
    // question at `obj_own_keys_key_shape::key_is_hidden_own` (it
    // reports `constructor`, inspect does not) and this crate cannot
    // reach it anyway — torajs-meta depends on torajs-anyvalue.
    if bytes == b"constructor"
        || bytes == b"\x00proto"
        || bytes == b"\x00unit"
        || bytes.starts_with(b"__priv_")
    {
        return 1;
    }
    (bytes == b"__proto__" && !dont_enum_only && (slow != 0 || flags & FLAG_ENUMERABLE == 0)) as i32
}
