use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use crate::ast::optional_members::counted_lifts;
use crate::ast::{Ast, PropKey, Stmt};
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

use super::COUNTS;

struct Tree(PathBuf);

impl Tree {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("torajs-optionals-{}-{n}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        Self(dir)
    }

    fn write(&self, path: &str, source: &str) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, source).unwrap();
    }

    fn make_entry(&self, source: &str) -> Ast {
        self.write("main.ts", source);
        parse(source)
    }

    fn resolve(&self, ast: &mut Ast) -> Result<Vec<(PathBuf, Vec<u8>)>, String> {
        let entry = self.0.join("main.ts");
        resolve_imports(ast, &self.0, Some(&entry), DEFAULT_CONDITIONS)
    }

    fn resolved(&self, source: &str) -> Ast {
        let mut ast = self.make_entry(source);
        self.resolve(&mut ast).unwrap();
        ast
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn parse(src: &str) -> Ast {
    crate::parser::parse(src, &crate::lexer::tokenize(src).unwrap()).unwrap()
}

fn names(ast: &Ast) -> Vec<&str> {
    ast.stmts
        .iter()
        .filter_map(|stmt| match stmt {
            Stmt::TypeDecl { name, .. } => Some(name.as_str()),
            _ => None,
        })
        .collect()
}

fn marks(ast: &Ast, name: &str, key: &str) -> (bool, bool) {
    let key = PropKey::from(key);
    (
        ast.optional_members.declared(name, &key),
        ast.optional_members.plain_at(name, &key),
    )
}

fn counted_resolve(tree: &Tree, src: &str) -> (Ast, [usize; 5]) {
    COUNTS.replace(Some([0; 5]));
    let ast = tree.resolved(src);
    (ast, COUNTS.take().unwrap())
}

#[test]
fn marks_follow_renamed_types_in_each_walk_order() {
    let tree = Tree::new();
    tree.write("lib.ts", "interface Raw { a?: number; b?: number | undefined; c?: number | null; m?(): void; required: number | undefined }
        export type {Raw as Face};
        export const value = 1;");
    for src in [
        "import type {Face} from './lib';",
        "import {value} from './lib'; console.log(value);",
        "import type {Face} from './lib'; import {value} from './lib'; console.log(value);",
        "import {value} from './lib'; import type {Face} from './lib'; console.log(value);",
    ] {
        let (ast, counts) = counted_resolve(&tree, src);
        assert_eq!(names(&ast), ["Face"], "{src}");
        assert_eq!(counts[4], 4, "{src}");
        assert_eq!(marks(&ast, "Face", "a"), (true, true));
        for key in ["b", "c", "m"] {
            assert_eq!(marks(&ast, "Face", key), (true, false));
        }
        for key in ["a", "b", "c", "m", "required"] {
            assert_eq!(marks(&ast, "Raw", key), (false, false));
        }
        assert_eq!(marks(&ast, "Face", "required"), (false, false));
    }
}

#[test]
fn structural_copies_each_receive_the_origin_and_alias_wrappers_do_not() {
    let tree = Tree::new();
    tree.write(
        "lib.ts",
        "type Raw = { x?: number };
        export type {Raw as Face, Raw as Next};
        export const value = 1;",
    );
    let ast = tree.resolved("import type {Face, Next as Local} from './lib';");
    assert_eq!(names(&ast), ["Face", "Next", "Local"]);
    assert_eq!(marks(&ast, "Face", "x"), (true, true));
    assert_eq!(marks(&ast, "Next", "x"), (true, true));
    assert_eq!(marks(&ast, "Local", "x"), (false, false));
    assert_eq!(marks(&ast, "Raw", "x"), (false, false));
}

#[test]
fn identical_source_spellings_in_different_modules_keep_their_members() {
    let tree = Tree::new();
    tree.write(
        "first.ts",
        "interface T { x?: number }; export type {T as First};",
    );
    tree.write(
        "second.ts",
        "interface T { y?: number | null }; export type {T as Second};",
    );
    let ast =
        tree.resolved("import type {First} from './first'; import type {Second} from './second';");
    for (name, x, y) in [
        ("T", (false, false), (false, false)),
        ("First", (true, true), (false, false)),
        ("Second", (false, false), (true, false)),
    ] {
        assert_eq!(marks(&ast, name, "x"), x);
        assert_eq!(marks(&ast, name, "y"), y);
    }
}

#[test]
fn unexported_and_local_types_do_not_mark_the_entry_declaration() {
    let tree = Tree::new();
    tree.write(
        "lib.ts",
        "interface T { private?: number }; export const value = 1;
        export function f() { interface T { local?: number }; return 1; }",
    );
    let mut ast =
        tree.resolved("import {f} from './lib'; interface T { entry: number | undefined }; f();");
    assert_eq!(names(&ast), ["T"]);
    assert!(ast.optional_members.none());
    crate::ast::resolve_type_decls(&mut ast).unwrap();
    assert!(names(&ast).contains(&"T$$scope1"));
    assert_eq!(ast.optional_members.all.len(), 1);
    assert_eq!(marks(&ast, "T$$scope1", "local"), (true, true));
    for key in ["entry", "private", "local", "absent"] {
        assert_eq!(marks(&ast, "T", key), (false, false));
    }
    let mut ast = tree.resolved("import type {f} from './lib'; interface T { entry: number };");
    crate::ast::resolve_type_decls(&mut ast).unwrap();
    assert_eq!(names(&ast), ["T"]);
    assert!(ast.optional_members.none());
}

#[test]
fn merged_interface_members_mark_the_first_landed_declaration() {
    let tree = Tree::new();
    tree.write(
        "lib.ts",
        "export interface T { x: number }
        export interface T { y?: number }
        export interface T { z?: number | null }",
    );
    let ast = tree.resolved("import type {T} from './lib';");
    assert_eq!(names(&ast), ["T"]);
    assert_eq!(marks(&ast, "T", "x"), (false, false));
    assert_eq!(marks(&ast, "T", "y"), (true, true));
    assert_eq!(marks(&ast, "T", "z"), (true, false));
}

#[test]
fn same_named_object_type_does_not_receive_interface_members() {
    let tree = Tree::new();
    tree.write(
        "lib.ts",
        "export type T = { x: number | undefined };
        export interface T { x?: number };",
    );
    let (ast, counts) = counted_resolve(&tree, "import type {T} from './lib';");
    assert_eq!(names(&ast), ["T"]);
    assert_eq!(marks(&ast, "T", "x"), (false, false));
    assert_eq!(counts, [2, 1, 2, 0, 0]);
}

#[test]
fn literal_records_keep_only_real_fields() {
    let tree = Tree::new();
    tree.write("lib.ts", "export interface T { x?: 'red' | 'blue' }");
    let ast = tree.resolved("import type {T} from './lib';");
    let Stmt::TypeDecl {
        fields, optional, ..
    } = &ast.stmts[0]
    else {
        panic!("the loaded type did not land");
    };
    assert!(optional.is_none());
    assert_eq!(
        fields,
        &[(PropKey::from("x"), "__undef(string)".to_string())]
    );
    let precise = ast.literal_type_decls["T"].as_ref().unwrap();
    assert_eq!(precise.len(), 1);
    assert_eq!(precise[0].0, "x");
    assert!(precise[0].1.contains("__lits("), "{precise:?}");
    assert_eq!(marks(&ast, "T", "x"), (true, true));
}

#[test]
fn parse_and_link_failures_leave_no_optional_members_on_retry() {
    let tree = Tree::new();
    for (bad, error) in [
        (
            "export interface T { leaked?: number }; export const value = ;",
            "SyntaxError",
        ),
        (
            "export interface T { leaked?: number }; export const absent = 1;",
            "does not",
        ),
    ] {
        tree.write("lib.ts", bad);
        let mut ast = tree.make_entry("import {value} from './lib'; console.log(value);");
        let actual = tree.resolve(&mut ast).unwrap_err();
        assert!(actual.contains(error), "{actual}");
        assert!(ast.optional_members.none());
        assert!(!names(&ast).contains(&"T"));
        tree.write(
            "lib.ts",
            "export interface T { kept?: number }; export const value = 1;",
        );
        tree.resolve(&mut ast).unwrap();
        assert_eq!(names(&ast), ["T"]);
        assert_eq!(marks(&ast, "T", "leaked"), (false, false));
        assert_eq!(marks(&ast, "T", "kept"), (true, true));
    }
}

#[test]
fn commonjs_json_failure_keeps_published_esm_members_only_in_that_ast() {
    let tree = Tree::new();
    let entry = "import {value} from './lib'; console.log(value, require('./data.json'));";
    tree.write(
        "lib.ts",
        "export interface T { before?: number }; export const value = 1;",
    );
    tree.write("data.json", r#"{"x": 1,}"#);
    let mut failed = tree.make_entry(entry);
    let error = tree.resolve(&mut failed).unwrap_err();
    assert!(
        error.starts_with("module resolution failure (SyntaxError): require "),
        "{error}"
    );
    assert!(error.contains("/data.json"), "{error}");
    assert_eq!(names(&failed), ["T"]);
    assert_eq!(marks(&failed, "T", "before"), (true, true));
    println!("cjs failure: {error}; retained {:?}", names(&failed));

    tree.write("data.json", r#"{"x": 1}"#);
    tree.write(
        "lib.ts",
        "export interface T { after?: number | null }; export const value = 2;",
    );
    let (retried, counts) = counted_resolve(&tree, entry);
    assert_eq!(names(&retried), ["T"]);
    assert_eq!(marks(&retried, "T", "before"), (false, false));
    assert_eq!(marks(&retried, "T", "after"), (true, false));
    assert_eq!(counts[4], 1);
    println!(
        "cjs retry: all={:?}, plain={:?}",
        retried.optional_members.all, retried.optional_members.plain
    );
}

#[path = "optional_alias_tests.rs"]
mod aliases;

#[test]
fn module_origin_visits_scale_with_the_number_of_declarations() {
    let tree = Tree::new();
    println!(
        "sizes Ast={} Stmt={} OptionalMembers={}",
        std::mem::size_of::<Ast>(),
        std::mem::size_of::<Stmt>(),
        std::mem::size_of::<crate::ast::optional_members::OptionalMembers>()
    );
    for n in [32, 64] {
        for (label, shape, counts) in [
            ("empty", "", [0; 5]),
            ("scalar", "type T# = number", [0; 5]),
            ("ordinary", "interface T# { x: number }", [0; 5]),
            ("optional", "interface T# { x?: number }", [n, n, n, n, n]),
            (
                "renamed",
                "interface T# { x?: number }; export type {T# as Face#}",
                [2 * n, n, 2 * n, n, n],
            ),
        ] {
            let mut lib = String::new();
            for i in 0..n {
                let decl = shape.replace('#', &i.to_string());
                if !decl.is_empty() {
                    writeln!(lib, "{decl};").unwrap();
                }
            }
            tree.write("lib.ts", &lib);
            let (ast, found) = counted_resolve(&tree, "import './lib';");
            println!("{label} {n} {found:?}");
            assert_eq!(found, counts, "{label} {n}");
            let count = counts[4];
            assert_eq!(ast.optional_members.all.len(), count);
            assert_eq!(ast.optional_members.plain.len(), count);
            if count == 0 {
                assert_eq!(ast.optional_members.all.capacity(), 0);
                assert_eq!(ast.optional_members.plain.capacity(), 0);
            }
        }
    }
}

#[test]
fn local_origins_survive_both_hoist_passes_and_ast_clone() {
    let tree = Tree::new();
    for n in [32, 64] {
        let mut lib = String::new();
        let mut entry = String::from("interface T { root?: number }; import {");
        for i in 0..n {
            writeln!(
                lib,
                "export function ready{i}() {{ interface T {{ fast?: number }}; return 0; }}"
            )
            .unwrap();
            writeln!(lib, "export function delayed{i}() {{ const seed = 0; interface T {{ slow?: typeof seed }}; return 0; }}").unwrap();
            writeln!(lib, "export function required{i}() {{ interface T {{ mandatory: number | undefined }}; return 0; }}").unwrap();
            write!(entry, "ready{i}, delayed{i}, required{i},").unwrap();
        }
        entry.push_str("} from './lib';");
        tree.write("lib.ts", &lib);
        let (ast, counts) = counted_resolve(&tree, &entry);
        assert_eq!(counts, [0; 5]);
        let cloned = ast.clone();
        for mut ast in [ast, cloned] {
            let counts = counted_lifts(|| {
                crate::ast::resolve_type_decls(&mut ast).unwrap();
            });
            assert_eq!(counts, [n, n]);
            assert_eq!(names(&ast).len(), 3 * n + 1);
            assert_eq!(ast.optional_members.all.len(), 2 * n + 1);
            assert_eq!(ast.optional_members.plain.len(), 2 * n + 1);
            let mut seen = [0; 4];
            for stmt in &ast.stmts {
                if let Stmt::TypeDecl {
                    name,
                    fields,
                    optional,
                    ..
                } = stmt
                {
                    assert!(optional.is_none());
                    assert_eq!(fields.len(), 1);
                    let (field, ann) = &fields[0];
                    assert!(!ann.contains("__typeof("));
                    let index = match field.lossy().as_ref() {
                        "fast" => 0,
                        "slow" => 1,
                        "mandatory" => 2,
                        "root" => 3,
                        _ => panic!("unexpected field {field:?}"),
                    };
                    let marked = index != 2;
                    assert_eq!(marks(&ast, name, field.lossy().as_ref()), (marked, marked));
                    seen[index] += 1;
                }
            }
            assert_eq!(seen, [n, n, n, 1]);
            println!("local {n} {counts:?} {}", ast.optional_members.all.len());
        }
    }
}
