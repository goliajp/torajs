use std::fmt::Write;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

use super::shape_only;
use crate::ast::class_computed_owner::retire_shapes;
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};
use crate::lexer::tokenize;
use crate::modules::resolve_state::ResolveState;
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};
use crate::parser::{parse, parse_into};

const MIX: &str = "[(console.log('ghost'), 'k')] = 11;
                   static [(console.log('static'), 's')] = 4;
                   [(console.log('method'), 'm')]() {}";

struct Tree(PathBuf);

impl Tree {
    fn new(main: &str, lib: &str) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!("torajs-ambient-{}-{id}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let tree = Self(path.canonicalize().unwrap());
        tree.write("main.ts", main);
        tree.write("lib.ts", lib);
        tree
    }

    fn write(&self, name: &str, source: &str) {
        fs::write(self.0.join(name), source).unwrap();
    }

    fn entry(&self) -> PathBuf {
        self.0.join("main.ts")
    }

    fn resolve(&self, ast: &mut Ast) -> Result<(), String> {
        resolve_imports(ast, &self.0, Some(&self.entry()), DEFAULT_CONDITIONS).map(|_| ())
    }

    fn resolved(&self, source: &str) -> Ast {
        let mut ast = parsed(source);
        self.resolve(&mut ast).unwrap();
        ast
    }

    fn load(&self, ast: &mut Ast) -> Vec<Stmt> {
        let mut state =
            ResolveState::new(ast, &self.0, Some(&self.entry()), DEFAULT_CONDITIONS, false);
        let (section, _, _, _) = state
            .load_section(ast, &self.0.join("lib.ts"), &self.0)
            .unwrap();
        section
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

fn parsed(source: &str) -> Ast {
    parse(source, &tokenize(source).unwrap()).unwrap()
}

fn append(ast: &mut Ast, source: &str) {
    parse_into(source, &tokenize(source).unwrap(), ast).unwrap();
}

fn counts(ast: &Ast) -> [usize; 6] {
    [
        ast.class_computed_keys.len(),
        ast.class_computed_owner.len(),
        ast.class_computed_owner.values().map(Vec::len).sum(),
        ast.class_computed_instance_fields.len(),
        ast.class_computed_static_fields.len(),
        ast.class_computed_static_field_pos.len(),
    ]
}

fn assert_owner(ast: &Ast, class: &str, number: u32, owner: u32) {
    let sentinel = format!("__ccm_{number}__");
    assert!(
        ast.class_computed_keys
            .contains_key(&(class.into(), sentinel.clone()))
    );
    assert_eq!(ast.class_computed_owner[&sentinel], [owner]);
}

fn unique<T>(mut items: impl Iterator<Item = T>) -> T {
    let item = items.next().expect("missing fixture item");
    assert!(items.next().is_none(), "fixture item is ambiguous");
    item
}

#[test]
fn l1_lifecycle_revisit() {
    for (first, next) in [("C", "D"), ("D", "C")] {
        let main = format!("import type {{ {first} }} from './lib'; type View = {first};");
        let lib =
            format!("export class {first} {{ [key()] = 1; }} function key() {{ return 'x'; }}");
        let tree = Tree::new(&main, &lib);
        let mut ast = tree.resolved(&main);
        assert_eq!(counts(&ast), [0; 6]);
        assert!(ast.type_only_classes.contains(first));

        append(
            &mut ast,
            &format!("class {next} {{ [other()] = 2; }} function other() {{ return 'y'; }}"),
        );
        assert_owner(&ast, next, 1, 2);
        tree.resolve(&mut ast).unwrap();
        assert_eq!(counts(&ast), [2, 2, 2, 2, 0, 0]);
        assert_owner(&ast, next, 1, 2);
        assert_owner(&ast, first, 2, 3);
        assert!(!ast.class_computed_owner.contains_key("__ccm_0__"));
    }
}

fn direct_class<'a>(stmts: &'a [Stmt], name: &str) -> &'a Stmt {
    unique(
        stmts
            .iter()
            .filter(|stmt| matches!(stmt, Stmt::ClassDecl { name: actual, .. } if actual == name)),
    )
}

