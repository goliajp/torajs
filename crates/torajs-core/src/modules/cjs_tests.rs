use crate::ast::{Ast, Stmt};
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

/// Link the entry `src` in a fresh directory holding `files` (name,
/// text); answers the error, if any.
fn link(tag: &str, src: &str, files: &[(&str, &str)]) -> Result<(), String> {
    linked(tag, src, files).map(|_| ())
}

/// Does the linked program declare the function `name` at top level?
fn declares(ast: &Ast, name: &str) -> bool {
    (ast.stmts.iter()).any(|s| matches!(s, Stmt::FnDecl { name: n, .. } if n == name))
}

/// [`link`], answering the linked program.
fn linked(tag: &str, src: &str, files: &[(&str, &str)]) -> Result<Ast, String> {
    let dir = std::env::temp_dir().join(format!("torajs-cjs-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in files {
        let path = dir.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    let entry = dir.join("main.ts");
    std::fs::write(&entry, src).unwrap();
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    let out = resolve_imports(&mut ast, &dir, Some(&entry), DEFAULT_CONDITIONS).map(|_| ());
    std::fs::remove_dir_all(&dir).unwrap();
    out.map(|()| ast)
}

#[test]
fn a_require_some_scope_binds_loads_nothing() {
    // no file `./gone.cjs`: a require that reached the loader would
    // throw where it is called
    let src = "function f(require: (s: string) => string): string {\n  \
               return require(\"./gone.cjs\");\n}\n\
               try { throw 0; } catch (require) { console.log(require); }\n\
               console.log(f((s) => s));\n";
    assert!(!declares(
        &linked("scoped", src, &[]).unwrap(),
        "__cjs_missing"
    ));
    let free = "console.log(require(\"./gone.cjs\"));\n";
    assert!(declares(
        &linked("free", free, &[]).unwrap(),
        "__cjs_missing"
    ));
}

#[test]
fn a_require_of_a_built_in_module_still_fails_the_build() {
    let err = link("builtin", "try { require(\"fs\"); } catch {}\n", &[]).unwrap_err();
    assert_eq!(
        err,
        "require fs: require of a built-in module is not supported yet"
    );
}

#[test]
fn a_require_in_an_export_default_is_the_commonjs_one() {
    let src = "export default require(\"./gone.cjs\");\n";
    assert!(declares(
        &linked("default", src, &[]).unwrap(),
        "__cjs_missing"
    ));
}

#[test]
fn a_module_wrapper_inside_a_module_keeps_its_own_require() {
    let m = "\"use strict\";\n\
             const w = function (require, module) { module.exports = require(\"./gone\"); };\n\
             w((s) => s, {});\n";
    let ast = linked(
        "wrapper",
        "console.log(require(\"./m.cjs\"));\n",
        &[("m.cjs", m)],
    )
    .unwrap();
    assert!(!declares(&ast, "__cjs_missing"));
}

#[test]
fn a_non_literal_require_builds_and_looks_its_argument_up() {
    let src = "const n: string = \"./a.cjs\";\nconsole.log(require(n));\n";
    let a = ("a.cjs", "\"use strict\";\nexports.x = 1;\n");
    let ast = linked("dynamic", src, &[a]).unwrap();
    assert!(declares(&ast, "__cjs_require"));
    assert!(declares(&ast, "__cjs0_init"));
}

#[test]
fn a_package_name_is_tried_only_where_it_flows_into_the_argument() {
    // "other" is a package too, but only a message: it is not built in
    let src = "console.log(\"other\");\nconst base = \"pkg\";\n\
               let n: string = process.argv.length > 9 ? base : \"x\";\n\
               console.log(require(n));\n";
    let files = [
        (
            "node_modules/pkg/index.js",
            "\"use strict\";\nexports.p = 1;\n",
        ),
        (
            "node_modules/other/index.js",
            "\"use strict\";\nexports.o = 1;\n",
        ),
    ];
    let ast = linked("flow", src, &files).unwrap();
    assert!(declares(&ast, "__cjs0_init"));
    assert!(!declares(&ast, "__cjs1_init"));
}

#[test]
fn a_prefix_and_a_variable_name_no_file_without_a_whole_literal() {
    // Node loads ./lib/b.cjs here. tr settles at build time which
    // requests the call may name and does not enumerate a directory a
    // prefix points into, so no module is built in and the call throws
    // MODULE_NOT_FOUND when it runs
    let src = "const k: string = process.argv.length > 9 ? \"x\" : \"b\";\n\
               try { require(\"./lib/\" + k + \".cjs\"); } catch (e) { console.log(e); }\n";
    let b = ("lib/b.cjs", "\"use strict\";\nexports.b = 1;\n");
    let ast = linked("prefix", src, &[b]).unwrap();
    assert!(declares(&ast, "__cjs_require"));
    assert!(declares(&ast, "__cjs_missing"));
    assert!(!declares(&ast, "__cjs0_init"));
}

#[test]
fn a_built_in_name_built_from_parts_still_builds() {
    // a literal `require("fs")` fails the build; this one throws when it
    // runs, from `__cjs_require`'s built-in branch
    let src = "try { require(\"f\" + \"s\"); } catch (e) { console.log(e); }\n";
    let ast = linked("builtinparts", src, &[]).unwrap();
    assert!(declares(&ast, "__cjs_require"));
    assert!(!declares(&ast, "__cjs0_init"));
}

#[test]
fn a_literal_whose_file_does_not_load_leaves_the_build_alone() {
    // an ES module, and a module that requires a built-in one: a literal
    // require of either fails the build, a string that only might be
    // the argument of a require(<expr>) does not
    let src = "const n: string[] = [\"./e.mjs\", \"./b.cjs\"];\n\
               for (const s of n) { try { require(s); } catch {} }\n";
    let files = [
        ("e.mjs", "export const x = 1;\n"),
        ("b.cjs", "\"use strict\";\nrequire(\"fs\");\n"),
    ];
    let ast = linked("unloadable", src, &files).unwrap();
    assert!(declares(&ast, "__cjs_require"));
    assert!(!declares(&ast, "__cjs0_init"));
}

#[test]
fn the_entry_names_its_own_file_only_where_no_scope_binds_the_name() {
    let lets = |ast: &Ast| -> Vec<String> {
        (ast.stmts.iter())
            .filter_map(|s| match s {
                Stmt::LetDecl { name, .. } if name.starts_with("__cjs_") => Some(name.clone()),
                _ => None,
            })
            .collect()
    };
    let src = "console.log(__filename);\nfunction f(__dirname: string) { return __dirname; }\n";
    assert_eq!(
        lets(&linked("entryname", src, &[]).unwrap()),
        ["__cjs_filename"]
    );
    let own = "const __filename = \"mine\";\nconsole.log(__filename);\n";
    assert!(lets(&linked("entryown", own, &[]).unwrap()).is_empty());
}

#[test]
fn the_entry_keeps_the_name_it_does_not_assign_a_constant() {
    let src = "console.log(__filename);\n__dirname = 7 as any;\nconsole.log(__dirname);\n";
    let ast = linked("entrywrite", src, &[]).unwrap();
    let decl = |want: &str| {
        (ast.stmts.iter()).find_map(|s| match s {
            Stmt::LetDecl {
                name,
                mutable,
                type_ann,
                ..
            } if name == want => Some((*mutable, type_ann.clone())),
            _ => None,
        })
    };
    assert_eq!(decl("__cjs_filename"), Some((false, Some("string".into()))));
    assert_eq!(decl("__cjs_dirname"), Some((true, Some("any".into()))));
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
