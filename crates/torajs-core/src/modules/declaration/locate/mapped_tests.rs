use super::tests::Disk;

const PATHS: &str = r#"{"compilerOptions": {"paths": {
    "@a/util": ["./src/util.js"],
    "@b/*": ["./src/*.js"],
    "@c/*": ["./src/*"],
    "pkg": ["./node_modules/pkg"],
    "typed": ["./lib/typed"],
    "mained": ["./lib/mained"],
    "versioned": ["./lib/versioned"],
    "indexed": ["./lib/indexed"]
}}}"#;

#[test]
fn base_url_reads_beside_the_file() {
    let disk = Disk::new(
        "baseurl",
        &[
            ("tsconfig.json", r#"{"compilerOptions": {"baseUrl": "."}}"#),
            ("src/util.js", ""),
            ("src/util.d.ts", ""),
            ("lib/package.json", r#"{"main": "i.js", "types": "t.d.ts"}"#),
            ("lib/i.js", ""),
            ("lib/t.d.ts", ""),
        ],
    );
    let decl = |js, s| disk.declaration(js, &[s]);
    assert_eq!(
        decl("src/util.js", "src/util").as_deref(),
        Some("src/util.d.ts")
    );
    // tsc swaps the extension a specifier spells under `baseUrl`
    assert_eq!(
        decl("src/util.js", "src/util.js").as_deref(),
        Some("src/util.d.ts")
    );
    assert_eq!(decl("lib/i.js", "lib").as_deref(), Some("lib/t.d.ts"));
}

#[test]
fn a_path_spelled_with_the_extension_reads_the_file_alone() {
    let disk = Disk::new(
        "spelled",
        &[
            ("tsconfig.json", PATHS),
            ("src/util.js", ""),
            ("src/util.d.ts", ""),
        ],
    );
    let decl = |s| disk.declaration("src/util.js", &[s]);
    assert_eq!(decl("@a/util"), None);
    assert_eq!(decl("@b/util"), None);
    assert_eq!(decl("@c/util").as_deref(), Some("src/util.d.ts"));
}

#[test]
fn a_path_to_a_directory_reads_its_manifest_not_its_exports() {
    let disk = Disk::new(
        "mapdir",
        &[
            ("tsconfig.json", PATHS),
            (
                "node_modules/pkg/package.json",
                r#"{"main": "./dist/index.js", "types": "./dist/index.d.ts",
                    "exports": {".": {"types": "./types/index.d.ts", "default": "./dist/index.js"}}}"#,
            ),
            ("node_modules/pkg/dist/index.js", ""),
            ("node_modules/pkg/dist/index.d.ts", ""),
            ("node_modules/pkg/types/index.d.ts", ""),
            (
                "lib/typed/package.json",
                r#"{"main": "i.js", "types": "u.d.ts", "typings": "t.d.ts"}"#,
            ),
            ("lib/typed/i.js", ""),
            ("lib/typed/t.d.ts", ""),
            ("lib/typed/u.d.ts", ""),
            ("lib/mained/package.json", r#"{"main": "dist/i.js"}"#),
            ("lib/mained/dist/i.js", ""),
            ("lib/mained/dist/i.d.ts", ""),
            ("lib/mained/index.d.ts", ""),
            (
                "lib/versioned/package.json",
                r#"{"main": "i.js", "types": "i.d.ts", "typesVersions": {"*": {"*": ["v/*"]}}}"#,
            ),
            ("lib/versioned/i.js", ""),
            ("lib/versioned/i.d.ts", ""),
            ("lib/indexed/index.js", ""),
            ("lib/indexed/index.d.ts", ""),
        ],
    );
    let decl = |js, s| disk.declaration(js, &[s]);
    assert_eq!(
        decl("node_modules/pkg/dist/index.js", "pkg").as_deref(),
        Some("node_modules/pkg/dist/index.d.ts")
    );
    // `typings` before `types`, as tsc reads them
    assert_eq!(
        decl("lib/typed/i.js", "typed").as_deref(),
        Some("lib/typed/t.d.ts")
    );
    assert_eq!(
        decl("lib/mained/dist/i.js", "mained").as_deref(),
        Some("lib/mained/dist/i.d.ts")
    );
    assert_eq!(decl("lib/versioned/i.js", "versioned"), None);
    assert_eq!(
        decl("lib/indexed/index.js", "indexed").as_deref(),
        Some("lib/indexed/index.d.ts")
    );
}
