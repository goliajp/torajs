use super::super::tests::Disk;

#[test]
fn an_undeclared_package_reads_its_types_package() {
    let disk = Disk::new(
        "attypes",
        &[
            ("node_modules/p/package.json", r#"{"main": "index.js"}"#),
            ("node_modules/p/index.js", ""),
            ("node_modules/p/util.js", ""),
            ("node_modules/p/lib/deep.js", ""),
            ("node_modules/p/lib/sub/index.js", ""),
            ("node_modules/@types/p/index.d.ts", ""),
            ("node_modules/@types/p/util.d.ts", ""),
            ("node_modules/@types/p/lib/deep/index.d.ts", ""),
            (
                "node_modules/@types/p/lib/sub/package.json",
                r#"{"types": "s.d.ts"}"#,
            ),
            ("node_modules/@types/p/lib/sub/s.d.ts", ""),
            ("node_modules/@types/p/lib/sub/index.d.ts", ""),
            (
                "node_modules/@s/q/package.json",
                r#"{"exports": {".": "./dist/main.js"}}"#,
            ),
            ("node_modules/@s/q/dist/main.js", ""),
            (
                "node_modules/@types/s__q/package.json",
                r#"{"types": "main.d.ts"}"#,
            ),
            ("node_modules/@types/s__q/main.d.ts", ""),
        ],
    );
    let decl = |js: &str, s| disk.declaration(&format!("node_modules/{js}"), &[s]);
    let at = |f: &str| Some(format!("node_modules/@types/{f}"));
    assert_eq!(decl("p/index.js", "p"), at("p/index.d.ts"));
    assert_eq!(decl("p/util.js", "p/util"), at("p/util.d.ts"));
    assert_eq!(decl("p/util.js", "p/util.js"), at("p/util.d.ts"));
    // a directory reads its index, a file path only the file
    assert_eq!(
        decl("p/lib/deep.js", "p/lib/deep"),
        at("p/lib/deep/index.d.ts")
    );
    assert_eq!(decl("p/lib/deep.js", "p/lib/deep.js"), None);
    // a directory's own `"types"` comes before its index
    assert_eq!(
        decl("p/lib/sub/index.js", "p/lib/sub"),
        at("p/lib/sub/s.d.ts")
    );
    assert_eq!(
        decl("p/lib/sub/index.js", "p/lib/sub/index.js"),
        at("p/lib/sub/index.d.ts")
    );
    assert_eq!(decl("@s/q/dist/main.js", "@s/q"), at("s__q/main.d.ts"));
}

#[test]
fn a_package_own_declaration_comes_first() {
    let disk = Disk::new(
        "attypesown",
        &[
            ("node_modules/p/package.json", r#"{"main": "index.js"}"#),
            ("node_modules/p/index.js", ""),
            ("node_modules/p/index.d.ts", ""),
            ("node_modules/@types/p/index.d.ts", ""),
        ],
    );
    assert_eq!(
        disk.declaration("node_modules/p/index.js", &["p"])
            .as_deref(),
        Some("node_modules/p/index.d.ts")
    );
}

#[test]
fn the_search_starts_at_the_importer() {
    let disk = Disk::new(
        "attypesup",
        &[
            ("app/node_modules/p/package.json", r#"{"main": "index.js"}"#),
            ("app/node_modules/p/index.js", ""),
            ("node_modules/@types/p/index.d.ts", ""),
            ("node_modules/q/package.json", r#"{"main": "index.js"}"#),
            ("node_modules/q/index.js", ""),
            ("node_modules/@types/q/index.d.ts", ""),
            ("app/sub/node_modules/@types/q/index.d.ts", ""),
            ("app/node_modules/r/package.json", r#"{"main": "index.js"}"#),
            ("app/node_modules/r/index.js", ""),
            ("node_modules/r/package.json", r#"{"types": "r.d.ts"}"#),
            ("node_modules/r/r.d.ts", ""),
            ("node_modules/@types/r/index.d.ts", ""),
        ],
    );
    let decl = |js: &str, s, from| disk.declaration_from(js, &[s], from);
    assert_eq!(
        decl("app/node_modules/p/index.js", "p", "app").as_deref(),
        Some("node_modules/@types/p/index.d.ts")
    );
    // an `@types` package nearer the importer than the package
    assert_eq!(
        decl("node_modules/q/index.js", "q", "app/sub").as_deref(),
        Some("app/sub/node_modules/@types/q/index.d.ts")
    );
    assert_eq!(
        decl("node_modules/q/index.js", "q", "app").as_deref(),
        Some("node_modules/@types/q/index.d.ts")
    );
    // a package of the name further up declares it before `@types`
    assert_eq!(
        decl("app/node_modules/r/index.js", "r", "app").as_deref(),
        Some("node_modules/r/r.d.ts")
    );
    // a package tsc does not meet from the importer is not read
    assert_eq!(decl("app/node_modules/p/index.js", "p", ""), None);
}

#[test]
fn what_is_not_read_here_leaves_the_module_undeclared() {
    let disk = Disk::new(
        "attypesnone",
        &[
            ("node_modules/p/package.json", r#"{"main": "index.js"}"#),
            ("node_modules/p/index.js", ""),
            (
                "node_modules/@types/p/package.json",
                r#"{"typesVersions": {"*": {"*": ["ts5/*"]}}}"#,
            ),
            ("node_modules/@types/p/index.d.ts", ""),
            // a package reached by a relative import has no `@types`
            ("local/package.json", r#"{"main": "index.js"}"#),
            ("local/index.js", ""),
            ("node_modules/@types/local/index.d.ts", ""),
        ],
    );
    assert_eq!(disk.declaration("node_modules/p/index.js", &["p"]), None);
    assert_eq!(disk.declaration("local/index.js", &["./local"]), None);
}
