//! Array and generic-instance spellings: `T[]`, `Array<T>` and
//! `Name<A|B>`.

/// `elem[]`, appended in place.
pub(crate) fn suffix_array(mut elem: String) -> String {
    elem.push_str("[]");
    elem
}

/// The element of `T[]`; `Array<T>` does not answer.
#[inline]
pub(crate) fn suffix_array_elem(a: &str) -> Option<&str> {
    a.strip_suffix("[]")
}

/// The element of `T[]` or `Array<T>`, read off the spelling alone: no
/// trimming and no bracket-depth check, so `Array<A>|Array<B>` answers
/// `A>|Array<B`.
pub(crate) fn array_elem_spelled(a: &str) -> Option<&str> {
    a.strip_suffix("[]")
        .or_else(|| a.strip_prefix("Array<")?.strip_suffix('>'))
}

/// `name<a|b>`: a generic instance, its arguments joined by `|`.
pub(crate) fn generic(name: &str, args: &[String]) -> String {
    format!("{name}<{}>", args.join("|"))
}

/// The argument text of `head<...>`, read off the spelling alone: no
/// trimming and no bracket-depth check.
pub(crate) fn generic_args<'a>(a: &'a str, head: &str) -> Option<&'a str> {
    a.strip_prefix(head)?.strip_prefix('<')?.strip_suffix('>')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suffix_appends() {
        assert_eq!(suffix_array("number".to_string()), "number[]");
        assert_eq!(suffix_array("T[]".to_string()), "T[][]");
    }

    #[test]
    fn suffix_elem_reads_the_suffix_only() {
        assert_eq!(suffix_array_elem("number[]"), Some("number"));
        assert_eq!(suffix_array_elem("T[][]"), Some("T[]"));
        assert_eq!(suffix_array_elem("Array<number>"), None);
        assert_eq!(suffix_array_elem("number[] "), None);
    }

    #[test]
    fn elem_reads_both_spellings_naively() {
        assert_eq!(array_elem_spelled("number[]"), Some("number"));
        assert_eq!(array_elem_spelled("(T)[]"), Some("(T)"));
        assert_eq!(array_elem_spelled("Array<number>"), Some("number"));
        assert_eq!(array_elem_spelled("Array<A>|Array<B>"), Some("A>|Array<B"));
        assert_eq!(array_elem_spelled("Array<>"), Some(""));
        assert_eq!(array_elem_spelled(" number[]"), Some(" number"));
        assert_eq!(array_elem_spelled("number[] "), None);
        assert_eq!(array_elem_spelled(" Array<number>"), None);
        assert_eq!(array_elem_spelled("Array<number"), None);
        assert_eq!(array_elem_spelled("number"), None);
    }

    #[test]
    fn generic_args_read_naively() {
        assert_eq!(
            generic_args("Map<string|number>", "Map"),
            Some("string|number")
        );
        assert_eq!(
            generic_args("Array<A>|Array<B>", "Array"),
            Some("A>|Array<B")
        );
        assert_eq!(generic_args("Set<>", "Set"), Some(""));
        assert_eq!(generic_args("Set <number>", "Set"), None);
        assert_eq!(generic_args(" Set<number>", "Set"), None);
        assert_eq!(generic_args("Set<number", "Set"), None);
        assert_eq!(generic_args("Settle<number>", "Set"), None);
    }

    #[test]
    fn generic_joins_args() {
        let args = vec!["A".to_string(), "B[]".to_string()];
        assert_eq!(generic("Pair", &args), "Pair<A|B[]>");
        assert_eq!(generic("Box", &[]), "Box<>");
    }
}
