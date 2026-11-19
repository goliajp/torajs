//! The identifier-name test the parser and the formatter share, free of
//! any `Parser` state.

/// V3-18 wedge — recognise a syntactic IdentifierName per JS spec
/// §11.6.2: ASCII letters / `_` / `$` for the first byte; same set
/// plus digits for the rest. Used to fold `obj["x"]` into
/// `obj.x` at parse time when the bracket-index is a string
/// literal whose content is a legal identifier; non-ident strings
/// (`obj["a-b"]`, `obj["1"]`, `obj[""]`) stay as Index so the
/// existing Array / String paths handle them.
pub(crate) fn is_identifier_name(s: &str) -> bool {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return false;
    }
    let first = bytes[0];
    if !(first.is_ascii_alphabetic() || first == b'_' || first == b'$') {
        return false;
    }
    for &b in &bytes[1..] {
        if !(b.is_ascii_alphanumeric() || b == b'_' || b == b'$') {
            return false;
        }
    }
    true
}
