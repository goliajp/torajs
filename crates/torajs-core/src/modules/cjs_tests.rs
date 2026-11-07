use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

/// Link the entry `src` in a fresh directory holding `files` (name,
/// text); answers the error, if any.
fn link(tag: &str, src: &str, files: &[(&str, &str)]) -> Result<(), String> {
    let dir = std::env::temp_dir().join(format!("torajs-cjs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let entry = dir.join("main.ts");
    std::fs::write(&entry, src).unwrap();
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    let out = resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).map(|_| ());
    std::fs::remove_dir_all(&dir).unwrap();
    out
}

#[test]
fn a_require_some_scope_binds_loads_nothing() {
    // no file `./gone.cjs`: a require that reached the loader would fail
    let src = "function f(require: (s: string) => string): string {\n  \
               return require(\"./gone.cjs\");\n}\n\
               try { throw 0; } catch (require) { console.log(require); }\n\
               console.log(f((s) => s));\n";
    assert_eq!(link("scoped", src, &[]), Ok(()));
    let free = "console.log(require(\"./gone.cjs\"));\n";
    assert!(
        link("free", free, &[])
            .unwrap_err()
            .starts_with("require path not found: ./gone.cjs")
    );
}

#[test]
fn a_require_in_an_export_default_is_the_commonjs_one() {
    let src = "export default require(\"./gone.cjs\");\n";
    assert!(
        link("default", src, &[])
            .unwrap_err()
            .starts_with("require path not found: ./gone.cjs")
    );
}

#[test]
fn a_module_wrapper_inside_a_module_keeps_its_own_require() {
    let m = "\"use strict\";\n\
             const w = function (require, module) { module.exports = require(\"./gone\"); };\n\
             w((s) => s, {});\n";
    assert_eq!(
        link(
            "wrapper",
            "console.log(require(\"./m.cjs\"));\n",
            &[("m.cjs", m)]
        ),
        Ok(())
    );
}

#[test]
fn an_invalid_json_document_fails_the_require() {
    let err = link(
        "badjson",
        "console.log(require(\"./d.json\"));\n",
        &[("d.json", "{\"a\": 1,}")],
    )
    .unwrap_err();
    assert!(
        err.starts_with("module resolution failure (SyntaxError): require "),
        "{err}"
    );
}
