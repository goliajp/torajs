//! The answers to "what spells the absent value in this slot" that
//! positions outside [`crate::ssa_lower_parse_type::parse_type`] ask from the annotation
//! alone: the parser's implicit optional-parameter default and the
//! generator desugar's completion value.

/// Does a nullish `<inner>` materialize as `Type::Any` rather than
/// as the pointer-shaped in-band collapse?
///
/// A scalar `T | null` has nowhere to PUT the null — the in-band 0
/// sentinel is a legitimate `0` / `false` — so it pays the 8B NaN-box
/// tax instead (RFC 20260710-optional-undefined-repr C4). A
/// pointer-shaped T genuinely has the bit pattern to spare and stays
/// raw. This answers from the spelling alone; an alias RESOLVING to a
/// scalar is boxed by [`crate::ssa_lower_parse_type::parse_type`] once it has resolved it.
///
/// Every position that has to spell "the absent value" for such a slot
/// asks HERE rather than restating the list — the parser's implicit
/// optional-parameter default is the second caller, and two spellings
/// of one rule is how the answers drift apart.
pub(crate) fn nullable_inner_boxes(inner: &str) -> bool {
    matches!(inner, "number" | "boolean")
}

/// Is `ann` the annotation of an optional `number` member as the parser
/// spells it (`__undef(number)`), or `number` under another nullish
/// marker, which the lowering reads alike?
pub(crate) fn is_optional_number_ann(ann: &str) -> bool {
    crate::ast::type_ann::nullish::nullish_inner(ann) == Some("number")
}

/// Does the slot spelled `inner` materialize as `Type::Any` on its own
/// — the any family, a union and a dictionary (whose values are
/// NaN-boxed)? Such a slot holds `undefined` as the plain ANY_UNDEF
/// box, so the positions that spell "the absent value" for it write
/// the plain `undefined`, never a per-type sentinel.
pub(crate) fn slot_is_any(inner: &str) -> bool {
    matches!(inner, "any" | "void" | "undefined")
        || inner.starts_with("__union(")
        || inner.starts_with("__dict(")
}
