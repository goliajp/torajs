//! The decoding of an inline object-type annotation (`__inlobj(..)`).
//! Moved out of [`super`].

use std::collections::BTreeMap;

/// Chunk 793 — decode an inline object-type annotation
/// (`__inlobj(f:ann|...)`, optionally in a nullish marker)
/// into its field→annotation map, in name order (callers walk it and
/// intern keys as they go); `None` for any other ann shape.
/// Splits on the shared `ast::type_ann::scan::split_top_pipe`, so
/// the two readers of this encoding cannot drift apart. The private
/// copy this replaced nested parens only, which cut a field spelled
/// with a multi-argument generic (`{ m: Map<string, number> }` →
/// `__inlobj(m:Map<string|number>)`) in half.
pub(crate) fn parse_inlobj_field_anns(ann: &str) -> Option<BTreeMap<String, String>> {
    let fields = inlobj_fields(ann)?;
    Some(fields.into_iter().map(|(k, _, a)| (k, a)).collect())
}

/// [`parse_inlobj_field_anns`] with each field's optional mark (`m?`
/// or `m??` in the encoding: a member written `m?: T`). A name the
/// encoding would cut is spelled as a string literal marker
/// (`ast::type_ann::literal::spell_member`).
pub(crate) fn inlobj_fields(ann: &str) -> Option<Vec<(String, bool, String)>> {
    let t = ann.trim();
    let t = crate::ast::type_ann::nullish::nullish_marker(t)
        .map(|(_, r)| r)
        .and_then(|r| r.strip_suffix(')'))
        .unwrap_or(t);
    let body = crate::ast::type_ann::marker::inlobj_body(t)?;
    let mut out = Vec::new();
    if body.trim().is_empty() {
        return Some(out);
    }
    for seg in crate::ast::type_ann::scan::split_top_pipe(body) {
        let colon = seg.find(':')?;
        let name = seg[..colon].trim();
        out.push((
            member_name(name.trim_end_matches('?'))?,
            name.ends_with('?'),
            seg[colon + 1..].trim().to_string(),
        ));
    }
    Some(out)
}

/// The member name `spelled` stands for, as a string.
fn member_name(spelled: &str) -> Option<String> {
    crate::ast::type_ann::literal::read_member(spelled)?
        .as_str()
        .map(str::to_string)
}
