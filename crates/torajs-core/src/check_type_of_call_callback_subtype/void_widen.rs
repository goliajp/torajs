//! Whether a check round let a `=> void` function value into a slot
//! whose calls read a value back.
//!
//! A closure literal handed to a `=> void` position whose body returns
//! a value enters through a void entry that releases the value
//! (`ssa_lower_boxed_entry::void_entry`). A typed call that reads a
//! return off such a cell's native entry reads a register the entry
//! never set. TS lets a `=> void` value into a `=> any` / `=> unknown`
//! slot, and most such slots call through the boxed entry, but not
//! every slot a generic's specialization or a joined type builds does.
//! So the round notes every admit that widens a void return, and a
//! program with one mints no void entries at all.
//!
//! The assignability lattice is a set of pure functions called from
//! every slot comparison, so the note rides beside them for the round,
//! the way `iface_witness::admit` notes its flows. A speculative
//! comparison that is later dropped notes too; that only keeps the
//! value-returning entry, which is always correct.

use std::cell::Cell;

use crate::check::Type;

thread_local! {
    static WIDENED: Cell<bool> = const { Cell::new(false) };
}

/// Forget what an earlier round noted.
pub(crate) fn begin_round() {
    WIDENED.with(|w| w.set(false));
}

/// Note an admitted `actual` into `formal` that hands a function
/// returning nothing to a slot that reads its return.
pub(crate) fn note(formal: &Type, actual: &Type) {
    if let (Type::Function(_, fret), Type::Function(_, aret)) = (formal, actual) {
        note_ret(fret, aret);
    }
}

/// [`note`] for the two returns alone. A type variable nothing bound
/// yet reads nothing: the call that binds it notes its parameters
/// again once every argument is in ([`note_bound`]).
pub(crate) fn note_ret(formal: &Type, actual: &Type) {
    let discards = |t: &Type| matches!(t, Type::Void | Type::Undefined);
    if discards(actual) && !discards(formal) && !matches!(formal, Type::TypeVar(_)) {
        WIDENED.with(|w| w.set(true));
    }
}

/// [`note`] through the wrappers a generic parameter can put around a
/// function type, `formal` already instantiated.
pub(crate) fn note_bound(formal: &Type, actual: &Type) {
    match (formal, actual) {
        (Type::Function(..), Type::Function(..)) => note(formal, actual),
        (Type::Nullable(f, _), Type::Nullable(a, _)) | (Type::Array(f), Type::Array(a)) => {
            note_bound(f, a);
        }
        (Type::Nullable(f, _), a) => note_bound(f, a),
        _ => {}
    }
}

/// Is `actual` a function returning nothing, inside the wrappers
/// [`note_bound`] looks through?
pub(crate) fn returns_nothing(actual: &Type) -> bool {
    match actual {
        Type::Function(_, ret) => matches!(**ret, Type::Void | Type::Undefined),
        Type::Nullable(a, _) | Type::Array(a) => returns_nothing(a),
        _ => false,
    }
}

/// Note a read that may meet such a value: a cast to a face whose
/// calls read a return the value does not promise (`cast_face`).
pub(crate) fn widen() {
    WIDENED.with(|w| w.set(true));
}

/// Did this round admit such a value?
pub(crate) fn seen() -> bool {
    WIDENED.with(Cell::get)
}
