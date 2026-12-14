use std::{fs, path::PathBuf};

use crate::ast::{PropKey, early_label_errors_in, lib_label_errors};
use crate::modules::{DEFAULT_CONDITIONS, resolve_imports};

use super::*;

const ENTRY: &str = "import './lib'; class C {}";

fn parse(src: &str) -> Ast {
    crate::parser::parse(src, &crate::lexer::tokenize(src).unwrap()).unwrap()
}

fn append(ast: &mut Ast, src: &str) {
    crate::parser::parse_into(src, &crate::lexer::tokenize(src).unwrap(), ast).unwrap();
}

#[test]
fn b1_class_route_graph() {
    for (case, expected) in [
        ("clean", Ok(())),
        ("shared", Err("shared")),
        ("missing", Err("missing-this")),
        ("wrong", Err("wrong-this")),
        ("detached", Err("orphan")),
        ("orphan-parent", Err("shared")),
        ("diamond", Err("shared")),
        ("cycle", Err("shared")),
        ("range", Err("range")),
        ("side-overlap", Err("unclaimed-this")),
        ("same-twice", Err("shared")),
    ] {
        let mut ast =
            parse("class C { static f() { class C { static g() { return this } } C; } } C;");
        let mut lib = std::mem::take(&mut ast.stmts);
        append(&mut ast, ENTRY);
        let local_read = expr_id(
            &ast,
            |expr| matches!(expr, Expr::Ident(name) if name == "C"),
        );
        let static_this = *ast.static_this_sites.keys().next().unwrap();
        let beyond = ExprId(ast.exprs.len() as u32);

        match case {
            "clean" => {}
            "shared" => lib.push(Stmt::Expr(local_read)),
            "missing" => ast.static_this_sites.clear(),
            "wrong" => {
                ast.static_this_sites.insert(static_this, "Other".into());
            }
            "detached" => {
                ast.add_expr(Expr::Ident("C".into()));
            }
            "orphan-parent" => {
                ast.add_expr(Expr::Member {
                    obj: local_read,
                    name: "v".into(),
                });
            }
            "diamond" => {
                let read = ast.add_expr(Expr::Number(1.0));
                let parent = ast.add_expr(Expr::Sequence {
                    left: read,
                    right: read,
                });
                lib.push(Stmt::Expr(parent));
            }
            "cycle" => {
                let cycle = ast.add_expr(Expr::Member {
                    obj: beyond,
                    name: "v".into(),
                });
                lib.push(Stmt::Expr(cycle));
            }
            "range" => lib.push(Stmt::Expr(beyond)),
            "side-overlap" => {
                ast.static_this_sites.insert(local_read, "C".into());
            }
            "same-twice" => lib.push(lib.last().unwrap().clone()),
            _ => unreachable!(),
        }
        let verdict = prove(&ast, &lib, 0, &mut Plan::default());
        assert_eq!(verdict, expected, "{case}");
    }
}

