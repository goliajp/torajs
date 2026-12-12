//! Universal heap-object header + non-atomic refcount primitives for
//! the torajs AOT TypeScript runtime.
//!
//! Layer 1 of the torajs runtime crate stack: every refcounted heap
//! value carries a [`HeapHeader`] at offset 0; assignment paths call
//! `inc_ref()`, drop paths call `dec_ref()` to decide whether to
//! free + walk children. The FFI surface (the
//! `__torajs_rc_inc` / `__torajs_rc_dec` symbols toolchain-emitted
//! code calls) is preserved exactly via the
//! [`__torajs_rc_inc`] / [`__torajs_rc_dec`] thin shims at the
//! bottom of this file.
//!
//! ## Design — Rust-native, not a C transcription
//!
//! Rather than mirror the C signatures verbatim, the *inner* API is
//! built around Rust idioms:
//!
//! - **`inc_ref()` / `dec_ref()`** are [`HeapHeaderRc`] methods on
//!   the header struct, taking `&mut self`. The static-literal /
//!   refcount-saturate / WeakRef-hook logic lives on the struct,
//!   not in free fns that re-read raw bytes.
//! - **[`DropPolicy`]** is a real enum (`Keep` / `Free`) instead of
//!   a `-> i32` with `0 / 1` magic values. Callers `match` on it.
//! - **[`Color`]** is a 4-variant enum (`Black` / `Gray` / `Purple`
//!   / `White`) for the Bacon-Rajan cycle collector, swapped via
//!   `HeapHeader::set_color()` + read via `header.color()` instead
//!   of `(header.flags & COLOR_MASK) >> COLOR_SHIFT` bit-twiddle at
//!   every call site.
//! - **[`Tag`]** is a 18-variant enum for the per-value type tag
//!   that drives dispatch in `__torajs_value_drop_heap`. Per-type
//!   sub-crates will (in P3+) consume `header.tag()` rather than
//!   re-declaring `#define __TORAJS_TAG_*` constants.
//! - **[`AnySlotTag`]** the same shape for the 16-byte `Array<Any>`
//!   slot tag field (orthogonal to `HeapHeader.flags`).
//!
//! The FFI surface ([`__torajs_rc_inc`] / [`__torajs_rc_dec`]) is a
//! thin pointer-to-reference adapter — null-check + unsafe reborrow
//! + delegate to the method. Less than 10 lines each.
//!
//! ## Layout
//!
//! The header layout, tags, flag bits and color field are defined in
//! torajs-abi, shared with the compiler, and re-exported here under
//! their old paths. The cycle collector reads and writes the color at
//! [`COLOR_SHIFT`] / [`COLOR_MASK`]; no other flag may overlap it.
//!
//! ## Non-atomic, single-threaded
//!
//! tora's runtime is single-threaded today (JS spec's single
//! event-loop model). `refcount` is plain `u32` — `AtomicU32` would
//! compile to identical asm under `Ordering::Relaxed` and risks
//! inhibiting LLVM auto-vectorize on batched walks. When threading
//! lands, a new variant API will be added explicitly.
//!
//! ## Safety
//!
//! All methods take `&mut self`, which Rust enforces by reference
//! aliasing rules. The FFI wrappers ([`__torajs_rc_inc`] /
//! [`__torajs_rc_dec`]) take raw `*mut c_void`; callers there
//! guarantee the pointer is null or refers to a live `HeapHeader`.
//! Single-threaded invariant is contract, not enforced.

// Plain `std` crate. Tried `#![no_std]` + custom `panic_handler`
// for tighter staticlib size but it tripped two stable-rustc
// issues:
//
//  1. `cargo test --workspace --release` insists on building the
//     `staticlib` variant under unwind-panics regardless of
//     workspace `[profile.test]` / `[profile.release]` panic
//     settings, so no_std staticlib + precompiled core =
//     "unwinding panics not supported without std" error.
//  2. Multiple no_std staticlibs each defining their own
//     `#[panic_handler]` conflict on the lang item.
//
// Accepting std-flavored staticlibs is the practical answer. The
// `rust_begin_unwind` duplicate between multiple std-bearing
// staticlibs is tolerated at user-binary link time: torajs-link
// pulls archive members on demand and does not reject the
// overlap, so every `tr build` user binary links cleanly. Note
// that `cargo test --workspace --release` still hits a duplicate
// at the in-process Rust test binary link — per-crate testing
// (`cargo test -p <crate> --release`) is the acceptance gate
// variant for now (project status memory captures this).
//
// std is a Rust language primitive (not a crates.io dep) so this
// does not violate vision #4 (0 deps): `cargo tree -p torajs-rc`
// shows zero dependencies. Post-LTO dead-strip removes every
// symbol the final user binary doesn't reference — rc_inc /
// rc_dec pull in no std code.

