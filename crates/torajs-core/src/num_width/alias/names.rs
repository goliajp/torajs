//! Reading names out of an annotation spelling.

use crate::ast::type_ann::{array, kw};

/// Maximal identifier runs in an annotation spelling.
pub(super) fn ident_tokens(ann: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let bytes = ann.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if c.is_ascii_alphabetic() || c == '_' || c == '$' {
            let start = i;
            while i < bytes.len() {
                let d = bytes[i] as char;
                if d.is_ascii_alphanumeric() || d == '_' || d == '$' || d == '%' {
                    i += 1;
                } else {
                    break;
                }
            }
            out.push(&ann[start..i]);
        } else {
            i += 1;
        }
    }
    out
}

/// `(name, array depth)` when an annotation spelling is a plain named
/// reference: optionally null-unioned — the parser normalizes
/// `T | null` to a `__null(T)` wrapper — and optionally
/// `[]`-suffixed per array layer (inside or outside the wrapper).
/// Raw `| null` / `| undefined` arms are also peeled in case an
/// un-normalized spelling reaches here. Anything richer (inline
/// objects, `__fn(..)`, multi-arm unions) returns None — the union is
/// skipped and the layout keeps its parse width, so a fract write
/// stays the loud assign-mismatch panic, never silent-wrong.
pub(in crate::num_width) fn named_ref(ann: &str) -> Option<(&str, usize)> {
    let mut base: Option<&str> = None;
    for arm in ann.split('|') {
        let t = arm.trim();
        if t == kw::NULL || t == kw::UNDEFINED {
            continue;
        }
        if base.is_some() {
            return None;
        }
        base = Some(t);
    }
    let mut t = base?;
    let mut depth = 0;
    loop {
        if let Some(inner) = crate::ast::type_ann::nullish::nullish_marker(t)
            .map(|(_, r)| r)
            .and_then(|r| r.strip_suffix(')'))
        {
            t = inner.trim();
        } else if let Some(inner) = array::suffix_array_elem(t) {
            t = inner.trim_end();
            depth += 1;
        } else {
            break;
        }
    }
    let mut chars = t.chars();
    let head = chars.next()?;
    if !(head.is_ascii_alphabetic() || head == '_' || head == '$') {
        return None;
    }
    if chars.all(crate::ast::desugar_names::is_name_char) {
        return Some((t, depth));
    }
    // Generic instantiation spelling `Head<...>` — the full text is
    // the nominal key (its own canonical annotation). The caller's
    // nominal-set gate decides whether it participates; built-in
    // generics (`Promise<T>`, `Map<K,V>`) never register there.
    if let Some(open) = t.find('<')
        && t.ends_with('>')
        && t[..open]
            .chars()
            .all(crate::ast::desugar_names::is_name_char)
    {
        return Some((t, depth));
    }
    None
}