#[test]
fn b1_class_route_prefix() {
    for (case, expected) in [
        ("prefix-ok", Ok(())),
        ("target-range", Err("nested-range")),
        ("obj-range", Err("nested-range")),
        ("target-cross", Err("nested-range")),
        ("obj-cross", Err("nested-range")),
        ("key-ok", Ok(())),
        ("wrong-owner", Err("owner-row")),
        ("extra-owner", Err("owner-row")),
        ("wrong-name", Err("owner-row")),
        ("wrong-key-name", Err("dynamic")),
        ("wrong-sentinel", Err("owner-row")),
        ("wrong-position", Err("predecessor")),
        ("read-mismatch", Err("generated")),
        ("read-missing", Err("read")),
        ("extra-static", Err("static-table")),
        ("unbound-row", Err("predecessor")),
    ] {
        let mut ast = Ast::default();
        let outside = ast.add_expr(Expr::This);
        let floor = ast.exprs.len();
        append(
            &mut ast,
            "class Other { [console.log('key')] = 1 } class C {
                static f() { class C { x = 3 } console.log(new C().x) }
            } C.f();",
        );
        let lib = std::mem::take(&mut ast.stmts);
        append(&mut ast, ENTRY);
        let invalid = if case.ends_with("cross") {
            outside
        } else {
            ExprId(ast.exprs.len() as u32)
        };
        let assignment = expr_id(
            &ast,
            |expr| matches!(expr, Expr::Assign { target, .. } if matches!(ast.get_expr(*target), Expr::Member { .. })),
        );
        let Expr::Assign { target: member, .. } = *ast.get_expr(assignment) else {
            unreachable!()
        };
        let sentinel = ast.class_computed_instance_fields[0].1.clone();
        let read = expr_id(
            &ast,
            |expr| matches!(expr, Expr::Ident(name) if name.starts_with("__ccmk_")),
        );
        match case {
            "prefix-ok" | "key-ok" => {}
            "target-range" | "target-cross" => {
                let Expr::Assign { target, .. } = &mut ast.exprs[assignment.0 as usize] else {
                    unreachable!()
                };
                *target = invalid;
            }
            "obj-range" | "obj-cross" => {
                let Expr::Member { obj, .. } = &mut ast.exprs[member.0 as usize] else {
                    unreachable!()
                };
                *obj = invalid;
            }
            "wrong-owner" => ast.class_computed_owner.get_mut(&sentinel).unwrap()[0] = u32::MAX,
            "extra-owner" => ast
                .class_computed_owner
                .get_mut(&sentinel)
                .unwrap()
                .push(u32::MAX),
            "wrong-name" => ast.class_computed_instance_fields[0].0 = "Bogus".into(),
            "wrong-key-name" => {
                let key = ast
                    .class_computed_keys
                    .remove(&("Other".into(), sentinel.clone()))
                    .unwrap();
                ast.class_computed_keys
                    .insert(("Bogus".into(), sentinel), key);
            }
            "wrong-sentinel" => ast.class_computed_instance_fields[0].1 = "__ccm_100__".into(),
            "wrong-position" => {
                ast.class_computed_instance_fields[0].2 = Some(PropKey::from("z".to_owned()));
            }
            "read-mismatch" => ast.exprs[read.0 as usize] = Expr::Ident("__ccmk_Other_43".into()),
            "read-missing" => ast.exprs[read.0 as usize] = Expr::Null,
            "extra-static" => {
                ast.class_computed_static_field_pos
                    .insert(("Other".into(), sentinel), 0);
            }
            "unbound-row" => ast.class_computed_instance_fields.clear(),
            _ => unreachable!(),
        }
        let verdict = prove(&ast, &lib, floor, &mut Plan::default());
        assert_eq!(verdict, expected, "{case}");
    }
}

fn expr_id(ast: &Ast, predicate: impl FnMut(&Expr) -> bool) -> ExprId {
    ExprId(ast.exprs.iter().position(predicate).unwrap() as u32)
}

struct Fixture(PathBuf);

