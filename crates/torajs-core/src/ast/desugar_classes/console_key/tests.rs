use std::path::PathBuf;

use super::{Ast, Expr, Stmt, print_call, proven_keys, rewrite};
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};
use crate::{lexer, parser};

const KEY: &str = r#"class C { [console.log("key")] = 3; }"#;

struct Files {
    dir: PathBuf,
    entry: PathBuf,
}

impl Files {
    fn new(tag: &str, text: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("torajs-console-key-{tag}-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let entry = dir.join("main.ts");
        std::fs::write(&entry, text).unwrap();
        Self { dir, entry }
    }

    fn add(&self, name: &str, text: &str) {
        std::fs::write(self.dir.join(name), text).unwrap();
    }

    fn resolve(&self, ast: &mut Ast) {
        resolve_imports(ast, &self.dir, Some(&self.entry), DEFAULT_CONDITIONS).unwrap();
    }
}

impl Drop for Files {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).unwrap();
    }
}

fn parse(text: &str) -> Ast {
    parser::parse(text, &lexer::tokenize(text).unwrap()).unwrap()
}

fn append(ast: &mut Ast, text: &str) {
    parser::parse_into(text, &lexer::tokenize(text).unwrap(), ast).unwrap();
}

fn prepare(tag: &str, text: &str) -> Ast {
    let files = Files::new(tag, text);
    let mut ast = parse(text);
    files.resolve(&mut ast);
    ast
}

#[test]
fn k1_each_non_candidate_skips_the_proof_walk() {
    for (tag, text, key_count) in [
        ("empty", "", 0),
        ("ordinary", "class C { value = 1 }", 0),
        (
            "value",
            "function value(): number { return 42; } class C { [value()] = 1 }",
            1,
        ),
        (
            "unrelated",
            r#"class C { [(console.log("zero"), 0)] = 1 }"#,
            1,
        ),
        ("zero_args", "class C { [console.log()] = 1 }", 1),
        ("optional", "class C { [console.log?.(1)] = 1 }", 1),
        (
            "spread",
            "const args = [1]; class C { [console.log(...args)] = 1 }",
            1,
        ),
    ] {
        let ast = prepare(tag, text);
        assert_eq!(ast.class_computed_keys.len(), key_count, "{tag}");
        assert!(!ast.census.closed_console_modules, "{tag}");
        let (keys, visits) = proven_keys(&ast);
        assert!(keys.is_empty(), "{tag}");
        assert_eq!(
            (
                visits.keys,
                visits.statements,
                visits.expressions,
                visits.edges
            ),
            (0, 0, 0, 0),
            "{tag}"
        );
    }
}

#[test]
fn k1_each_literal_spread_parses_as_a_fixed_argument_list() {
    let ast = prepare("folded-spread", "class C { [console.log(...[1])] = 1 }");
    assert!(ast.census.closed_console_modules);
    assert_eq!(proven_keys(&ast).0.len(), 1);
}

#[test]
fn k1_each_two_proven_keys_are_rewritten_in_source_order() {
    let mut ast = prepare(
        "two",
        r#"
        class C {
            [console.log("first")] = 1;
            [console.info("second")] = 2;
        }
    "#,
    );
    assert!(ast.census.closed_console_modules);
    let (keys, visits) = proven_keys(&ast);
    assert_eq!(keys.len(), 2);
    assert_eq!(visits.keys, 2);
    assert_eq!(visits.expressions, ast.exprs.len());
    assert_eq!(visits.statements, 3);
    assert_eq!(visits.edges, ast.exprs.len());
    assert!(keys[0].0.0 < keys[1].0.0);
    rewrite(&mut ast);
    for (i, (old, key)) in keys.into_iter().enumerate() {
        let new = ast.class_computed_keys[&key];
        assert_eq!(new.0 as usize, visits.expressions + 2 * i + 1);
        assert!(print_call(&ast, old).is_some());
        assert!(matches!(ast.get_expr(new), Expr::Sequence { left, right }
            if *left == old && matches!(ast.get_expr(*right), Expr::String(s) if *s == "undefined")));
    }
}

