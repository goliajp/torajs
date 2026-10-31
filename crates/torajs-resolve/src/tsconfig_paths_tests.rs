use super::*;
use crate::json::JsonErrorKind;
use alloc::vec::Vec;

fn paths(json: &str) -> TsconfigPaths {
    let text = alloc::format!(r#"{{"compilerOptions": {{"paths": {json}}}}}"#);
    Tsconfig::parse(&text).unwrap().paths.unwrap()
}

fn map(p: &TsconfigPaths, spec: &str) -> Vec<String> {
    p.candidates(spec).collect()
}

#[test]
fn exact_key_beats_every_pattern() {
    let p = paths(r#"{"*": ["./c/*"], "lib/sub/*": ["./b/*"], "lib/sub/m": ["./d/m.ts"]}"#);
    assert_eq!(map(&p, "lib/sub/m"), ["./d/m.ts"]);
    assert_eq!(map(&p, "lib/sub/n"), ["./b/n"]);
}

#[test]
fn longest_prefix_wins_whatever_the_key_order() {
    let p = paths(r#"{"*": ["./c/*"], "lib/*": ["./a/*"], "lib/sub/*": ["./b/*"]}"#);
    assert_eq!(map(&p, "lib/sub/n"), ["./b/n"]);
    assert_eq!(map(&p, "lib/m"), ["./a/m"]);
    assert_eq!(map(&p, "m"), ["./c/m"]);
    let q = paths(r#"{"lib/sub/*": ["./b/*"], "lib/*": ["./a/*"]}"#);
    assert_eq!(map(&q, "lib/sub/n"), ["./b/n"]);
}

#[test]
fn equal_prefix_longer_suffix_wins() {
    for json in [
        r#"{"p/*": ["./x/*"], "p/*.ts": ["./y/*.ts"]}"#,
        r#"{"p/*.ts": ["./y/*.ts"], "p/*": ["./x/*"]}"#,
    ] {
        assert_eq!(map(&paths(json), "p/q.ts"), ["./y/q.ts"]);
    }
}

#[test]
fn suffix_and_star_capture() {
    let p = paths(r#"{"s/*.js": ["./src/*.ts"], "@s*": ["./s*.ts"]}"#);
    assert_eq!(map(&p, "s/a/b.js"), ["./src/a/b.ts"]);
    // the star may match nothing
    assert_eq!(map(&p, "@s"), ["./s.ts"]);
    // prefix and suffix must not overlap
    let q = paths(r#"{"ab*ba": ["./x/*"]}"#);
    assert!(map(&q, "aba").is_empty());
    assert_eq!(map(&q, "abba"), ["./x/"]);
}

#[test]
fn targets_in_order_and_star_replaced_once() {
    let p = paths(r#"{"f/*": ["./missing/*", "./present/*", "fixed.ts"]}"#);
    assert_eq!(map(&p, "f/q"), ["./missing/q", "./present/q", "fixed.ts"]);
}

#[test]
fn no_match_is_empty() {
    let p = paths(r#"{"@x": ["./x.ts"], "lib/*": ["./a/*"]}"#);
    assert!(map(&p, "@y").is_empty());
    assert!(map(&p, "li").is_empty());
    assert!(map(&p, "@x/y").is_empty());
}

#[test]
fn malformed_entries_are_left_out() {
    let p = paths(
        r#"{"a/*/b/*": ["./t.ts"], "@n": "./t.ts", "@m": [1, "./m.ts", "./*/*"], "*": ["./c/*"]}"#,
    );
    // the two-star key is not a pattern, so the catch-all takes it
    assert_eq!(map(&p, "a/1/b/2"), ["./c/a/1/b/2"]);
    assert_eq!(map(&p, "@n"), ["./c/@n"]);
    assert_eq!(map(&p, "@m"), ["./m.ts"]);
}

#[test]
fn extends_and_absent_fields() {
    let cfg = Tsconfig::parse(r#"{"extends": "./cfg/base.json"}"#).unwrap();
    assert_eq!(cfg.extends(), Some("./cfg/base.json"));
    assert!(cfg.paths().is_none());
    let arr =
        Tsconfig::parse(r#"{"extends": ["./a.json"], "compilerOptions": {"paths": 1}}"#).unwrap();
    assert_eq!(arr, Tsconfig::default());
    let empty = Tsconfig::parse(r#"{"compilerOptions": {"paths": {}}}"#).unwrap();
    assert_eq!(empty.paths(), Some(&TsconfigPaths::default()));
    assert_eq!(Tsconfig::parse("[]").unwrap(), Tsconfig::default());
}

#[test]
fn base_url_is_kept_but_not_applied() {
    let cfg =
        Tsconfig::parse(r#"{"compilerOptions": {"baseUrl": "./src", "paths": {"@/*": ["*"]}}}"#)
            .unwrap();
    assert_eq!(cfg.base_url(), Some("./src"));
    assert_eq!(map(cfg.paths().unwrap(), "@/x"), ["x"]);
    let odd = Tsconfig::parse(r#"{"compilerOptions": {"baseUrl": 1}}"#).unwrap();
    assert_eq!(odd, Tsconfig::default());
}

#[test]
fn exact_key_targets_are_used_as_written() {
    let p = paths(r#"{"lib": ["./d*/x.ts"], "l*": ["./e*/x.ts"]}"#);
    assert_eq!(map(&p, "lib"), ["./d*/x.ts"]);
    assert_eq!(map(&p, "lim"), ["./eim/x.ts"]);
}

#[test]
fn a_key_holding_a_lone_surrogate_is_left_out() {
    let p = paths(r#"{"\ud800/*": ["./a/*"], "*": ["./c/*"]}"#);
    assert_eq!(map(&p, "q"), ["./c/q"]);
}

#[test]
fn jsonc_text_and_errors() {
    let cfg = Tsconfig::parse(
        "{\n // line\n \"compilerOptions\": {\n /* block\n */ \"paths\": {\n \"@j\": [\"./j.ts\",], // trailing\n },\n },\n}",
    )
    .unwrap();
    assert_eq!(map(cfg.paths().unwrap(), "@j"), ["./j.ts"]);
    let err = Tsconfig::parse(r#"{"compilerOptions":{"paths":{"@x":["./x.ts"]"#).unwrap_err();
    assert_eq!(err.kind(), JsonErrorKind::UnexpectedEnd);
}

#[test]
fn reads_the_jsx_options_as_written() {
    let cfg = Tsconfig::parse(
        r#"{ // jsonc
        "compilerOptions": {"jsx": "React-JSX", "jsxFactory": "1bad",
            "jsxFragmentFactory": "a.F", "jsxImportSource": "",},}"#,
    )
    .unwrap();
    assert_eq!(cfg.jsx(), Some("React-JSX"));
    assert_eq!(cfg.jsx_factory(), Some("1bad"));
    assert_eq!(cfg.jsx_fragment_factory(), Some("a.F"));
    assert_eq!(cfg.jsx_import_source(), Some(""));
}

#[test]
fn a_jsx_option_that_is_not_a_string_is_absent() {
    let cfg = Tsconfig::parse(
        r#"{"compilerOptions": {"jsx": 5, "jsxFactory": ["h"],
            "jsxFragmentFactory": null, "jsxImportSource": {}}}"#,
    )
    .unwrap();
    assert_eq!(cfg.jsx(), None);
    assert_eq!(cfg.jsx_factory(), None);
    assert_eq!(cfg.jsx_fragment_factory(), None);
    assert_eq!(cfg.jsx_import_source(), None);
    // only under compilerOptions
    assert_eq!(Tsconfig::parse(r#"{"jsx": "react"}"#).unwrap().jsx(), None);
}
