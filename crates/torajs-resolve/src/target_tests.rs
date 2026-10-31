//! Cases cite the step of Node's resolution algorithm (nodejs.org/api/esm.html,
//! "Resolution Algorithm Specification") they exercise. The ones marked
//! "live" were also run against Node 26.12.1 and Bun 1.4.4 with the same
//! package.json.

use super::*;
use crate::json::parse;

fn exp(exports: &str, subpath: &str, conds: &[&str]) -> Result<Resolved, ResolveError> {
    resolve_exports(&parse(exports).unwrap(), subpath, conds)
}

fn imp(imports: &str, spec: &str, conds: &[&str]) -> Result<Resolved, ResolveError> {
    resolve_imports(Some(&parse(imports).unwrap()), spec, conds)
}

fn path(p: &str) -> Result<Resolved, ResolveError> {
    Ok(Resolved::Path(String::from(p)))
}

fn code(r: Result<Resolved, ResolveError>) -> &'static str {
    r.unwrap_err().code()
}

#[test]
fn main_sugar() {
    // PACKAGE_EXPORTS_RESOLVE 2.b: a string, an array, or an object of
    // conditions is the target of "."
    assert_eq!(exp(r#""./i.js""#, ".", &[]), path("./i.js"));
    assert_eq!(exp(r#"["./i.js"]"#, ".", &[]), path("./i.js"));
    assert_eq!(
        exp(
            r#"{"import": "./i.mjs", "default": "./d.js"}"#,
            ".",
            &["import"]
        ),
        path("./i.mjs")
    );
    assert_eq!(
        code(exp(r#""./i.js""#, "./x", &[])),
        "ERR_PACKAGE_PATH_NOT_EXPORTED"
    );
    // PACKAGE_EXPORTS_RESOLVE 1: "." keys and condition keys mixed ("" is not a "." key)
    assert_eq!(
        code(exp(r#"{"./a": "./a.js", "import": "./i.js"}"#, ".", &[])),
        "ERR_INVALID_PACKAGE_CONFIG"
    );
    assert_eq!(
        code(exp(r#"{"": "./x.js", "./a": "./a.js"}"#, "./a", &[])),
        "ERR_INVALID_PACKAGE_CONFIG"
    );
    // exports of another JSON type has no subpaths
    assert_eq!(code(exp("true", ".", &[])), "ERR_PACKAGE_PATH_NOT_EXPORTED");
    assert_eq!(code(exp("{}", ".", &[])), "ERR_PACKAGE_PATH_NOT_EXPORTED");
}

#[test]
fn conditions_in_key_order() {
    // PACKAGE_TARGET_RESOLVE 2.b: object insertion order, "default" always matches
    let e = r#"{".": {"require": "./r.cjs", "import": "./i.mjs", "default": "./d.js"}}"#;
    assert_eq!(exp(e, ".", &["import", "require"]), path("./r.cjs"));
    assert_eq!(exp(e, ".", &["import"]), path("./i.mjs"));
    assert_eq!(exp(e, ".", &[]), path("./d.js"));
    // nested conditions; an unmatched branch is undefined and the loop goes on
    let n = r#"{"node": {"import": "./n.mjs"}, "default": "./d.js"}"#;
    assert_eq!(exp(n, ".", &["node", "import"]), path("./n.mjs"));
    assert_eq!(exp(n, ".", &["node", "require"]), path("./d.js"));
    // live: module-sync is only a key; it matches when the caller lists it
    let m = r#"{"./m/*": {"module-sync": "./ms.mjs", "default": "./d.mjs"}}"#;
    assert_eq!(exp(m, "./m/z", &["module-sync"]), path("./ms.mjs"));
    assert_eq!(exp(m, "./m/z", &[]), path("./d.mjs"));
}

#[test]
fn null_excludes() {
    // PACKAGE_TARGET_RESOLVE 4 and 2.b.iii: null is returned, not skipped
    let e = r#"{"node": null, "default": "./d.js"}"#;
    assert_eq!(
        code(exp(e, ".", &["node"])),
        "ERR_PACKAGE_PATH_NOT_EXPORTED"
    );
    // docs "Subpath patterns": a more specific null pattern hides a subtree
    let p = r#"{"./features/*.js": "./src/features/*.js", "./features/private-internal/*": null}"#;
    assert_eq!(exp(p, "./features/x.js", &[]), path("./src/features/x.js"));
    assert_eq!(
        code(exp(p, "./features/private-internal/m.js", &[])),
        "ERR_PACKAGE_PATH_NOT_EXPORTED"
    );
}

#[test]
fn array_fallbacks() {
    // PACKAGE_TARGET_RESOLVE 3: invalid targets and null entries are skipped
    assert_eq!(
        exp(r#"{".": ["../bad.js", "./ok.js"]}"#, ".", &[]),
        path("./ok.js")
    );
    assert_eq!(
        exp(r#"{".": [null, "./ok.js"]}"#, ".", &[]),
        path("./ok.js")
    );
    assert_eq!(
        exp(r#"[{"browser": "./b.js"}, "./d.js"]"#, ".", &[]),
        path("./d.js")
    );
    // 3.c: the last error is thrown, a last null is returned
    assert_eq!(
        code(exp(r#"["../bad.js"]"#, ".", &[])),
        "ERR_INVALID_PACKAGE_TARGET"
    );
    assert_eq!(
        code(exp(r#"["../bad.js", null]"#, ".", &[])),
        "ERR_PACKAGE_PATH_NOT_EXPORTED"
    );
    // 3.a: an empty array is null
    assert_eq!(code(exp("[]", ".", &[])), "ERR_PACKAGE_PATH_NOT_EXPORTED");
    // an error that is not an invalid target is not skipped
    assert_eq!(
        code(exp(r#"[{"0": "./z.js"}, "./ok.js"]"#, ".", &[])),
        "ERR_INVALID_PACKAGE_CONFIG"
    );
}

#[test]
fn invalid_targets() {
    // PACKAGE_TARGET_RESOLVE 1.a: an exports target must start with "./"
    for t in ["pkg", "/abs.js", "../up.js", "https://x.y/a.js", "node:fs"] {
        let e = alloc::format!(r#"{{".": "{t}"}}"#);
        assert_eq!(code(exp(&e, ".", &[])), "ERR_INVALID_PACKAGE_TARGET", "{t}");
    }
    // 1.b: ".", ".." and node_modules segments, any case, percent-encoded too
    for t in [
        "./a/../b.js",
        "./node_modules/x.js",
        "./%2e%2E/x.js",
        "./NODE_MODULES/x",
        "./a\\..\\b",
        "./.",
    ] {
        let e = alloc::format!(r#"{{".": "{}"}}"#, t.replace('\\', "\\\\"));
        assert_eq!(code(exp(&e, ".", &[])), "ERR_INVALID_PACKAGE_TARGET", "{t}");
    }
    // live: empty segments only warn in Node and resolve in Bun
    assert_eq!(
        exp(r#"{"./e//f": "./dist//e.mjs"}"#, "./e//f", &[]),
        path("./dist//e.mjs")
    );
    // 5: another JSON type
    assert_eq!(
        code(exp(r#"{"./a": true}"#, "./a", &[])),
        "ERR_INVALID_PACKAGE_TARGET"
    );
    // 2.a: array-index keys in a condition object
    assert_eq!(
        code(exp(r#"{".": {"1": "./a.js"}}"#, ".", &[])),
        "ERR_INVALID_PACKAGE_CONFIG"
    );
    // not array indices: "01", "-0", 2^32 - 1
    for k in ["01", "-0", "4294967295"] {
        let e = alloc::format!(r#"{{".": {{"{k}": "./a.js", "default": "./d.js"}}}}"#);
        assert_eq!(exp(&e, ".", &[]), path("./d.js"), "{k}");
    }
}

#[test]
fn patterns() {
    let e = r#"{"./sub/*": "./dist/sub/*.mjs", "./sub/*.js": "./dist/sub/*-js.mjs",
               "./two/*": "./t/*/*.js", "./a*b*": "./never.js"}"#;
    // live: the longer key wins when the base before "*" is equal
    assert_eq!(exp(e, "./sub/a", &[]), path("./dist/sub/a.mjs"));
    assert_eq!(exp(e, "./sub/a.js", &[]), path("./dist/sub/a-js.mjs"));
    // the match may contain "/" and replaces every "*" of the target
    assert_eq!(exp(e, "./two/x/y", &[]), path("./t/x/y/x/y.js"));
    // PACKAGE_IMPORTS_EXPORTS_RESOLVE 2: keys with two "*" never match
    assert_eq!(code(exp(e, "./axbx", &[])), "ERR_PACKAGE_PATH_NOT_EXPORTED");
    // 3.b: the match is not empty
    assert_eq!(code(exp(e, "./sub/", &[])), "ERR_PACKAGE_PATH_NOT_EXPORTED");
    // PACKAGE_TARGET_RESOLVE 1.f: forbidden segments in the match
    assert_eq!(
        code(exp(e, "./sub/../x", &[])),
        "ERR_INVALID_MODULE_SPECIFIER"
    );
    assert_eq!(
        code(exp(e, "./sub/node_modules/x", &[])),
        "ERR_INVALID_MODULE_SPECIFIER"
    );
    // an exact key without "*" wins and does not fall back to patterns
    let x = r#"{"./sub/a": null, "./sub/*": "./s/*.js"}"#;
    assert_eq!(
        code(exp(x, "./sub/a", &[])),
        "ERR_PACKAGE_PATH_NOT_EXPORTED"
    );
    // a request containing "*" is never an exact match
    let s = r#"{"./*": "./star.js", "./a*": "./a/*.js"}"#;
    assert_eq!(exp(s, "./a*", &[]), path("./a/*.js"));
    // folder mappings ("./x/") were removed from Node: no exact match on a trailing "/"
    assert_eq!(
        code(exp(r#"{"./x/": "./x/"}"#, "./x/", &[])),
        "ERR_PACKAGE_PATH_NOT_EXPORTED"
    );
}

#[test]
fn imports() {
    let i = r##"{"#fs": "node:fs", "#fs2": "fs", "#/x": "./src/x.mjs", "#dep": "p",
               "#bad": "../x.mjs", "#url": "https://x.y/z.js", "#internal/*": "./src/internal/*.js",
               "#dep/*": "dep/lib/*", "#nb": "node:nope", "#c": {"node": "dep-node", "default": "./polyfill.js"}}"##;
    // PACKAGE_TARGET_RESOLVE 1.a.ii-iii: a bare target is resolved again as a package (live)
    assert_eq!(imp(i, "#dep", &[]), Ok(Resolved::Package("p".into())));
    assert_eq!(imp(i, "#fs2", &[]), Ok(Resolved::Package("fs".into())));
    assert_eq!(
        imp(i, "#dep/x.js", &[]),
        Ok(Resolved::Package("dep/lib/x.js".into()))
    );
    assert_eq!(
        imp(i, "#c", &["node"]),
        Ok(Resolved::Package("dep-node".into()))
    );
    assert_eq!(imp(i, "#c", &[]), path("./polyfill.js"));
    // live: Node rejects a node: URL target, Bun accepts it; Bun is the floor
    assert_eq!(imp(i, "#fs", &[]), Ok(Resolved::Builtin("fs".into())));
    // live: bun 1.4.4 does not resolve a node: target with no builtin
    assert_eq!(code(imp(i, "#nb", &[])), "ERR_UNKNOWN_BUILTIN_MODULE");
    assert_eq!(code(imp(i, "#url", &[])), "ERR_INVALID_PACKAGE_TARGET");
    assert_eq!(code(imp(i, "#bad", &[])), "ERR_INVALID_PACKAGE_TARGET");
    // live: "#/" keys are legal since Node 25.4 (Bun 1.4.4 does not find them)
    assert_eq!(imp(i, "#/x", &[]), path("./src/x.mjs"));
    assert_eq!(imp(i, "#internal/a/b", &[]), path("./src/internal/a/b.js"));
    // PACKAGE_IMPORTS_RESOLVE 2 and 5
    assert_eq!(code(imp(i, "#", &[])), "ERR_INVALID_MODULE_SPECIFIER");
    assert_eq!(
        code(imp(i, "#internal/", &[])),
        "ERR_INVALID_MODULE_SPECIFIER"
    );
    assert_eq!(code(imp(i, "#nope", &[])), "ERR_PACKAGE_IMPORT_NOT_DEFINED");
    let none = resolve_imports(None, "#dep", &[]);
    assert_eq!(code(none), "ERR_PACKAGE_IMPORT_NOT_DEFINED");
}

#[test]
fn pattern_key_order() {
    // PATTERN_KEY_COMPARE: Greater means the second key is more specific
    assert_eq!(pattern_key_compare("./*", "./a/*"), Ordering::Greater);
    assert_eq!(pattern_key_compare("./a/*", "./a/*.js"), Ordering::Greater);
    assert_eq!(pattern_key_compare("./a/b/*", "./a/*.js"), Ordering::Less);
    assert_eq!(pattern_key_compare("./a/*", "./a/*"), Ordering::Equal);
    // the empty key Node starts its search from loses to every pattern
    assert_eq!(pattern_key_compare("", "./*"), Ordering::Greater);
}

#[test]
fn unpaired_surrogates() {
    // a key holding one matches no request and is no condition; the rest
    // of the object still resolves
    let e = r#"{"./\ud800*": "./bad/*.js", "./*": "./ok/*.js"}"#;
    assert_eq!(exp(e, "./x", &[]), path("./ok/x.js"));
    assert_eq!(
        exp(r#"{"\ud800": "./bad.js", "default": "./d.js"}"#, ".", &[]),
        path("./d.js")
    );
    // a target holding one reads with U+FFFD in its place
    assert_eq!(exp(r#""./\ud800.js""#, ".", &[]), path("./\u{fffd}.js"));
}
