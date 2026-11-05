//! Which declared types this reader carries.

/// Whether the annotation `ann` names no type but a primitive one: a
/// named type would resolve against the importer's own declarations,
/// not the declaration file's.
pub(super) fn primitive_only(ann: &str) -> bool {
    const KNOWN: &[&str] = &[
        "number",
        "string",
        "boolean",
        "bigint",
        "symbol",
        "any",
        "unknown",
        "void",
        "undefined",
        "null",
        "never",
        "__fn",
        "__rest",
        "__null",
        "__undef",
        "__nullish",
    ];
    !ann.contains(['"', '\'', '`'])
        && ann
            .split(|c: char| !(c.is_alphanumeric() || c == '_' || c == '$'))
            .all(|w| w.is_empty() || KNOWN.contains(&w))
}