use std::ffi::c_void;

pub mod builtin_proto;
pub mod class_touched;
pub mod extensible;
mod undef_f64;
pub use undef_f64::F64_UNDEF_SENTINEL_BITS;
pub mod freeze;
pub mod in_op_any;
mod in_op_family;
pub mod instanceof_any;
pub mod is_array;

// __torajs_value_drop_heap (the universal heap-typed drop dispatch)
// lives in its own torajs-value-drop sub-crate, NOT in torajs-rc.
// Rationale: torajs-rc is in many Cargo dep trees (torajs-arr,
// torajs-anyvalue, etc.) whose own cargo tests stub the symbol
// locally; an rlib-resident dispatch would LTO-collide with those
// stubs ("Linking globals named '__torajs_value_drop_heap': symbol
// multiply defined!"). Keeping the dispatch in a sibling crate
// nobody adds as a Cargo dep ensures the rlib graph stays clean
// while libtorajs_value_drop.a still co-links at `tr build` time.

// The header, its tags, flags and cycle color, and the Any-slot tag
// are defined in torajs-abi, shared with the compiler; the refcount
// operations on them live here.
pub use torajs_abi::{AnySlotTag, HeapHeader};

pub mod any_method;
pub mod any_method_buffer;
pub mod any_method_date;
pub mod any_method_family;
pub mod any_method_intern;
pub mod any_method_iter;
pub mod any_method_meta;
pub mod any_method_regexp;
pub use torajs_abi::{arr_kind, color, flags};
pub mod collection_kind;
pub mod ns_own_key;
pub mod ns_static;
pub mod ns_static_judge;
pub mod null_guard;
pub mod undef_cell;
pub use any_method::{
    ANY_METHOD_ADD, ANY_METHOD_ANCHOR, ANY_METHOD_APPLY, ANY_METHOD_ARR_TO_STRING, ANY_METHOD_AT,
    ANY_METHOD_BIG, ANY_METHOD_BIND, ANY_METHOD_BLINK, ANY_METHOD_BOLD, ANY_METHOD_CALL,
    ANY_METHOD_CATCH, ANY_METHOD_CHAR_AT, ANY_METHOD_CHAR_CODE_AT, ANY_METHOD_CLEAR,
    ANY_METHOD_CODE_POINT_AT, ANY_METHOD_COMPILE, ANY_METHOD_CONCAT, ANY_METHOD_CONSTRUCTOR_SLOT,
    ANY_METHOD_COPY_WITHIN, ANY_METHOD_DEFINE_GETTER, ANY_METHOD_DEFINE_SETTER, ANY_METHOD_DELETE,
    ANY_METHOD_DIFFERENCE, ANY_METHOD_ENDS_WITH, ANY_METHOD_ENTRIES, ANY_METHOD_ERROR_TO_STRING,
    ANY_METHOD_EVERY, ANY_METHOD_EXEC, ANY_METHOD_FILL, ANY_METHOD_FILTER, ANY_METHOD_FINALLY,
    ANY_METHOD_FIND, ANY_METHOD_FIND_INDEX, ANY_METHOD_FIND_LAST, ANY_METHOD_FIND_LAST_INDEX,
    ANY_METHOD_FIXED, ANY_METHOD_FLAT, ANY_METHOD_FLAT_MAP, ANY_METHOD_FN_HAS_INSTANCE,
    ANY_METHOD_FN_PROTO_LENGTH_SLOT, ANY_METHOD_FN_PROTO_NAME_SLOT, ANY_METHOD_FONTCOLOR,
    ANY_METHOD_FONTSIZE, ANY_METHOD_FOR_EACH, ANY_METHOD_GET, ANY_METHOD_GET_DESCRIPTION,
    ANY_METHOD_GET_FLAGS, ANY_METHOD_GET_OR_INSERT, ANY_METHOD_GET_OR_INSERT_COMPUTED,
    ANY_METHOD_GET_RESIZABLE, ANY_METHOD_GET_SIZE, ANY_METHOD_HAS, ANY_METHOD_HAS_OWN_PROPERTY,
    ANY_METHOD_INCLUDES, ANY_METHOD_INDEX_OF, ANY_METHOD_INTERSECTION, ANY_METHOD_IS_DISJOINT_FROM,
    ANY_METHOD_IS_PROTOTYPE_OF, ANY_METHOD_IS_SUBSET_OF, ANY_METHOD_IS_SUPERSET_OF,
    ANY_METHOD_IS_WELL_FORMED, ANY_METHOD_ITALICS, ANY_METHOD_JOIN, ANY_METHOD_KEYS,
    ANY_METHOD_LAST_INDEX_OF, ANY_METHOD_LINK, ANY_METHOD_LOCALE_COMPARE, ANY_METHOD_LOOKUP_GETTER,
    ANY_METHOD_LOOKUP_SETTER, ANY_METHOD_MAP, ANY_METHOD_MATCH, ANY_METHOD_MATCH_ALL,
    ANY_METHOD_NEXT, ANY_METHOD_NORMALIZE, ANY_METHOD_OBJECT_TO_STRING, ANY_METHOD_PAD_END,
    ANY_METHOD_PAD_START, ANY_METHOD_POP, ANY_METHOD_PROPERTY_IS_ENUMERABLE, ANY_METHOD_PROTO_GET,
    ANY_METHOD_PROTO_SET, ANY_METHOD_PUSH, ANY_METHOD_REDUCE, ANY_METHOD_REDUCE_RIGHT,
    ANY_METHOD_REPEAT, ANY_METHOD_REPLACE, ANY_METHOD_REPLACE_ALL, ANY_METHOD_RESIZE,
    ANY_METHOD_REVERSE, ANY_METHOD_SEARCH, ANY_METHOD_SET, ANY_METHOD_SET_FROM_BASE64,
    ANY_METHOD_SET_FROM_HEX, ANY_METHOD_SHIFT, ANY_METHOD_SLICE, ANY_METHOD_SMALL, ANY_METHOD_SOME,
    ANY_METHOD_SORT, ANY_METHOD_SPLICE, ANY_METHOD_SPLIT, ANY_METHOD_STARTS_WITH,
    ANY_METHOD_STR_ITERATOR, ANY_METHOD_STRIKE, ANY_METHOD_SUB, ANY_METHOD_SUBARRAY,
    ANY_METHOD_SUBSTR, ANY_METHOD_SUBSTRING, ANY_METHOD_SUP, ANY_METHOD_SYMBOL_TO_STRING,
    ANY_METHOD_SYMBOL_VALUE_OF, ANY_METHOD_SYMMETRIC_DIFFERENCE, ANY_METHOD_TEST, ANY_METHOD_THEN,
    ANY_METHOD_THROW_TYPE_ERROR, ANY_METHOD_TO_BASE64, ANY_METHOD_TO_EXPONENTIAL,
    ANY_METHOD_TO_FIXED, ANY_METHOD_TO_HEX, ANY_METHOD_TO_JSON, ANY_METHOD_TO_LOCALE_LOWER_CASE,
    ANY_METHOD_TO_LOCALE_STRING, ANY_METHOD_TO_LOCALE_UPPER_CASE, ANY_METHOD_TO_LOWER_CASE,
    ANY_METHOD_TO_PRECISION, ANY_METHOD_TO_REVERSED, ANY_METHOD_TO_SORTED, ANY_METHOD_TO_SPLICED,
    ANY_METHOD_TO_STRING, ANY_METHOD_TO_UPPER_CASE, ANY_METHOD_TO_WELL_FORMED, ANY_METHOD_TRANSFER,
    ANY_METHOD_TRANSFER_TO_FIXED_LENGTH, ANY_METHOD_TRIM, ANY_METHOD_TRIM_END,
    ANY_METHOD_TRIM_START, ANY_METHOD_UNION, ANY_METHOD_UNKNOWN, ANY_METHOD_UNSHIFT,
    ANY_METHOD_VALUE_OF, ANY_METHOD_VALUES, ANY_METHOD_WITH, ANY_RPROP_DOT_ALL, ANY_RPROP_FLAGS,
    ANY_RPROP_GLOBAL, ANY_RPROP_IGNORE_CASE, ANY_RPROP_LAST_INDEX, ANY_RPROP_MULTILINE,
    ANY_RPROP_SOURCE, ANY_RPROP_STICKY, ANY_RPROP_UNICODE, ANY_WPROP_ARR_LENGTH,
    any_regexp_prop_id,
};
pub use any_method_date::*;
pub use any_method_intern::any_method_id;
pub use any_method_meta::{any_method_meta, any_method_meta_for};
pub use ns_static::{
    NS_STATIC_UNKNOWN, NsStaticRow, ns_static_id, ns_static_is_deleted, ns_static_mark_deleted,
    ns_static_meta,
};
pub use torajs_abi::arr_kind::{
    ARR_ELEM_KIND_MASK, ARR_ELEM_KIND_SHIFT, ARR_KIND_BOOL, ARR_KIND_F64, ARR_KIND_HEAP,
    ARR_KIND_I64, ARR_KIND_INLINE, ARR_KIND_UNSET,
};
pub use torajs_abi::color::{COLOR_MASK, COLOR_SHIFT, Color};
pub use torajs_abi::flags::*;

