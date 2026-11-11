//! Can this program run source text it did not ship compiled?
//!
//! ECMA-262 has two doors to it: `eval` (§19.2.1) and the Function
//! constructor (§20.2.1.1). Every whole-program proof that assumes it
//! sees all the code the program runs gives up when the program can
//! reach either door, and each used to keep its own spelling of the
//! two names. They read this one instead, as does the parser's census
//! ([`super::source_dunder_idents::ProgramCensus`]), so the name set is
//! written once.
//!
//! Where a proof looks for a name (a bare identifier, a member, a
//! string key) is still the proof's own: it knows which roads its
//! assumption depends on.

/// A global whose value runs a string as code: `eval` or `Function`.
pub(crate) fn names_code_global(name: &str) -> bool {
    matches!(name, "eval" | "Function")
}
