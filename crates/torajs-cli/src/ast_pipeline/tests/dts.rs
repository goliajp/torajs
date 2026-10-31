//! A JavaScript package's declaration file types its exports for the
//! checker: a call the declared signature refuses is a type error, as
//! tsc reports it, and nothing else about the program changes.

use std::path::{Path, PathBuf};

use torajs_core::{lexer, parser};

// the module's own bodies type nothing (`any` in, `any` out), so each
// refusal below comes from the declaration file alone
const INDEX_JS: &str = "export const k = JSON.parse(\"41\");\n\
                        export function f(x) { return k; }\n";
const INDEX_DTS: &str = "export declare function f(x: number): string;\n\
                         export declare const k: number;\n";
// a file this compiler does not read in full is read as absent
const UNREAD_DTS: &str = "import type { N } from \"./n\";\n\
                          export declare function f(x: N): string;\n";

/// A fresh directory holding `main.ts` (`src`) and a package `pkg`
/// with `index.js` and, if given, `index.d.ts`, removed again on drop.
struct Project(PathBuf);

impl Project {
    fn new(tag: &str, src: &str, dts: Option<&str>) -> Project {
        let dir = std::env::temp_dir().join(format!("tr-dts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let pkg = dir.join("node_modules/pkg");
        std::fs::create_dir_all(&pkg).unwrap();
        std::fs::write(pkg.join("index.js"), INDEX_JS).unwrap();
        if let Some(dts) = dts {
            std::fs::write(pkg.join("index.d.ts"), dts).unwrap();
        }
        std::fs::write(dir.join("main.ts"), src).unwrap();
        Project(dir)
    }

    /// The program `tr check` checks.
    fn ast(&self) -> Result<torajs_core::ast::Ast, String> {
        let entry = self.0.join("main.ts");
        let src = std::fs::read_to_string(&entry).unwrap();
        let tokens = lexer::tokenize(&src).expect("fixture lexes");
        let mut ast = parser::parse(&src, &tokens).expect("fixture parses");
        ast.source = src.clone();
        ast.warm_newline_cache();
        torajs_core::modules::resolve_imports(
            &mut ast,
            &self.0,
            Some(Path::new(&entry)),
            torajs_core::modules::DEFAULT_CONDITIONS,
        )?;
        super::super::run_ast_prelude(&mut ast).map_err(|_| "prelude".to_string())?;
        super::super::run_ast_desugar_pipeline(&mut ast).map_err(|_| "desugar".to_string())?;
        Ok(ast)
    }

    /// `tr check` over `main.ts`: the stage's error message, if any.
    fn check(&self) -> Result<(), String> {
        torajs_core::check::check_with_arity(&self.ast()?).map(|_| ())
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const ADMITTED: &str = "import { f, k } from \"pkg\";\n\
                        const s: string = f(k);\n\
                        console.log(s.length);\n\
                        function g(f: (s: string) => number) { return f(\"x\"); }\n\
                        console.log(g((s) => s.length));\n";

#[test]
fn uses_the_declaration_admits_check() {
    assert_eq!(
        Project::new("ok", ADMITTED, Some(INDEX_DTS)).check(),
        Ok(())
    );
}

#[test]
fn the_declaration_types_no_expression() {
    let typed = |dts: Option<&str>| {
        let p = Project::new(&format!("same{}", dts.is_some()), ADMITTED, dts);
        torajs_core::check::check_with_types(&p.ast().unwrap()).unwrap()
    };
    assert_eq!(typed(Some(INDEX_DTS)), typed(None));
}

const REFUSED: [&str; 3] = [
    "import { f } from \"pkg\";\nconsole.log(f(\"a\"));\n",
    "import { f } from \"pkg\";\nconst n: number = f(1);\n",
    "import { f } from \"pkg\";\nconsole.log(f());\n",
];

#[test]
fn without_a_declaration_read_each_refused_call_checks() {
    for (i, src) in REFUSED.iter().enumerate() {
        let p = Project::new(&format!("none{i}"), src, None);
        assert_eq!(p.check(), Ok(()), "{src}");
        let p = Project::new(&format!("unread{i}"), src, Some(UNREAD_DTS));
        assert_eq!(p.check(), Ok(()), "{src}");
    }
}

#[test]
fn an_argument_the_declaration_refuses_is_a_type_error() {
    let err = Project::new("arg", REFUSED[0], Some(INDEX_DTS))
        .check()
        .unwrap_err();
    assert!(err.contains("expected Number, got String"), "{err}");
}

#[test]
fn a_result_the_declaration_types_is_checked_at_that_type() {
    let err = Project::new("ret", REFUSED[1], Some(INDEX_DTS))
        .check()
        .unwrap_err();
    assert!(err.contains("String"), "{err}");
}

#[test]
fn a_missing_argument_the_declaration_requires_is_a_type_error() {
    let err = Project::new("arity", REFUSED[2], Some(INDEX_DTS))
        .check()
        .unwrap_err();
    assert!(err.contains("expected 1 argument(s)"), "{err}");
}
