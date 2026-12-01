use super::*;

#[test]
fn canon_spellings() {
    assert_eq!(
        fn_type_canon("__fn(number)->(number)").as_deref(),
        Some("__fn(number)->(number)")
    );
    assert_eq!(
        fn_type_canon("__undef(__fn(number|number)->(number))").as_deref(),
        Some("__fn(number|number)->(number)")
    );
    // env-first retag spelling normalizes onto the same class
    assert_eq!(
        fn_type_canon("__cls(number)->(number)").as_deref(),
        Some("__fn(number)->(number)")
    );
    assert_eq!(fn_type_canon("number"), None);
    assert_eq!(fn_type_canon("Item | null"), None);
}

#[test]
fn split_spellings() {
    assert_eq!(
        split_fn_type("__fn(number|number)->(number)"),
        Some((vec!["number", "number"], "number"))
    );
    assert_eq!(split_fn_type("__fn()->(void)"), Some((vec![], "void")));
    // An array OF fns is not a fn type — the outer `[]` sits
    // outside the bracketed return, so the split declines.
    assert_eq!(split_fn_type("__fn()->(void)[]"), None);
    // nested fn-type param does not split at its inner `|`
    assert_eq!(
        split_fn_type("__fn(__fn(number|number)->(number)|number)->(number)"),
        Some((vec!["__fn(number|number)->(number)", "number"], "number"))
    );
}
