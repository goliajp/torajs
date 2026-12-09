//! Array methods whose element-typed result may be `undefined`.

/// True for the array methods that answer an element or, when there is
/// none, `undefined`: `at` out of range (§23.1.3.1 step 6), `find` /
/// `findLast` without a match, `pop` / `shift` on an empty array. The
/// checker types the result as the element type, so every reader that
/// must tell the miss apart asks this one list.
pub(crate) fn elem_call_may_miss(name: &str) -> bool {
    matches!(name, "at" | "find" | "findLast" | "pop" | "shift")
}
