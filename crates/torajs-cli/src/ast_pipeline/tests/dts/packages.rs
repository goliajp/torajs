//! A package's declaration file found where tsc finds it, through the
//! package's `"exports"` or in its `@types` package, holds a call as
//! one its `"types"` names does.

use super::Project;

const ADD_JS: &str = "export function add(a, b) { return a + b; }\n";
const ADD_DTS: &str = "export declare function add(a: number, b: number): number;\n";
const ADMITTED: &str = "import { add } from \"pkg/math\";\nconsole.log(add(1, 2));\n";
const REFUSED: &str = "import { add } from \"pkg/math\";\nconsole.log(add(\"1\", 2));\n";

fn check(tag: &str, files: &[(&str, &str)], main: &str) -> Result<(), String> {
    let mut files = files.to_vec();
    files.push(("main.ts", main));
    Project::with(tag, &files).check()
}

#[test]
fn an_exports_types_condition_holds_the_call() {
    let files = [
        (
            "node_modules/pkg/package.json",
            r#"{"exports": {"./*": {"types": "./types/*.d.ts", "default": "./esm/*.js"}}}"#,
        ),
        ("node_modules/pkg/esm/math.js", ADD_JS),
        ("node_modules/pkg/types/math.d.ts", ADD_DTS),
    ];
    assert_eq!(check("exports-ok", &files, ADMITTED), Ok(()));
    let err = check("exports-refused", &files, REFUSED).unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

#[test]
fn a_types_package_holds_the_call() {
    let files = [
        ("node_modules/pkg/package.json", r#"{"main": "index.js"}"#),
        ("node_modules/pkg/math.js", ADD_JS),
        ("node_modules/@types/pkg/math.d.ts", ADD_DTS),
    ];
    assert_eq!(check("attypes-ok", &files, ADMITTED), Ok(()));
    let err = check("attypes-refused", &files, REFUSED).unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

#[test]
fn importers_that_find_different_declarations_hold_no_call() {
    let files = [
        ("node_modules/pkg/package.json", r#"{"main": "index.js"}"#),
        ("node_modules/pkg/math.js", ADD_JS),
        (
            "node_modules/@types/pkg/math.d.ts",
            "export declare function add(a: string, b: number): string;\n",
        ),
        ("sub/node_modules/@types/pkg/math.d.ts", ADD_DTS),
        (
            "sub/helper.ts",
            "import { add } from \"pkg/math\";\nexport const h = add(1, 2);\n",
        ),
    ];
    let main = "import { add } from \"pkg/math\";\nimport { h } from \"./sub/helper\";\n\
                console.log(add(\"1\", 2), h);\n";
    assert_eq!(check("attypes-split", &files, main), Ok(()));
    // an importer alone is held to the file it finds
    let alone = "import { add } from \"pkg/math\";\nconsole.log(add(1, 2));\n";
    let err = check("attypes-root", &files, alone).unwrap_err();
    assert!(err.contains("expected String, got Number"), "{err}");
}

#[test]
fn a_second_specifier_in_one_directory_reads_the_module_apart() {
    let files = [
        (
            "node_modules/pkg/package.json",
            r#"{"main": "dist/index.js"}"#,
        ),
        ("node_modules/pkg/dist/index.js", ADD_JS),
        ("node_modules/@types/pkg/index.d.ts", ADD_DTS),
        (
            "node_modules/@types/pkg/dist/index.d.ts",
            "export declare function add(a: string, b: number): string;\n",
        ),
        (
            "c.ts",
            "import { add } from \"pkg/dist/index.js\";\nexport const h = add(\"1\", 2);\n",
        ),
    ];
    let main = "import { add } from \"pkg\";\nimport { h } from \"./c\";\n\
                console.log(add(1, 2), h);\n";
    assert_eq!(check("attypes-respelled", &files, main), Ok(()));
}

#[test]
fn a_type_the_files_of_a_module_read_apart_disagree_on_is_not_taken() {
    let decl = |t: &str| format!("export type T = {t};\nexport type U = number;\n");
    let (own, near) = (decl("number"), decl("string"));
    let files = [
        ("node_modules/pkg/package.json", r#"{"main": "index.js"}"#),
        ("node_modules/pkg/index.js", ADD_JS),
        ("node_modules/pkg/index.d.ts", own.as_str()),
        ("sub/node_modules/@types/pkg/index.d.ts", near.as_str()),
        (
            "sub/helper.ts",
            "import { add } from \"pkg\";\nexport const h = add(1, 2);\n",
        ),
    ];
    let with = |x: &'static str| {
        let mut files = files.to_vec();
        files.push(("x.ts", x));
        files
    };
    let main = "import { h } from \"./sub/helper\";\nimport { k } from \"./x\";\n\
                console.log(h, k);\n";
    // a type both files declare alike is taken
    let alike = "import type { U } from \"pkg\";\nexport const k: U = 1;\n";
    assert_eq!(check("attypes-alike", &with(alike), main), Ok(()));
    // one they disagree on is taken from neither: never the file tsc
    // reads for another importer
    let apart = "import type { T } from \"pkg\";\nexport const k: T = 1;\n";
    let err = check("attypes-apart", &with(apart), main).unwrap_err();
    assert!(err.contains("unknown type"), "{err}");
}

/// The error of a program whose x.ts names the type `T` of a module read
/// apart: `own` is the package's file, which tsc reads for x.ts, `near`
/// the one it reads for sub/helper.ts, and `value` one tsc accepts as a
/// `T` of `own`.
fn read_apart(tag: &str, own: &str, near: &str, value: &str) -> String {
    let x = format!("import type {{ T }} from \"pkg\";\nexport const k: T = {value};\n");
    let (own, near) = (format!("{own}{ADD_DTS}"), format!("{near}{ADD_DTS}"));
    let files = [
        ("node_modules/pkg/package.json", r#"{"main": "index.js"}"#),
        ("node_modules/pkg/index.js", ADD_JS),
        ("node_modules/pkg/index.d.ts", own.as_str()),
        ("sub/node_modules/@types/pkg/index.d.ts", near.as_str()),
        (
            "sub/helper.ts",
            "import { add } from \"pkg\";\nexport const h = add(1, 2);\n",
        ),
        ("x.ts", x.as_str()),
    ];
    let main = "import { h } from \"./sub/helper\";\nimport { k } from \"./x\";\n\
                console.log(h, k);\n";
    check(tag, &files, main).unwrap_err()
}

#[test]
fn merged_interfaces_alike_in_the_last_declaration_only_are_not_taken() {
    let err = read_apart(
        "attypes-merged",
        "export interface T { a: number }\nexport interface T { b: string }\n",
        "export interface T { a: string }\nexport interface T { b: string }\n",
        "{ a: 1, b: \"s\" }",
    );
    assert!(err.contains("unknown type"), "{err}");
}

#[test]
fn an_optional_member_against_one_that_may_be_undefined_is_not_taken() {
    let err = read_apart(
        "attypes-optional",
        "export type T = { a?: number };\n",
        "export type T = { a: number | undefined };\n",
        "{}",
    );
    assert!(err.contains("unknown type"), "{err}");
}

#[test]
fn literal_types_alike_once_widened_are_not_taken() {
    let err = read_apart(
        "attypes-literal",
        "export type T = \"a\";\n",
        "export type T = \"b\";\n",
        "\"a\"",
    );
    assert!(err.contains("unknown type"), "{err}");
}

mod reached;