fn exported_class(stmts: &[Stmt]) -> &Stmt {
    unique(stmts.iter().filter_map(|stmt| match stmt {
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } if matches!(inner.as_ref(), Stmt::ClassDecl { .. }) => Some(inner.as_ref()),
        _ => None,
    }))
}

fn constructor(decl: &Stmt) -> &[Stmt] {
    let Stmt::ClassDecl {
        ctor: Some(ctor), ..
    } = decl
    else {
        panic!("expected a class constructor");
    };
    &ctor.body
}

#[test]
fn l1_lifecycle_ancestors() {
    let main = "import type {C} from './lib';";
    for (parent, child) in [
        ("", ""),
        ("constructor() { f(); }", "constructor() { super(); g(); }"),
    ] {
        let lib = format!(
            "class P {{ x = 1; {MIX} {parent} }} export class C extends P {{ y = 2; {MIX} {child} }}"
        );
        let tree = Tree::new(main, &lib);
        let mut loaded = parsed(main);
        let section = tree.load(&mut loaded);
        let resolved = tree.resolved(main);
        assert_eq!(loaded.next_computed_key, 6);
        assert_eq!(counts(&loaded), [6, 6, 6, 2, 2, 2]);
        assert_eq!(resolved.next_computed_key, 6);
        assert_eq!(counts(&resolved), [0; 6]);
        assert!(matches!(&resolved.stmts[..2],
            [Stmt::ClassDecl { name: p, .. }, Stmt::ClassDecl { name: c, .. }] if p == "P" && c == "C"));

        for (name, raw, named_at) in [
            ("P", direct_class(&section, "P"), 1),
            ("C", exported_class(&section), 2),
        ] {
            let decl = direct_class(&resolved.stmts, name);
            let Stmt::ClassDecl { fields, .. } = decl else {
                unreachable!();
            };
            assert_eq!(fields.len(), 1);
            let retained = constructor(decl);
            let original = constructor(raw);
            let index = if parent.is_empty() { 0 } else { named_at };
            let Stmt::Expr(named_init) = original[index] else {
                panic!("expected a named field initializer");
            };
            assert!(matches!(loaded.get_expr(named_init), Expr::Assign { .. }));
            assert_eq!(resolved.get_expr(named_init), loaded.get_expr(named_init));
            let mut expected = original.to_vec();
            expected.remove(index + 1);
            assert_eq!(retained, expected);
            if parent.is_empty() {
                assert_eq!(retained.len(), 1);
                assert!(!resolved.ctor_field_init_end.contains_key(name));
                assert!(resolved.field_init_synth_ctors.contains(name));
            } else {
                assert_eq!(loaded.ctor_field_init_end[name], index + 2);
                assert_eq!(resolved.ctor_field_init_end[name], index + 1);
            }
        }
    }
}

#[test]
fn l1_lifecycle_faces() {
    let lib = format!("class C {{ {MIX} }} export {{ C as A, C as B }};");
    for (local, expected) in [("", [0; 6]), ("class C {}", [3, 3, 3, 1, 1, 1])] {
        let main = format!("import type {{ A, B }} from './lib'; {local}");
        let ast = Tree::new(&main, &lib).resolved(&main);
        assert_eq!(ast.next_computed_key, 3);
        assert_eq!(counts(&ast), expected);
        direct_class(&ast.stmts, "C");
        for alias in ["A", "B"] {
            unique(
                ast.stmts
                    .iter()
                    .filter(|stmt| matches!(stmt, Stmt::TypeDecl { name, .. } if name == alias)),
            );
        }
        if !local.is_empty() {
            for number in 0..3 {
                assert_owner(&ast, "C", number, 2);
            }
        }
    }
}

#[derive(Clone, Copy)]
enum NestedIn {
    Method,
    Constructor,
    Field,
}

fn nested_body(outer: &Stmt, location: NestedIn) -> &[Stmt] {
    match location {
        NestedIn::Method => {
            let Stmt::ClassDecl { methods, .. } = outer else {
                panic!("expected the containing class");
            };
            &unique(
                methods
                    .iter()
                    .filter(|method| method.name.as_str() == Some("f")),
            )
            .body
        }
        NestedIn::Constructor | NestedIn::Field => constructor(outer),
    }
}