pub mod str_wtf8;
pub use torajs_abi::tag::{self, FAMILY_CLASS_SHIFT, FAMILY_KIND_SHIFT, Tag};

pub mod closure_entry;
pub mod obj_entry;

// ============================================================
// Decrement verdict
// ============================================================

/// Verdict returned by [`HeapHeaderRc::dec_ref`]. `Free` tells the
/// caller to walk owned children + free the memory; `Keep` says
/// the object still has live refs (or is a static literal — same
/// "don't free" outcome).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropPolicy {
    /// Refcount > 0 after decrement, or no decrement happened
    /// (static literal / null caller branch). Caller leaves the
    /// memory alone.
    Keep,
    /// Refcount transitioned to zero. Caller drops children +
    /// frees. The WeakRef hook has already fired by the time
    /// this is returned, so subsequent free is safe.
    Free,
}

// The WeakRef hook on the hit-zero path lives in `weak_gate` (the
// live-observer count is read here before the call goes out).
pub mod weak_gate;

// ============================================================
// Refcount-underflow detector (opt-in, off by default)
// ============================================================

/// No-op unless `--cfg torajs_rc_underflow_detect` is set. See
/// [`HeapHeaderRc::dec_ref`]'s "Underflow" section for what an underflow
/// means and why it has to be detected here rather than where it
/// crashes.
#[cfg(not(torajs_rc_underflow_detect))]
#[inline(always)]
fn report_underflow(_count_before_dec: u32) {}

