//! A request carrying `with { type: "json" }` names a JSON module.
//! ECMA-262 HostLoadImportedModule lets the host either read such a
//! module as JSON or fail the load; tr reads a module as JSON when its
//! file is a `.json` one (`load_json`), so the same request reaching
//! any other file fails the link here rather than loading that file as
//! source — which would hand the importer a module it never asked for.
//! A dynamic-import candidate whose own request fails is a failed load
//! instead: that `import()` rejects (`dyn_import::collect_candidates`).
//!
//! The failure is a SyntaxError, statically and through `import()`. The
//! spec does not name the error a host raises when it declines a module
//! type for a file; tr reports it as a module that does not parse as
//! the type asked for, the error ParseJSONModule raises for a file that
//! is not JSON, and bun raises a SyntaxError for the same request.

use std::path::Path;

use crate::ast::Stmt;

use crate::modules::resolve_path::resolve_path;

/// Whether a WithClause asks for a JSON module.
fn wants_json(attributes: &[(String, String)]) -> bool {
    attributes.iter().any(|(k, v)| k == "type" && v == "json")
}

/// Check every `type: "json"` request among one module's top-level
/// declarations, whose sources resolve against `dir`.
pub(in crate::modules) fn check(
    stmts: &[Stmt],
    dir: &Path,
    conditions: &[&str],
) -> Result<(), String> {
    for s in stmts {
        let (source, attributes) = match s {
            Stmt::ImportDecl {
                source,
                attributes,
                type_only: false,
                ..
            } => (source, attributes),
            Stmt::ExportDecl {
                source: Some(source),
                attributes,
                type_only: false,
                ..
            } => (source, attributes),
            _ => continue,
        };
        if !wants_json(attributes) {
            continue;
        }
        let path = resolve_path(dir, source, conditions)?;
        if path.extension().is_none_or(|e| e != "json") {
            return Err(format!(
                "module resolution failure (SyntaxError): import {source} with type \"json\": \
                 {} is not a .json file, and tr reads a JSON module only from one",
                path.display()
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

    /// `resolve_imports` over an entry `src` beside the given files.
    fn link(tag: &str, src: &str, files: &[(&str, &str)]) -> Result<(), String> {
        let dir =
            std::env::temp_dir().join(format!("torajs-json-req-{tag}-{}", std::process::id()));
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
    fn a_json_request_reaches_a_json_file() {
        let src = "import d from \"./a.json\" with { type: \"json\" };\nconsole.log(d);\n";
        link("ok", src, &[("a.json", "[1]")]).unwrap();
    }

    #[test]
    fn a_json_request_for_source_fails_the_link() {
        let src = "import d from \"./a\" with { type: \"json\" };\nconsole.log(d);\n";
        let err = link("src", src, &[("a.ts", "export default 1;")]).unwrap_err();
        assert!(err.contains("is not a .json file"), "{err}");
        let src = "export * from \"./a\" with { type: \"json\" };\n";
        let err = link("star", src, &[("a.ts", "export const b = 1;")]).unwrap_err();
        assert!(err.contains("is not a .json file"), "{err}");
    }

    #[test]
    fn a_candidates_own_json_request_leaves_the_link() {
        let files = [
            (
                "cand.ts",
                "import d from \"./data.ts\" with { type: \"json\" };\nexport const v = d;\n",
            ),
            ("data.ts", "export default 1;\n"),
        ];
        link("dyn", "import(\"./cand.ts\");\n", &files).unwrap();
    }

    #[test]
    fn a_json_module_has_no_named_export() {
        let src = "import { a } from \"./a.json\" with { type: \"json\" };\nconsole.log(a);\n";
        let err = link("named", src, &[("a.json", "{\"a\": 1}")]).unwrap_err();
        assert!(err.contains("SyntaxError"), "{err}");
    }
}
