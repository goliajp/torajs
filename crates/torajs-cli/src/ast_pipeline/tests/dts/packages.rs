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