/// Detector build — writes one line per underflow to stderr and lets
/// the program continue, so a single run reports EVERY underflow it
/// hits instead of stopping at the first. Aborting would be the
/// fail-fast choice, but the flag exists to take a census of a defect
/// class that is currently invisible to the gate, and a census needs
/// the whole run.
///
/// `write(2)` directly: an AOT artifact reaches this before Rust's std
/// io is initialized, where `eprintln!` takes SIGBUS.
#[cfg(torajs_rc_underflow_detect)]
#[inline]
fn report_underflow(count_before_dec: u32) {
    if count_before_dec != 0 {
        return;
    }
    unsafe extern "C" {
        fn write(fd: i32, buf: *const c_void, n: usize) -> isize;
    }
    let msg = b"__TORAJS_RC_UNDERFLOW__\n";
    unsafe { write(2, msg.as_ptr() as *const c_void, msg.len()) };
}

// ============================================================
// Refcount operations on the header
// ============================================================

/// The header operations that belong to the refcount runtime: reading
/// the tag and color as enums, and the inc / dec protocol with its
/// static-literal bypass and WeakRef hook. The plain field reads and
/// writes are inherent methods of [`HeapHeader`] in torajs-abi.
pub trait HeapHeaderRc {
    /// Read the [`Tag`]. `type_tag` holds a `Tag` discriminant: every
    /// allocation writes one.
    fn tag(&self) -> Tag;