#[derive(Debug, PartialEq)]
struct NestedKey {
    declaration: Stmt,
    enclosing_body: Vec<Stmt>,
    key: String,
    expression: (ExprId, Expr),
    instance: (String, String, Option<PropKey>),
    write: (ExprId, Expr),
    target: (ExprId, Expr),
    read: (ExprId, Expr),
    owners: Vec<u32>,
}

fn nested_key(ast: &Ast, outer: &Stmt, location: NestedIn) -> NestedKey {
    let inner = unique(
        nested_body(outer, location)
            .iter()
            .filter(|stmt| matches!(stmt, Stmt::ClassDecl { .. })),
    );
    let Stmt::ClassDecl { name, decl_id, .. } = inner else {
        unreachable!();
    };
    let ((class, key), &expression) = unique(
        ast.class_computed_keys
            .iter()
            .filter(|((_, key), _)| ast.class_computed_owner[key].contains(decl_id)),
    );
    assert_eq!(class, name);
    let instance = unique(
        ast.class_computed_instance_fields
            .iter()
            .filter(|row| &row.1 == key),
    );
    assert_eq!(&instance.0, name);

    let (write, target, read) = unique(constructor(inner).iter().filter_map(|stmt| {
        let Stmt::Expr(write) = *stmt else {
            return None;
        };
        let Expr::Assign { target, .. } = ast.get_expr(write) else {
            return None;
        };
        let Expr::Index { index, .. } = ast.get_expr(*target) else {
            return None;
        };
        Some((write, *target, *index))
    }));
    assert!(matches!(ast.get_expr(read), Expr::Ident(name) if name.starts_with("__ccmk_")));
    assert_eq!(ast.class_computed_owner[key], [*decl_id]);
    NestedKey {
        declaration: inner.clone(),
        enclosing_body: nested_body(outer, location).to_vec(),
        key: key.clone(),
        expression: (expression, ast.get_expr(expression).clone()),
        instance: instance.clone(),
        write: (write, ast.get_expr(write).clone()),
        target: (target, ast.get_expr(target).clone()),
        read: (read, ast.get_expr(read).clone()),
        owners: ast.class_computed_owner[key].clone(),
    }
}

#[test]
fn l1_lifecycle_nested() {
    let mut checked = Vec::new();
    for (label, location, body) in [
        (
            "method",
            NestedIn::Method,
            "f() { class D { [(console.log('inner'), 'x')] = 1; } return new D().x; }",
        ),
        (
            "ctor",
            NestedIn::Constructor,
            "constructor() { class D { [(console.log('inner'), 'x')] = 1; } console.log(new D().x); }",
        ),
        (
            "field",
            NestedIn::Field,
            "v = class D { [(console.log('inner'), 'x')] = 1; };",
        ),
    ] {
        for (suffix, prior) in [
            ("False", "console.log(5);"),
            ("True", "class D { x = 5; } console.log(new D().x);"),
        ] {
            let label = format!("{label}{suffix}");
            let main = format!("import type {{C}} from './lib'; {prior}");
            let lib = format!("export class C {{ {body} }}");
            let tree = Tree::new(&main, &lib);
            let entry = parsed(&main);
            let mut isolated = entry.clone();
            let section = tree.load(&mut isolated);
            let declaration = exported_class(&section);
            let before = nested_key(&isolated, declaration, location);
            let mut front = vec![declaration.clone()];
            shape_only(&mut isolated, &mut front[0]);
            retire_shapes(&mut isolated, &front);

            assert_eq!(counts(&isolated), [1, 1, 1, 1, 0, 0], "{label}");
            assert_eq!(
                nested_key(&isolated, &front[0], location),
                before,
                "{label}"
            );

            let mut resolved = entry;
            tree.resolve(&mut resolved).unwrap();
            assert_eq!(counts(&resolved), [1, 1, 1, 1, 0, 0], "{label}");
            assert_eq!(
                nested_key(&resolved, direct_class(&resolved.stmts, "C"), location),
                before,
                "{label}"
            );
            if suffix == "True" {
                let Stmt::ClassDecl { decl_id, .. } = direct_class(&resolved.stmts, "D") else {
                    unreachable!();
                };
                assert!(!before.owners.contains(decl_id), "{label}");
            }
            checked.push(label);
        }
    }
    assert_eq!(
        checked,
        [
            "methodFalse",
            "methodTrue",
            "ctorFalse",
            "ctorTrue",
            "fieldFalse",
            "fieldTrue"
        ]
    );
}

