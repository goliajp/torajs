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
        let mut files = vec![("node_modules/pkg/index.js", INDEX_JS), ("main.ts", src)];
        files.extend(dts.map(|d| ("node_modules/pkg/index.d.ts", d)));
        Project::with(tag, &files)
    }

    /// A fresh directory holding `files` as (relative path, contents).
    fn with(tag: &str, files: &[(&str, &str)]) -> Project {
        let dir = std::env::temp_dir().join(format!("tr-dts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (f, text) in files {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        }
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

// tsc reads no JavaScript file it has a declaration file for, nor any
// call in one: the module's own calls, and another JavaScript module's,
// are not held to the declaration
const SELF_JS: &str = "export function greet(name) { return \"hello \" + (name ?? \"world\"); }\n\
                       export const hello = () => greet();\n\
                       export const one = () => greet(1);\n\
                       export function inner() { return greet() + greet(2); }\n";
const SELF_DTS: &str = "export declare function greet(name: string): string;\n\
                        export declare const hello: () => string;\n";
const OTHER_JS: &str = "import { greet } from \"pkg\";\n\
                        export const other = () => greet() + greet(3);\n";

#[test]
fn a_call_in_a_javascript_module_is_not_held_to_the_declaration() {
    let main = "import { hello, one, inner } from \"pkg\";\n\
                import { other } from \"./other.js\";\n\
                console.log(hello(), one(), inner(), other());\n";
    let files = [
        ("node_modules/pkg/index.js", SELF_JS),
        ("node_modules/pkg/index.d.ts", SELF_DTS),
        ("other.js", OTHER_JS),
        ("main.ts", main),
    ];
    assert_eq!(Project::with("selfjs", &files).check(), Ok(()));
    // the same call in TypeScript source still is
    let main = "import { greet } from \"pkg\";\nconsole.log(greet());\n";
    let files = [
        ("node_modules/pkg/index.js", SELF_JS),
        ("node_modules/pkg/index.d.ts", SELF_DTS),
        ("main.ts", main),
    ];
    let err = Project::with("selfts", &files).check().unwrap_err();
    assert!(err.contains("expected 1 argument(s) to `greet`"), "{err}");
}

#[test]
fn a_refusal_names_the_declaration_as_the_source_spells_it() {
    // the entry's own `greet` makes the merge rename the package's
    let main = "import * as p from \"pkg\";\nconst greet = 1;\nconsole.log(p.greet(), greet);\n";
    let files = [
        ("node_modules/pkg/index.js", SELF_JS),
        ("node_modules/pkg/index.d.ts", SELF_DTS),
        ("main.ts", main),
    ];
    let err = Project::with("spelled", &files).check().unwrap_err();
    assert!(err.contains("expected 1 argument(s) to `greet`"), "{err}");
}

#[test]
fn a_javascript_entry_is_not_held_to_the_declaration() {
    let files = [
        ("node_modules/pkg/index.js", SELF_JS),
        ("node_modules/pkg/index.d.ts", SELF_DTS),
        (
            "main.js",
            "import { greet } from \"pkg\";\nconsole.log(greet(), greet(1));\n",
        ),
    ];
    let p = Project::with("jsentry", &files);
    let entry = p.0.join("main.js");
    let src = std::fs::read_to_string(&entry).unwrap();
    let tokens = lexer::tokenize(&src).unwrap();
    let mut ast = parser::parse(&src, &tokens).unwrap();
    ast.source = src.clone();
    ast.warm_newline_cache();
    torajs_core::modules::resolve_imports(
        &mut ast,
        &p.0,
        Some(Path::new(&entry)),
        torajs_core::modules::DEFAULT_CONDITIONS,
    )
    .unwrap();
    super::super::run_ast_prelude(&mut ast).unwrap();
    super::super::run_ast_desugar_pipeline(&mut ast).unwrap();
    assert!(torajs_core::check::check_with_arity(&ast).is_ok());
}

const ADD_JS: &str = "export function add(a, b) { return a + b; }\n";
const ADD_DTS: &str = "export declare function add(a: number, b: number): number;\n";

fn add_project(tag: &str, main: &str) -> Project {
    let files = [
        ("node_modules/pkg/index.js", ADD_JS),
        ("node_modules/pkg/index.d.ts", ADD_DTS),
        ("main.ts", main),
    ];
    Project::with(tag, &files)
}

// A spread the desugar expands into single arguments never reaches the
// check. These do: the callee is a function value (a function
// declaration is wrapped for the runtime spread lane), the call is not
// the statement's first evaluation (nothing hoists its source), and
// the source is not an array (nothing indexes it).
#[test]
fn a_spread_argument_ends_the_check() {
    let files = |main| {
        [
            (
                "node_modules/pkg/index.js",
                "export const add = (a, b) => a + b;\n",
            ),
            (
                "node_modules/pkg/index.d.ts",
                "export declare const add: (a: number, b: number) => number;\n",
            ),
            ("main.ts", main),
        ]
    };
    for (i, main) in [
        "import { add } from \"pkg\";\nconst s = new Set([1, 2]);\nconsole.log(0, add(...s));\n",
        "import { add } from \"pkg\";\nconst xs: any = JSON.parse(\"[1, 2]\");\nconsole.log(0, add(...xs));\n",
    ]
    .iter()
    .enumerate()
    {
        let p = Project::with(&format!("spread{i}"), &files(main));
        assert_eq!(p.check(), Ok(()), "{main}");
    }
}

#[test]
fn an_extra_argument_reads_as_it_does_for_a_typescript_function() {
    let declared = add_project(
        "extra",
        "import { add } from \"pkg\";\nconsole.log(add(1, 2, 3));\n",
    )
    .check();
    let local = add_project(
        "extralocal",
        "function add(a: number, b: number): number { return a + b; }\nconsole.log(add(1, 2, 3));\n",
    )
    .check();
    assert_eq!(declared, local);
}

// a type the declaration file declares names the same type for an
// importer that it names declared in the importer itself
const OPTIONS_DTS: &str = "export type Options = { loud: boolean };\n\
                           export declare function f(x: number): string;\n";

#[test]
fn an_imported_declared_type_types_as_a_local_one() {
    // the entry's expressions come first in the arena, the same in both
    let entry_types = |tag: &str, main: &str, dts: Option<&str>| {
        let p = Project::new(tag, main, dts);
        let n = parser::parse(main, &lexer::tokenize(main).unwrap())
            .unwrap()
            .exprs
            .len() as u32;
        let (_, types) = torajs_core::check::check_with_types(&p.ast().unwrap()).unwrap();
        let mut types: Vec<_> = types.into_iter().filter(|(e, _)| e.0 < n).collect();
        types.sort_by_key(|(e, _)| e.0);
        format!("{types:?}")
    };
    let body = "import { f } from \"pkg\";\n\
                const o: Options = { loud: true };\n\
                console.log(o.loud, f(1));\n";
    let imported = entry_types(
        "opts",
        &format!("import type {{ Options }} from \"pkg\";\n{body}"),
        Some(OPTIONS_DTS),
    );
    let local = entry_types(
        "optslocal",
        &format!("type Options = {{ loud: boolean }};\n{body}"),
        None,
    );
    assert_eq!(imported, local);
}

// tsc maps the declaration path through `typesVersions`, which is not
// read here: a package that has it is read as undeclared
#[test]
fn a_package_with_types_versions_is_not_held_to_its_types() {
    let files = |pkg: &'static str| {
        [
            ("node_modules/pkg/package.json", pkg),
            ("node_modules/pkg/index.js", SELF_JS),
            ("node_modules/pkg/index.d.ts", SELF_DTS),
            (
                "node_modules/pkg/ts5/index.d.ts",
                "export declare function greet(name?: string): string;\n",
            ),
            (
                "main.ts",
                "import { greet } from \"pkg\";\nconsole.log(greet());\n",
            ),
        ]
    };
    let versioned =
        r#"{"main": "index.js", "types": "index.d.ts", "typesVersions": {"*": {"*": ["ts5/*"]}}}"#;
    assert_eq!(Project::with("tv", &files(versioned)).check(), Ok(()));
    let plain = r#"{"main": "index.js", "types": "index.d.ts"}"#;
    let err = Project::with("tvplain", &files(plain)).check().unwrap_err();
    assert!(err.contains("expected 1 argument(s)"), "{err}");
}

#[test]
fn a_call_in_an_imported_typescript_module_is_held_to_the_declaration() {
    let files = [
        ("node_modules/pkg/index.js", SELF_JS),
        ("node_modules/pkg/index.d.ts", SELF_DTS),
        (
            "helper.ts",
            "import { greet } from \"pkg\";\nexport const h = () => greet();\n",
        ),
        (
            "main.ts",
            "import { h } from \"./helper.ts\";\nconsole.log(h());\n",
        ),
    ];
    let err = Project::with("tslib", &files).check().unwrap_err();
    assert!(err.contains("expected 1 argument(s)"), "{err}");
}

// the async and generator desugars move a body into a state machine;
// its calls are still the ones the source wrote
#[test]
fn a_call_in_a_suspending_body_is_held_to_the_declaration() {
    for (i, body) in [
        "async function f() { return greet(); }\nf().then((s) => console.log(s));\n",
        "async function f() { await 0; return greet(); }\nf().then((s) => console.log(s));\n",
        "function* f() { yield 0; yield greet(); }\nfor (const s of f()) console.log(s);\n",
    ]
    .iter()
    .enumerate()
    {
        let main = format!("import {{ greet }} from \"pkg\";\n{body}");
        let files = [
            ("node_modules/pkg/index.js", SELF_JS),
            ("node_modules/pkg/index.d.ts", SELF_DTS),
            ("main.ts", main.as_str()),
        ];
        let err = Project::with(&format!("async{i}"), &files).check();
        assert!(
            err.as_ref()
                .is_err_and(|e| e.contains("expected 1 argument(s)")),
            "{body}: {err:?}"
        );
    }
}