    /// Read the current cycle-collector [`Color`].
    fn color(&self) -> Color;

    /// Increment the refcount. No-op for static literals. Returns the
    /// new refcount.
    fn inc_ref(&mut self) -> u32;

    /// Decrement the refcount. Returns [`DropPolicy::Free`] iff the
    /// refcount transitioned to zero (the caller walks and frees);
    /// static literals return [`DropPolicy::Keep`].
    ///
    /// On the hit-zero path, fires torajs-weak's target-dying hook
    /// (through [`weak_gate::notify_target_dying`], which skips the
    /// call when no weak observer is alive) so any live `WeakRef` to
    /// this object can NULL its target ptr before the caller's free.
    ///
    /// ## Underflow
    ///
    /// A dec against a count already at zero means the block was
    /// freed and something released it again — the codegen handed two
    /// owners one reference. `0 - 1` wraps to `u32::MAX`, which reads
    /// as "many owners", so the corpse is never freed again and never
    /// scrubbed from the cycle-root buffer; the crash lands later and
    /// elsewhere.
    ///
    /// `--cfg torajs_rc_underflow_detect` reports each one to stderr
    /// so an underflow scan over the conformance cases can attribute
    /// it to a case. Without the flag [`report_underflow`] is an empty
    /// body taking no arguments it reads — the branch lives inside it,
    /// not here, so the hot path has nothing to optimize away.
    fn dec_ref(&mut self) -> DropPolicy;
}

impl HeapHeaderRc for HeapHeader {
    #[inline]
    fn tag(&self) -> Tag {
        // SAFETY: `type_tag` is one of the `Tag` discriminants, and
        // `Tag` is `repr(u16)`.
        unsafe { core::mem::transmute::<u16, Tag>(self.type_tag) }
    }

    #[inline]
    fn color(&self) -> Color {
        let bits = self.flags & COLOR_MASK;
        // SAFETY: COLOR_MASK is exactly the 2 bits used by `Color`;
        // any value of those 2 bits is one of the 4 variants.
        unsafe { core::mem::transmute::<u16, Color>(bits) }
    }

    #[inline]
    fn inc_ref(&mut self) -> u32 {
        if self.is_static_literal() {
            return self.refcount;
        }
        self.refcount += 1;
        self.refcount
    }

    #[inline]
    fn dec_ref(&mut self) -> DropPolicy {
        if self.is_static_literal() {
            return DropPolicy::Keep;
        }
        report_underflow(self.refcount);
        self.refcount -= 1;
        if self.refcount == 0 {
            // SAFETY: the cell is still valid here; the hook inspects
            // the WeakRef registry by pointer identity.
            unsafe {
                weak_gate::notify_target_dying(self as *mut HeapHeader as *mut c_void);
            }
            DropPolicy::Free
        } else {
            DropPolicy::Keep
        }
    }
}

// FFI shims (`__torajs_rc_inc` / `__torajs_rc_dec`) live in
// `ffi.rs`; they're re-exported at crate root just below so
// external callers can keep writing `torajs_rc::__torajs_rc_inc` /
// `_dec` without rewriting import paths.

pub mod ffi;
pub use ffi::{__torajs_rc_dec, __torajs_rc_inc, rc_dec_cell, rc_inc_cell};

#[cfg(test)]
mod tests {
    use super::*;

    // Tests link against the WeakRef hook declared `extern "C"` in
    // the main module. The unit-test binary has no
    // runtime_weakref.c to provide it, so we stub the symbol here.
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn __torajs_weakref_target_dying(_target: *mut c_void) {}

    // ---- Methods ----

    #[test]
    fn inc_ref_increments_and_returns_new_value() {
        let mut h = HeapHeader::new(Tag::Str);
        assert_eq!(h.inc_ref(), 2);
        assert_eq!(h.inc_ref(), 3);
        assert_eq!(h.refcount, 3);
    }

    #[test]
    fn inc_ref_skips_static_literals() {
        let mut h = HeapHeader::new(Tag::Str);
        h.flags |= FLAG_STATIC_LITERAL;
        for _ in 0..100 {
            assert_eq!(h.inc_ref(), 1);
        }
        assert_eq!(h.refcount, 1);
    }