#[test]
fn l1_lifecycle_cjs() {
    let main = "import type {C} from './lib'; console.log(require('./value.cjs'));";
    let module =
        "'use strict'; class V { static [(console.log('k'),'x')] = 3; } module.exports = V.x;";
    for (extra, names) in [
        ("", 1),
        ("export class V { [(console.log('V'),'x')] = 11; }", 2),
    ] {
        let lib = format!("export class C {{ [(console.log('ghost'), 'k')] = 11; }} {extra}");
        let tree = Tree::new(main, &lib);
        tree.write("value.cjs", module);
        let good = tree.resolved(main);
        assert_eq!(counts(&good), [names, names, names, names - 1, 1, 1]);
        assert!(!good.class_computed_owner.contains_key("__ccm_0__"));
        let (static_class, sentinel, init) = &good.class_computed_static_fields[0];
        assert_eq!(sentinel, &format!("__ccm_{names}__"));
        assert_owner(&good, static_class, names as u32, names as u32 + 1);
        assert_eq!(good.get_expr(*init), &Expr::Number(3.0));
        assert!(
            good.class_computed_static_field_pos
                .contains_key(&(static_class.clone(), sentinel.clone()))
        );
        if names == 2 {
            assert_owner(&good, "V", 1, 2);
            assert_eq!(good.class_computed_instance_fields[0].1, "__ccm_1__");
        }

        let bad_main = main.replace("value.cjs", "value.json");
        tree.write("main.ts", &bad_main);
        tree.write("value.json", "{");
        let mut bad = parsed(&bad_main);
        let error = tree.resolve(&mut bad).unwrap_err();
        assert!(error.contains("value.json"), "{error}");
        assert!(bad.type_only_classes.contains("C"));
        assert!(!bad.class_computed_owner.contains_key("__ccm_0__"));
        assert!(
            bad.class_computed_keys
                .keys()
                .all(|(_, key)| key != "__ccm_0__")
        );

        tree.write("main.ts", main);
        assert_eq!(tree.resolved(main), good);
    }
}

fn check_type_imports(inject_classes: bool) {
    for count in [0, 32, 64] {
        let mut lib = "export type Face = { x: number };".to_string();
        let mut names = "Face".to_string();
        for i in 0..count {
            write!(lib, "export class A{i} {{ {MIX} }}").unwrap();
            if inject_classes {
                write!(names, ", A{i}").unwrap();
            }
        }
        let main = format!(
            "import type {{ {names} }} from './lib'; class X {{ [(console.log('live'), 'k')] = 5; }}"
        );
        let ast = Tree::new(&main, &lib).resolved(&main);
        let retained = if inject_classes { 0 } else { count };
        assert_eq!(
            counts(&ast),
            [
                3 * retained + 1,
                3 * retained + 1,
                3 * retained + 1,
                retained + 1,
                retained,
                retained
            ]
        );
        assert_eq!(ast.next_computed_key, 3 * count as u32 + 1);
        assert_owner(&ast, "X", 0, 1);
        for i in 0..count as u32 {
            for number in 3 * i + 1..=3 * i + 3 {
                if inject_classes {
                    assert!(
                        !ast.class_computed_owner
                            .contains_key(&format!("__ccm_{number}__"))
                    );
                } else {
                    assert_owner(&ast, &format!("A{i}"), number, i + 2);
                }
            }
        }
    }
}

#[test]
fn l1_lifecycle_unrequested() {
    check_type_imports(false);
}

#[test]
fn l1_lifecycle_injected() {
    check_type_imports(true);
    for source in ["", "class C {}", "class C { ['a'] = 1; [3] = 2; }"] {
        let mut ast = parsed(source);
        let front = ast.stmts.clone();
        retire_shapes(&mut ast, &front);
        assert_eq!(counts(&ast), [0; 6]);
        assert_eq!(ast.next_computed_key, 0);
    }
}