impl Fixture {
    fn new(tag: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("torajs-class-scope-{tag}-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path.canonicalize().unwrap())
    }

    fn resolve(&self, entry: &str, lib: &str) -> Ast {
        let entry_path = self.0.join("main.ts");
        fs::write(&entry_path, entry).unwrap();
        fs::write(self.0.join("lib.ts"), lib).unwrap();
        fs::write(self.0.join("third.ts"), "export class Extra {}").unwrap();
        fs::write(self.0.join("plain.cjs"), "module.exports = 42;").unwrap();
        let mut ast = parse(entry);
        let files =
            resolve_imports(&mut ast, &self.0, Some(&entry_path), DEFAULT_CONDITIONS).unwrap();
        assert!(files.iter().any(|(path, _)| path == &self.0.join("lib.ts")));
        ast
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}

#[test]
fn b1_class_route_requests() {
    let fixture = Fixture::new("requests");
    let entry_b = "import './lib'; class B {}";
    let entry_ab = "import './lib'; class A {} class B {}";
    let entry_repeat = "import './lib'; class C {} import './lib';";
    let a = "class A { static f() { class A {} new A(); } } A.f();";
    let b = "class B { static f() { class B {} new B(); } } B.f();";
    let b_outer = "class B { static f() { new B(); } } B.f();";
    let c = "class C { static f() { class C {} new C(); } } C.f();";

    for (case, entry, lib, unchanged, renamed) in [
        ("direct", ENTRY, c.to_owned(), &["C"][..], &[][..]),
        ("repeat", entry_repeat, c.to_owned(), &[][..], &["C"][..]),
        (
            "sites",
            ENTRY,
            format!("{c} require('./plain.cjs');"),
            &[][..],
            &["C"][..],
        ),
        (
            "static",
            ENTRY,
            format!("import './third'; {c}"),
            &[][..],
            &["C"][..],
        ),
        (
            "miss-ab",
            entry_b,
            format!("{a}{b}"),
            &["A"][..],
            &["B"][..],
        ),
        (
            "hit-ba",
            entry_b,
            format!("{b}{a}"),
            &["B", "A"][..],
            &[][..],
        ),
        (
            "empty-ab",
            entry_b,
            format!("{a}{b_outer}"),
            &["A"][..],
            &["B"][..],
        ),
        (
            "empty-ba",
            entry_b,
            format!("{b_outer}{a}"),
            &["A"][..],
            &["B"][..],
        ),
        (
            "both-ab",
            entry_ab,
            format!("{a}{b}"),
            &["A", "B"][..],
            &[][..],
        ),
        (
            "both-ba",
            entry_ab,
            format!("{b}{a}"),
            &["B", "A"][..],
            &[][..],
        ),
    ] {
        let ast = fixture.resolve(entry, &lib);
        let spellings: Vec<_> = ast
            .exprs
            .iter()
            .filter_map(|expr| match expr {
                Expr::New { class_name, .. }
                    if matches!(original_name(class_name), "A" | "B" | "C") =>
                {
                    Some(class_name.as_str())
                }
                _ => None,
            })
            .collect();
        assert_eq!(spellings.len(), unchanged.len() + renamed.len(), "{case}");
        for name in unchanged {
            assert!(spellings.contains(name), "{case}: {spellings:?}");
        }
        for name in renamed {
            assert!(
                spellings.iter().any(|spelling| {
                    spelling.starts_with("__m") && original_name(spelling) == *name
                }),
                "{case}: {spellings:?}"
            );
        }
    }

    let modifiers = ["", "async ", "static ", "static async "];
    let retained_local_reads = modifiers.map(|modifier| {
        let lib = format!("class C {{ {modifier}f() {{ class C {{}} new C(); }} }} C;");
        let ast = fixture.resolve(ENTRY, &lib);
        let decl_id = ast
            .stmts
            .iter()
            .find_map(|stmt| match stmt {
                Stmt::ClassDecl { name, decl_id, .. }
                    if name.starts_with("__m") && original_name(name) == "C" =>
                {
                    Some(*decl_id)
                }
                _ => None,
            })
            .unwrap();
        assert_eq!(
            crate::ast::unit_marks::async_method(
                &ast,
                decl_id,
                modifier.starts_with("static "),
                &PropKey::from("f"),
            ),
            modifier.contains("async "),
            "{modifier:?}"
        );
        let spellings: Vec<_> = ast
            .exprs
            .iter()
            .filter_map(|expr| match expr {
                Expr::New { class_name, .. } if original_name(class_name) == "C" => {
                    Some(class_name)
                }
                _ => None,
            })
            .collect();
        assert_eq!(spellings.len(), 1, "{modifier:?}");
        spellings[0] == "C"
    });
    assert_eq!(retained_local_reads, [true, false, true, false]);

    let ast = parse("import './third'; class C { static f() { class C {} break; } } continue;");
    let mut first = None;
    let mut blocked = false;
    let error = lib_label_errors(&ast.stmts, &ast.exprs, &mut first, &mut blocked);
    assert_eq!(error, early_label_errors_in(&ast.stmts, &ast.exprs));
    assert_eq!(
        error.as_deref(),
        Some("`break` must be inside a loop or switch (ES 14.9.1)")
    );
    let Stmt::ClassDecl { decl_id, .. } = &ast.stmts[1] else {
        unreachable!()
    };
    assert_eq!(first, Some(*decl_id));
    assert!(blocked);
}

#[test]
fn b1_class_route_mixed() {
    let fixture = Fixture::new("mixed");
    let a = "class A {
        static f() {
            console.log(this);
            class A { static g() { return this } }
            console.log(A);
            new A();
        }
        static h() { console.log(A); new A(); }
    } A.f();";
    let b = "class B {
        static f() { class B {} console.log(this); }
        static h() { console.log(B); new B(); }
    } B.f();";
    for lib in [format!("{a}{b}"), format!("{b}{a}")] {
        let ast = fixture.resolve("import './lib'; class A {} class B {}", &lib);
        let (outer_a, methods_a) = renamed_methods(&ast, 'A');
        let (outer_b, methods_b) = renamed_methods(&ast, 'B');
        let [
            ..,
            Stmt::Expr(outer_this),
            Stmt::ClassDecl { static_methods, .. },
            Stmt::Expr(local_read),
            Stmt::Expr(local_new),
        ] = methods_a[0].body.as_slice()
        else {
            panic!("unexpected outer method body: {:?}", methods_a[0].body);
        };
        let [.., Stmt::Return(Some(local_this))] = static_methods[0].body.as_slice() else {
            unreachable!()
        };
        assert_eq!(ast.static_this_sites[local_this], "A");
        assert_eq!(
            ast.static_this_sites[&call_argument(&ast, *outer_this)],
            outer_a
        );
        assert!(
            matches!(ast.get_expr(call_argument(&ast, *local_read)), Expr::Ident(name) if name == "A")
        );
        assert!(
            matches!(ast.get_expr(*local_new), Expr::New { class_name, .. } if class_name == "A")
        );

        let [.., Stmt::ClassDecl { .. }, Stmt::Expr(outer_this)] = methods_b[0].body.as_slice()
        else {
            unreachable!()
        };
        assert_eq!(
            ast.static_this_sites[&call_argument(&ast, *outer_this)],
            outer_b
        );
        for (method, outer) in [(&methods_a[1], outer_a), (&methods_b[1], outer_b)] {
            let [.., Stmt::Expr(read), Stmt::Expr(new)] = method.body.as_slice() else {
                unreachable!()
            };
            assert!(
                matches!(ast.get_expr(call_argument(&ast, *read)), Expr::Ident(name) if name == outer)
            );
            assert!(
                matches!(ast.get_expr(*new), Expr::New { class_name, .. } if class_name == outer)
            );
        }
    }
}

fn renamed_methods(ast: &Ast, original: char) -> (&str, &[crate::ast::ClassMethod]) {
    ast.stmts
        .iter()
        .find_map(|stmt| match stmt {
            Stmt::ClassDecl {
                name,
                static_methods,
                ..
            } if name.starts_with("__m") && name.ends_with(original) => {
                Some((name.as_str(), static_methods.as_slice()))
            }
            _ => None,
        })
        .unwrap()
}

fn call_argument(ast: &Ast, expr: ExprId) -> ExprId {
    let Expr::Call { args, .. } = ast.get_expr(expr) else {
        panic!("expected a call at {expr:?}");
    };
    let [arg] = args.as_slice() else {
        panic!("expected one argument at {expr:?}");
    };
    *arg
}

fn original_name(spelling: &str) -> &str {
    spelling
        .strip_prefix("__m")
        .and_then(|rest| rest.split_once('_'))
        .map_or(spelling, |(_, original)| original)
}