#[test]
fn k1_each_uncertain_bindings_and_dynamic_code_keep_the_original_key() {
    for (tag, prefix) in [
        (
            "shadow",
            "const console = { log(n: number) { return n; } };",
        ),
        ("param", "function f(console: any) {}"),
        ("alias", "const alias = console;"),
        ("method_value", "const log = console.log;"),
        ("write", "function f() { console.log = console.info; }"),
        ("eval", r#"const e = eval; e("42");"#),
        ("constructor", "function f() {} f.constructor;"),
        ("dynamic_index", r#"const k = "log"; console[k](1);"#),
        ("host", "process.exit(0);"),
        ("unknown_global", "hostFunction();"),
        ("unknown_constructor", "new HostFunction();"),
        ("global", "const g = globalThis;"),
        (
            "reflection",
            r#"Object.getOwnPropertyDescriptor(console, "log");"#,
        ),
        ("spoofed_index", r#"const __ccmk_C_0 = "x";"#),
        (
            "user_write",
            r#"class T { constructor() { (this as any)["x"] = 1; } }"#,
        ),
    ] {
        let text = format!("{prefix}\n{KEY}");
        let mut ast = prepare(tag, &text);
        let original = ast.class_computed_keys.clone();
        assert_eq!(original.len(), 1, "{tag}");
        assert!(proven_keys(&ast).0.is_empty(), "{tag}");
        rewrite(&mut ast);
        assert_eq!(ast.class_computed_keys, original, "{tag}");
    }
}

#[test]
fn k1_each_later_module_writes_and_commonjs_keep_the_original_key() {
    let text = format!("{KEY}\nimport './lib';");
    let files = Files::new("write_lib", &text);
    files.add("lib.ts", "console.log = console.info;");
    let mut ast = parse(&text);
    files.resolve(&mut ast);
    assert_eq!(ast.class_computed_keys.len(), 1);
    assert!(ast.census.closed_console_modules);
    assert!(proven_keys(&ast).0.is_empty());

    let text = format!("{KEY}\nimport './lib.cjs';");
    let files = Files::new("commonjs", &text);
    files.add("lib.cjs", "'use strict'; module.exports = {};");
    let mut ast = parse(&text);
    files.resolve(&mut ast);
    assert_eq!(ast.class_computed_keys.len(), 1);
    assert!(!ast.census.closed_console_modules);
    assert!(proven_keys(&ast).0.is_empty());
}

#[test]
fn k1_each_a_static_import_can_close_the_walk() {
    let text = "import './lib';";
    let files = Files::new("closed", text);
    files.add("lib.ts", KEY);
    let mut ast = parse(text);
    files.resolve(&mut ast);
    assert!(ast.census.closed_console_modules);
    assert_eq!(proven_keys(&ast).0.len(), 1);
}

#[test]
fn k1_each_shared_key_member_or_receiver_declines_the_proof() {
    for index in 0..3 {
        let mut ast = prepare(&format!("shared-{index}"), KEY);
        let key = *ast.class_computed_keys.values().next().unwrap();
        let (member, receiver) = print_call(&ast, key).unwrap();
        ast.stmts.push(Stmt::Expr([key, member, receiver][index]));
        assert!(proven_keys(&ast).0.is_empty());
    }
}

#[test]
fn k1_each_an_instance_field_index_names_only_one_write() {
    let mut ast = prepare("field-index", KEY);
    let Stmt::ClassDecl {
        ctor: Some(ctor), ..
    } = &ast.stmts[0]
    else {
        panic!("expected implicit constructor");
    };
    let Stmt::Expr(assignment) = ctor.body[0] else {
        panic!("expected initializer assignment")
    };
    let Expr::Assign { target, value } = *ast.get_expr(assignment) else {
        panic!("expected assignment");
    };
    let Expr::Index { obj, index } = *ast.get_expr(target) else {
        panic!("expected index")
    };
    let Expr::As { expr, ty_ann } = ast.get_expr(obj).clone() else {
        panic!("expected cast")
    };
    let this = ast.add_expr(ast.get_expr(expr).clone());
    let cast = ast.add_expr(Expr::As { expr: this, ty_ann });
    let duplicate_index = ast.add_expr(ast.get_expr(index).clone());
    let duplicate_target = ast.add_expr(Expr::Index {
        obj: cast,
        index: duplicate_index,
    });
    let assign = ast.add_expr(Expr::Assign {
        target: duplicate_target,
        value,
    });
    let Stmt::ClassDecl {
        ctor: Some(ctor), ..
    } = &mut ast.stmts[0]
    else {
        panic!("expected implicit constructor");
    };
    ctor.body.push(Stmt::Expr(assign));
    assert!(proven_keys(&ast).0.is_empty());
}

#[test]
fn k1_each_constructor_name_must_identify_only_implicit_constructors() {
    let implicit = "class C { [console.log(1)] = 3; }";
    let explicit = "class C { [console.log(2)] = 4; constructor() {} }";
    let empty_explicit = "class C { constructor() {} }";
    for (tag, text, candidates, proven) in [
        ("implicit-only", implicit.to_string(), 1, 1),
        ("explicit-only", explicit.to_string(), 1, 0),
        (
            "other-name",
            format!("{implicit} class D {{ constructor() {{}} }}"),
            1,
            1,
        ),
        (
            "implicit-first",
            format!("function f() {{ {implicit} }} function g() {{ {explicit} }}"),
            2,
            0,
        ),
        (
            "explicit-first",
            format!("function g() {{ {explicit} }} function f() {{ {implicit} }}"),
            2,
            0,
        ),
        (
            "implicit-before-empty",
            format!("function f() {{ {implicit} }} function g() {{ {empty_explicit} }}"),
            1,
            0,
        ),
        (
            "empty-before-implicit",
            format!("function g() {{ {empty_explicit} }} function f() {{ {implicit} }}"),
            1,
            0,
        ),
    ] {
        let mut ast = prepare(tag, &text);
        assert!(ast.census.closed_console_modules, "{tag}");
        let original_keys = ast.class_computed_keys.clone();
        assert_eq!(original_keys.len(), candidates, "{tag}");
        assert_eq!(proven_keys(&ast).0.len(), proven, "{tag}");
        if proven == 0 {
            rewrite(&mut ast);
            assert_eq!(ast.class_computed_keys, original_keys, "{tag}");
        }
    }
}

#[test]
fn k1_each_a_throwing_argument_remains_in_the_original_call() {
    let text = r#"function fail(): number { throw "fail"; }
        class C { [console.log(fail())] = 1 }"#;
    let mut ast = prepare("throws", text);
    let (keys, _) = proven_keys(&ast);
    let [(original, key)] = keys.as_slice() else {
        panic!("expected one proven key")
    };
    let call = ast.get_expr(*original).clone();
    rewrite(&mut ast);
    assert_eq!(ast.get_expr(*original), &call);
    assert!(
        matches!(ast.get_expr(ast.class_computed_keys[key]), Expr::Sequence { left, .. }
        if left == original)
    );
}

#[test]
fn k1_each_resolving_again_without_an_entry_clears_the_old_proof() {
    let files = Files::new("without-entry", KEY);
    let mut ast = parse(KEY);
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 1);
    resolve_imports(&mut ast, &files.dir, None, DEFAULT_CONDITIONS).unwrap();
    assert!(!ast.census.closed_console_modules);
    assert!(proven_keys(&ast).0.is_empty());
}

#[test]
fn k1_each_a_failed_commonjs_link_clears_the_old_proof() {
    let files = Files::new("failed-link", KEY);
    let mut ast = parse(KEY);
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 1);
    append(&mut ast, r#"require("fs");"#);
    let error =
        resolve_imports(&mut ast, &files.dir, Some(&files.entry), DEFAULT_CONDITIONS).unwrap_err();
    assert_eq!(
        error,
        "require fs: require of a built-in module is not supported yet"
    );
    assert!(!ast.census.closed_console_modules);
    assert!(proven_keys(&ast).0.is_empty());
}

#[test]
fn k1_each_reparsing_and_resolving_rechecks_the_same_ast() {
    let files = Files::new("reparse", KEY);
    let mut ast = parse(KEY);
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 1);
    append(&mut ast, r#"class D { [console.log("new")] = 2; }"#);
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 2);
    append(&mut ast, "const alias = console;");
    files.resolve(&mut ast);
    assert!(ast.census.closed_console_modules);
    assert!(proven_keys(&ast).0.is_empty());
}

#[test]
fn k1_each_strict_script_clears_the_module_proof_on_revisit() {
    let text = format!(r#""use strict"; {KEY}"#);
    let files = Files::new("strict-script-goal", &text);
    let mut ast = parse(&text);
    assert!(ast.program_strict_prologue);
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 1);

    ast.sloppy_script_goal = true;
    assert!(!ast.program_is_sloppy());
    assert!(ast.census.closed_console_modules);
    let original = ast.class_computed_keys.clone();
    assert!(proven_keys(&ast).0.is_empty());
    rewrite(&mut ast);
    assert_eq!(ast.class_computed_keys, original);

    files.resolve(&mut ast);
    assert!(!ast.census.closed_console_modules);
    ast.sloppy_script_goal = false;
    assert!(proven_keys(&ast).0.is_empty());
    files.resolve(&mut ast);
    assert!(ast.census.closed_console_modules);
    assert_eq!(proven_keys(&ast).0.len(), 1);
}

#[cfg(unix)]
#[test]
fn k1_each_original_and_canonical_entry_names_are_rechecked() {
    use std::os::unix::fs::symlink;

    let files = Files::new("entry-symlinks", KEY);
    let mut ast = parse(KEY);
    let original = ast.class_computed_keys.clone();
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 1);

    for suffix in ["cts", "cjs", "d.ts", "d.mts", "tsx", "js"] {
        let unsupported = format!("alias.{suffix}");
        let entry = files.dir.join(&unsupported);
        symlink("main.ts", &entry).unwrap();
        resolve_imports(&mut ast, &files.dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
        assert!(!ast.census.closed_console_modules, "{unsupported}");
        assert!(proven_keys(&ast).0.is_empty(), "{unsupported}");

        let target = format!("target.{suffix}");
        files.add(&target, KEY);
        let entry = files.dir.join(format!("canonical-{suffix}.ts"));
        files.resolve(&mut ast);
        assert_eq!(proven_keys(&ast).0.len(), 1);
        symlink(&target, &entry).unwrap();
        resolve_imports(&mut ast, &files.dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
        assert!(!ast.census.closed_console_modules, "{target}");
        assert!(proven_keys(&ast).0.is_empty(), "{target}");
        rewrite(&mut ast);
        assert_eq!(ast.class_computed_keys, original, "{target}");

        files.resolve(&mut ast);
        assert_eq!(proven_keys(&ast).0.len(), 1);
    }

    let entry = files.dir.join("alias.mts");
    symlink("main.ts", &entry).unwrap();
    resolve_imports(&mut ast, &files.dir, Some(&entry), DEFAULT_CONDITIONS).unwrap();
    assert!(ast.census.closed_console_modules);
    assert_eq!(proven_keys(&ast).0.len(), 1);
}

#[cfg(unix)]
#[test]
fn k1_each_an_error_before_walking_clears_the_old_proof() {
    use std::{ffi::OsString, os::unix::ffi::OsStringExt};

    let files = Files::new("entry-error", KEY);
    let mut ast = parse(KEY);
    files.resolve(&mut ast);
    assert_eq!(proven_keys(&ast).0.len(), 1);

    append(&mut ast, "import.meta.url;");
    let invalid = files.dir.join(OsString::from_vec(vec![0xff]));
    let error =
        resolve_imports(&mut ast, &files.dir, Some(&invalid), DEFAULT_CONDITIONS).unwrap_err();
    assert!(error.starts_with("module path ") && error.ends_with(" is not valid UTF-8"));
    assert!(!ast.census.closed_console_modules);
    assert!(proven_keys(&ast).0.is_empty());
}
