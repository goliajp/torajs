//! Word-boundary substitution on a type-annotation string —
//! `ann_substitute` helper used by `resolve_type_ann_full` to plug
//! concrete type-arg strings into a generic alias body, and the
//! lowering's `substitute_in_ann` that forwards to it.

use crate::ast::desugar_names::is_name_char;

/// The names an annotation spells, in order, with the text between
/// them: `(gap, word)` pairs, the last word possibly empty. A word
/// opens on a letter, `_` or `$` and runs over every name character,
/// `%` included, so a desugared class `__Gen%T` is one word and never
/// reads as a mention of a type parameter `T`.
pub(crate) fn ann_words(ann: &str) -> impl Iterator<Item = (&str, &str)> {
    let mut rest = ann;
    std::iter::from_fn(move || {
        if rest.is_empty() {
            return None;
        }
        let start = rest
            .find(|c: char| c.is_ascii_alphabetic() || c == '_' || c == '$')
            .unwrap_or(rest.len());
        let (gap, tail) = rest.split_at(start);
        let end = tail.find(|c: char| !is_name_char(c)).unwrap_or(tail.len());
        let (word, after) = tail.split_at(end);
        rest = after;
        Some((gap, word))
    })
}

/// Word-boundary substitution on a type-annotation string, shared with
/// the SSA layer's `substitute_in_ann`. Used by `resolve_type_ann_full`
/// to substitute generic-alias type-params (`A`, `B`, ...) with
/// concrete arg ann strings (`number`, `string`, `Pair<number|string>`,
/// ...) during instantiation.
pub(crate) fn ann_substitute(ann: &str, subst: &[(String, String)]) -> String {
    let mut out = String::with_capacity(ann.len());
    for (gap, word) in ann_words(ann) {
        out.push_str(gap);
        match subst.iter().find(|(from, _)| from == word) {
            Some((_, replacement)) => out.push_str(replacement),
            None => out.push_str(word),
        }
    }
    out
}

/// Replace bare-word occurrences of each `from` token with `to` inside an
/// annotation string, words read as `ann_words` reads them (`%`
/// included, so `__Gen%T` keeps its `T`). Used by
/// `monomorphize_generics` to rewrite a generic FnDecl's type annotations
/// into a concrete specialization (e.g. `T` → `number`, `T[]` →
/// `number[]`, `__fn(T)->T` → `__fn(number)->(number)`).
pub(crate) fn substitute_in_ann(ann: &str, subst: &[(String, String)]) -> String {
    ann_substitute(ann, subst)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sub(ann: &str, from: &str, to: &str) -> String {
        ann_substitute(ann, &[(from.to_string(), to.to_string())])
    }

    #[test]
    fn a_desugared_class_name_is_one_word() {
        assert_eq!(sub("__Gen%T", "T", "number"), "__Gen%T");
        assert_eq!(sub("__Gen%T | T[]", "T", "number"), "__Gen%T | number[]");
        assert_eq!(sub("Box<__ObjLit%1>", "__ObjLit%1", "X"), "Box<X>");
    }

    #[test]
    fn substitutes_bare_words_only() {
        assert_eq!(sub("T[]", "T", "number"), "number[]");
        assert_eq!(sub("__fn(T)->(T)", "T", "string"), "__fn(string)->(string)");
        assert_eq!(sub("TT | $T | T1", "T", "string"), "TT | $T | T1");
        assert_eq!(sub("1T", "T", "string"), "1string");
    }

    #[test]
    fn keeps_text_outside_ascii() {
        assert_eq!(sub("{ é: T }", "T", "number"), "{ é: number }");
    }

    #[test]
    fn splits_words_and_gaps() {
        let w: Vec<_> = ann_words("a<__Gen%g>[]").collect();
        assert_eq!(w, [("", "a"), ("<", "__Gen%g"), (">[]", "")]);
    }
}
