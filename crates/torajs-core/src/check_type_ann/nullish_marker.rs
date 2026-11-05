//! The nullish markers an annotation spells `T | null`,
//! `T | undefined` and `T | null | undefined` with, and their readers
//! and writers.

/// Which nullish members a `T | null` / `T | undefined` annotation
/// admits besides `T`. The parser spells the three cases apart
/// (`__null(T)`, `__undef(T)`, `__nullish(T)`); `null | undefined`
/// with no other member is `__nullish(never)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Nullish {
    Null,
    Undefined,
    Both,
}

impl Nullish {
    /// The marker's opening text, parenthesis included.
    pub(crate) const fn marker(self) -> &'static str {
        match self {
            Nullish::Null => "__null(",
            Nullish::Undefined => "__undef(",
            Nullish::Both => "__nullish(",
        }
    }

    /// The members either side admits.
    pub(crate) fn join(self, other: Nullish) -> Nullish {
        if self == other { self } else { Nullish::Both }
    }

    /// The annotations of the members admitted.
    pub(crate) const fn members(self) -> &'static [&'static str] {
        match self {
            Nullish::Null => &["null"],
            Nullish::Undefined => &["undefined"],
            Nullish::Both => &["null", "undefined"],
        }
    }
}

/// Which nullish members `ann` admits and the text after the marker's
/// opening parenthesis (closing parenthesis included), when `ann`
/// starts with one of the three nullish markers.
pub(crate) fn nullish_marker(ann: &str) -> Option<(Nullish, &str)> {
    [Nullish::Null, Nullish::Undefined, Nullish::Both]
        .into_iter()
        .find_map(|n| ann.strip_prefix(n.marker()).map(|rest| (n, rest)))
}

/// Does `ann` start with a nullish marker?
pub(crate) fn is_nullish_marker(ann: &str) -> bool {
    nullish_marker(ann).is_some()
}

/// `inner` admitting the nullish members `n` as well.
pub(crate) fn spell_nullish(n: Nullish, inner: &str) -> String {
    format!("{}{inner})", n.marker())
}

/// Does a nullish marker appear anywhere in `ann`?
pub(crate) fn contains_nullish_marker(ann: &str) -> bool {
    [Nullish::Null, Nullish::Undefined, Nullish::Both]
        .into_iter()
        .any(|n| ann.contains(n.marker()))
}

/// `ann` with every nullish marker spelled `__nullish(`, for comparing
/// two annotations that only the members they admit set apart.
pub(crate) fn nullish_key(ann: &str) -> String {
    ann.replace(Nullish::Null.marker(), Nullish::Both.marker())
        .replace(Nullish::Undefined.marker(), Nullish::Both.marker())
}

/// `ann` admitting `n` as well: a nullish marker already there takes
/// the extra members, anything else is wrapped.
pub(crate) fn add_nullish(ann: &str, n: Nullish) -> String {
    match nullish_marker(ann).zip(nullish_inner(ann)) {
        Some(((m, _), inner)) => spell_nullish(m.join(n), inner),
        None => spell_nullish(n, ann),
    }
}

/// `ann` with its opening `from` (under a nullish marker too) spelled
/// `to`; any other annotation as it is.
pub(crate) fn retag_opening(ann: &str, from: &str, to: &str) -> String {
    let (marker, rest) = nullish_marker(ann).map_or(("", ann), |(n, r)| (n.marker(), r));
    match rest.strip_prefix(from) {
        Some(rest) => format!("{marker}{to}{rest}"),
        None => ann.to_string(),
    }
}

/// An optional slot's annotation: `x?: T` reads `T | undefined`.
pub(crate) fn optional_ann(ann: String, optional: bool) -> String {
    if optional {
        add_nullish(&ann, Nullish::Undefined)
    } else {
        ann
    }
}

/// The annotation inside a nullish marker whose parenthesis closes at
/// the end of `ann`.
pub(crate) fn nullish_inner(ann: &str) -> Option<&str> {
    let (_, rest) = nullish_marker(ann)?;
    let close = super::markers::find_close_paren(rest)?;
    (close + 1 == rest.len()).then(|| &rest[..close])
}

/// The annotation inside a nullish marker, or the annotation itself
/// when it carries none.
///
/// For a lookup keyed by the annotation's own text — "is this the
/// name of a known class?" — the wrapper is noise: which class a
/// binding nominally IS does not change because it may also hold
/// undefined, and the type carries that second fact already. Two
/// such lookups (the `let` position and the parameter position) each
/// answered None on a wrapped name, and both of their consumers read
/// None as "no nominal info, allow it" — so a `readonly` write and a
/// `private` read from outside the class stopped being refused,
/// quietly. `f(c?: C)` is the shape that reaches it without anyone
/// writing a union: an optional parameter IS `__undef(C)`.
pub(crate) fn strip_nullish(ann: &str) -> &str {
    nullish_inner(ann).unwrap_or(ann)
}