    #[test]
    fn dec_ref_keeps_when_count_above_zero() {
        let mut h = HeapHeader {
            refcount: 3,
            type_tag: Tag::Obj as u16,
            flags: 0,
        };
        assert_eq!(h.dec_ref(), DropPolicy::Keep);
        assert_eq!(h.refcount, 2);
        assert_eq!(h.dec_ref(), DropPolicy::Keep);
        assert_eq!(h.refcount, 1);
    }

    #[test]
    fn dec_ref_signals_free_on_transition_to_zero() {
        let mut h = HeapHeader::new(Tag::Obj);
        assert_eq!(h.dec_ref(), DropPolicy::Free);
        assert_eq!(h.refcount, 0);
    }

    #[test]
    fn dec_ref_skips_static_literals() {
        let mut h = HeapHeader {
            refcount: 1,
            type_tag: Tag::Str as u16,
            flags: FLAG_STATIC_LITERAL,
        };
        for _ in 0..100 {
            assert_eq!(h.dec_ref(), DropPolicy::Keep);
        }
        assert_eq!(h.refcount, 1);
    }

    #[test]
    fn balanced_inc_dec_pair_is_stable() {
        let mut h = HeapHeader::new(Tag::Obj);
        for _ in 0..1000 {
            h.inc_ref();
            assert_eq!(h.dec_ref(), DropPolicy::Keep);
        }
        assert_eq!(h.refcount, 1);
    }

    // ---- Color + flag methods ----

    #[test]
    fn color_round_trips_through_set() {
        let mut h = HeapHeader::new(Tag::Obj);
        assert_eq!(h.color(), Color::Black); // default
        h.set_color(Color::Purple);
        assert_eq!(h.color(), Color::Purple);
        h.set_color(Color::White);
        assert_eq!(h.color(), Color::White);
        h.set_color(Color::Gray);
        assert_eq!(h.color(), Color::Gray);
        h.set_color(Color::Black);
        assert_eq!(h.color(), Color::Black);
    }

    #[test]
    fn set_color_preserves_other_flags() {
        let mut h = HeapHeader::new(Tag::Obj);
        h.flags |= FLAG_FROZEN | FLAG_BUFFERED;
        h.set_color(Color::Purple);
        assert!(h.is_frozen());
        assert!(h.is_buffered());
        assert_eq!(h.color(), Color::Purple);
    }

    #[test]
    fn flag_query_methods_read_correct_bits() {
        let mut h = HeapHeader::new(Tag::Str);
        assert!(!h.is_static_literal());
        assert!(!h.is_frozen());
        assert!(!h.is_buffered());
        assert!(!h.is_arr_any());
        assert!(!h.is_split_block());
        h.flags =
            FLAG_STATIC_LITERAL | FLAG_FROZEN | FLAG_ARR_ANY | FLAG_SPLIT_BLOCK | FLAG_BUFFERED;
        assert!(h.is_static_literal());
        assert!(h.is_frozen());
        assert!(h.is_buffered());
        assert!(h.is_arr_any());
        assert!(h.is_split_block());
    }

    #[test]
    fn set_buffered_toggles_only_buffered_bit() {
        let mut h = HeapHeader::new(Tag::Obj);
        h.flags = FLAG_FROZEN | FLAG_STATIC_LITERAL;
        assert!(!h.is_buffered());
        h.set_buffered(true);
        assert!(h.is_buffered());
        assert!(h.is_frozen()); // preserved
        assert!(h.is_static_literal()); // preserved
        h.set_buffered(false);
        assert!(!h.is_buffered());
        assert!(h.is_frozen());
    }

    #[test]
    fn tag_round_trips_through_set() {
        let mut h = HeapHeader::new(Tag::Str);
        assert_eq!(h.tag(), Tag::Str);
        h.set_tag(Tag::Promise);
        assert_eq!(h.tag(), Tag::Promise);
        assert_eq!(h.type_tag, 8);
        h.set_tag(Tag::DynObj);
        assert_eq!(h.tag(), Tag::DynObj);
        assert_eq!(h.type_tag, 14);
    }

    // FFI wrapper tests live in `ffi.rs`'s inline `#[cfg(test)]`
    // module — they exercise `__torajs_rc_inc` / `__torajs_rc_dec`
    // directly there, and the `__torajs_weakref_target_dying`
    // stub above links into the same test binary.
}
