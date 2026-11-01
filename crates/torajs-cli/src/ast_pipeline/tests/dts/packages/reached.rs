//! A module's declaration file read through a specifier that is no
//! package name, or for an importer that comes after a JavaScript one,
//! or found in two places alike.

use super::{ADD_DTS, ADD_JS, check};

const SUM_DTS: &str = "export declare function add(a: number, b: number): number;\n\
                       export type Sum = { v: number };\n";

/// A program whose JavaScript module `a.js` asks for `pkg/math.js`
/// before `main.ts` (`call`) does: tsc reads no declaration for the
/// first, and the second asks only for a name already in the program.
fn javascript_first(tag: &str, call: &str) -> Result<(), String> {
    let files = [
        ("node_modules/pkg/package.json", r#"{"types": "math.d.ts"}"#),
        ("node_modules/pkg/math.js", ADD_JS),
        ("node_modules/pkg/math.d.ts", SUM_DTS),
        (
            "a.js",
            "import { add } from \"pkg/math.js\";\nexport const a = add(1, 2);\n",
        ),
    ];
    let main = format!(
        "import {{ a }} from \"./a.js\";\nimport {{ add, type Sum }} from \"pkg/math.js\";\n\
         const s: Sum = {{ v: {call} }};\nconsole.log(a, s.v);\n"
    );
    check(tag, &files, &main)
}

#[test]
fn a_typescript_importer_after_a_javascript_one_reads_the_declaration() {
    assert_eq!(javascript_first("js-first-ok", "add(1, 2)"), Ok(()));
    let err = javascript_first("js-first-refused", "add(\"1\", 2)").unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

#[test]
fn an_imports_specifier_reads_the_declaration_its_target_reads() {
    let files = [
        (
            "package.json",
            r##"{"imports": {"#math": "./src/math.js"}}"##,
        ),
        ("src/math.js", ADD_JS),
        ("src/math.d.ts", SUM_DTS),
    ];
    let main = |call: &str| {
        format!(
            "import {{ add, type Sum }} from \"#math\";\n\
             const s: Sum = {{ v: {call} }};\nconsole.log(s.v);\n"
        )
    };
    assert_eq!(check("imports-ok", &files, &main("add(1, 2)")), Ok(()));
    let err = check("imports-refused", &files, &main("add(\"1\", 2)")).unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

#[test]
fn an_imports_condition_before_types_reads_the_targets_declaration() {
    // "default" matches first, so tsc reads src/math.d.ts beside the
    // target, not the "types" file after it
    let files = [
        (
            "package.json",
            r##"{"imports": {"#math": {"default": "./src/math.js", "types": "./types/math.d.ts"}}}"##,
        ),
        ("src/math.js", ADD_JS),
        ("src/math.d.ts", ADD_DTS),
        (
            "types/math.d.ts",
            "export declare function add(a: string, b: number): string;\n",
        ),
    ];
    let main = |call: &str| format!("import {{ add }} from \"#math\";\nconsole.log({call});\n");
    assert_eq!(
        check("imports-order-ok", &files, &main("add(1, 2)")),
        Ok(())
    );
    let err = check("imports-order-refused", &files, &main("add(\"1\", 2)")).unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

#[test]
fn a_relative_module_a_javascript_importer_reached_first_holds_the_call() {
    let files = [
        ("lib.js", ADD_JS),
        ("lib.d.ts", SUM_DTS),
        (
            "a.js",
            "import { add } from \"./lib.js\";\nexport const a = add(1, 2);\n",
        ),
    ];
    let main = |call: &str| {
        format!(
            "import {{ a }} from \"./a.js\";\nimport {{ add, type Sum }} from \"./lib.js\";\n\
             const s: Sum = {{ v: {call} }};\nconsole.log(a, s.v);\n"
        )
    };
    assert_eq!(
        check("relative-js-first-ok", &files, &main("add(1, 2)")),
        Ok(())
    );
    let err = check("relative-js-first-refused", &files, &main("add(\"1\", 2)")).unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

/// A program whose importers in the root and in sub/ find `@types/pkg`
/// in two places that declare it alike; sub/s.ts makes the call `call`.
fn alike_apart(tag: &str, call: &str) -> Result<(), String> {
    let s = format!("import {{ add }} from \"pkg\";\nexport const s = {call};\n");
    let files = [
        ("node_modules/pkg/package.json", r#"{"main": "index.js"}"#),
        ("node_modules/pkg/index.js", ADD_JS),
        ("node_modules/@types/pkg/index.d.ts", ADD_DTS),
        ("sub/node_modules/@types/pkg/index.d.ts", ADD_DTS),
        (
            "a.js",
            "import { add } from \"pkg\";\nexport const a = add(1, 2);\n",
        ),
        ("sub/s.ts", s.as_str()),
    ];
    let main = "import { a } from \"./a.js\";\nimport { add } from \"pkg\";\n\
                import { s } from \"./sub/s\";\nconsole.log(a, add(1, 2), s);\n";
    check(tag, &files, main)
}

#[test]
fn files_apart_that_declare_a_module_alike_hold_the_call() {
    assert_eq!(alike_apart("alike-apart-ok", "add(1, 2)"), Ok(()));
    let err = alike_apart("alike-apart-refused", "add(\"1\", 2)").unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}
