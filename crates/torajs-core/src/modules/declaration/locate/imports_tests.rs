use super::tests::Disk;

#[test]
fn an_imports_specifier_reads_what_its_target_reads() {
    let disk = Disk::new(
        "imports",
        &[
            (
                "package.json",
                r##"{"imports": {
                    "#lib": "./src/lib.js",
                    "#typed": {"types": "./types/t.d.ts", "default": "./src/t.js"},
                    "#l/*": "./src/*.js",
                    "#dep": "pkg",
                    "#gone": "./src/none.js"
                }}"##,
            ),
            ("src/lib.js", ""),
            ("src/lib.d.ts", ""),
            ("src/t.js", ""),
            ("src/t.d.ts", ""),
            ("types/t.d.ts", ""),
            ("node_modules/pkg/package.json", r#"{"types": "i.d.ts"}"#),
            ("node_modules/pkg/index.js", ""),
            ("node_modules/pkg/i.d.ts", ""),
            ("sub/x.ts", ""),
        ],
    );
    let decl = |js, s| disk.declaration(js, &[s]);
    assert_eq!(decl("src/lib.js", "#lib").as_deref(), Some("src/lib.d.ts"));
    assert_eq!(decl("src/t.js", "#typed").as_deref(), Some("types/t.d.ts"));
    assert_eq!(
        decl("src/lib.js", "#l/lib").as_deref(),
        Some("src/lib.d.ts")
    );
    assert_eq!(
        decl("node_modules/pkg/index.js", "#dep").as_deref(),
        Some("node_modules/pkg/i.d.ts")
    );
    // the importer's package scope is the nearest manifest up
    assert_eq!(
        (disk.declaration_from("src/lib.js", &["#lib"], "sub")).as_deref(),
        Some("src/lib.d.ts")
    );
    // one file under two specifiers that read one declaration
    assert_eq!(
        (disk.declaration("src/lib.js", &["#lib", "./src/lib.js"])).as_deref(),
        Some("src/lib.d.ts")
    );
    assert_eq!(decl("src/lib.js", "#gone"), None);
    assert_eq!(decl("src/lib.js", "#unmapped"), None);
}
