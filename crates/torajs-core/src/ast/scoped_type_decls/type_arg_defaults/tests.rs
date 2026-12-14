use crate::ast::{Ast, Expr, ExprId, Stmt, TypeParamDecl};

fn parsed(src: &str) -> Ast {
    let toks = crate::lexer::tokenize(src).expect("lex");
    crate::parser::parse(src, &toks).expect("parse")
}

fn resolved(src: &str) -> Ast {
    let mut ast = parsed(src);
    crate::ast::resolve_type_decls(&mut ast).expect("type decls");
    ast
}

/// The annotation of the top-level `let` / `const` named `name`.
fn let_ann(ast: &Ast, name: &str) -> Option<String> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::LetDecl {
            name: n, type_ann, ..
        } if n == name => type_ann.clone(),
        _ => None,
    })
}

/// The recorded list of the top-level declaration `name`.
fn decl_params<'a>(ast: &'a Ast, name: &str) -> &'a [TypeParamDecl] {
    let class_id = ast.stmts.iter().find_map(|s| match s {
        Stmt::ClassDecl {
            name: n, decl_id, ..
        } if n == name => Some(*decl_id),
        _ => None,
    });
    match class_id {
        Some(id) => &ast.decl_type_params.classes[&id],
        None => ast.decl_type_params.types[name]
            .as_deref()
            .expect("one declaration"),
    }
}

#[test]
fn every_declaration_form_records_its_list() {
    let ast = resolved(
        "type A<const T extends readonly unknown[] = []> = T;\n\
         interface B<in out T, U extends object = {}> { t: T; u: U }\n\
         class C<out T extends string = \"x\"> { v!: T }",
    );
    let a = decl_params(&ast, "A");
    assert!(a[0].is_const && a[0].constraint.is_some() && a[0].default.is_some());
    let b = decl_params(&ast, "B");
    assert!(b[0].is_in && b[0].is_out && b[0].default.is_none());
    assert_eq!(b[1].default.as_deref(), Some("__inlobj()"));
    let c = decl_params(&ast, "C");
    assert!(c[0].is_out && !c[0].is_in);
    assert_eq!(c[0].default.as_deref(), Some("string"));
}

#[test]
fn an_omitted_argument_takes_its_default() {
    let ast = resolved(
        "type Box<T = number> = { v: T };\n\
         type Pair<K, V = K[]> = { k: K; v: V };\n\
         const a: Box = { v: 1 };\n\
         const b: Box<string> = { v: \"\" };\n\
         const c: Pair<string> = { k: \"\", v: [] };\n\
         const d: Box[] = [];\n\
         const e: Box<Box> = { v: { v: 1 } };",
    );
    assert_eq!(let_ann(&ast, "a").as_deref(), Some("Box<number>"));
    assert_eq!(let_ann(&ast, "b").as_deref(), Some("Box<string>"));
    assert_eq!(let_ann(&ast, "c").as_deref(), Some("Pair<string|string[]>"));
    assert_eq!(let_ann(&ast, "d").as_deref(), Some("Box<number>[]"));
    assert_eq!(let_ann(&ast, "e").as_deref(), Some("Box<Box<number>>"));
}

#[test]
fn a_parameter_without_a_default_leaves_the_reference_alone() {
    let ast = resolved(
        "type Pair<K, V = K> = { k: K; v: V };\n\
         let p: Pair;",
    );
    assert_eq!(let_ann(&ast, "p").as_deref(), Some("Pair"));
}

#[test]
fn heritage_and_new_take_the_defaults() {
    let ast = resolved(
        "class C<T = number, U = T[]> { t!: T; u!: U }\n\
         class D extends C {}\n\
         class E extends C<string> {}\n\
         const c = new C<boolean>();\n\
         const d = new C();\n\
         class P<T = string> { constructor(public t: T) {} }\n\
         const p = new P(1);",
    );
    assert_eq!(
        ast.class_parent_type_args.get("D"),
        Some(&vec!["number".to_string(), "number[]".to_string()])
    );
    assert_eq!(
        ast.class_parent_type_args.get("E"),
        Some(&vec!["string".to_string(), "string[]".to_string()])
    );
    assert_eq!(
        new_args(&ast),
        vec![
            new("C", &["boolean", "boolean[]"], &[]),
            new("C", &[], &["number", "T[]"]),
            new("P", &[], &["string"]),
        ]
    );
}

#[test]
fn two_declarations_of_a_name_record_neither() {
    let ast = resolved(
        "function f() { type Box<T = string> = { v: T }; const x: Box = { v: \"\" }; }\n\
         function g() { type Box<T = number> = { v: T }; const y: Box = { v: 1 }; }",
    );
    assert!(ast.decl_type_params.types.values().all(Option::is_none));
}

/// A `new` of a class with the type arguments written and the defaults
/// recorded for the inference.
type New = (String, Vec<String>, Vec<String>);

fn new(class: &str, written: &[&str], defaults: &[&str]) -> New {
    let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    (class.to_string(), strs(written), strs(defaults))
}

/// The `new` expressions of the program in arena order.
fn new_args(ast: &Ast) -> Vec<New> {
    (ast.exprs.iter().enumerate())
        .filter_map(|(i, e)| match e {
            Expr::New {
                class_name,
                type_args,
                ..
            } => {
                let recorded = ast.decl_type_params.news.get(&ExprId(i as u32));
                let recorded = recorded.filter(|n| n.written == 0);
                let defaults = (recorded.into_iter().flat_map(|n| &n.defaults))
                    .map(|d| d.clone().unwrap_or_default())
                    .collect();
                Some((class_name.clone(), type_args.clone(), defaults))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_declaration_in_a_body_shadows_an_outer_one() {
    // the body's own `Box` is not generic: its `new` and annotation do
    // not read the outer one's default, while the outer ones still do
    let ast = resolved(
        "class Box<T = number> { v!: T }\n\
         function f(): string { class Box { s = \"in\"; } const b: Box = new Box(); return b.s; }\n\
         const o: Box = new Box();\n\
         function g() { type Pair = { k: string }; const p: Pair = { k: \"\" }; }\n\
         type Pair<T = number> = { k: T };\n\
         const q: Pair = { k: 1 };",
    );
    assert_eq!(
        new_args(&ast),
        vec![new("Box", &[], &[]), new("Box", &[], &["number"])]
    );
    assert_eq!(let_ann(&ast, "o").as_deref(), Some("Box<number>"));
    assert_eq!(let_ann(&ast, "q").as_deref(), Some("Pair<number>"));
}

#[test]
fn two_classes_of_a_name_in_two_scopes_keep_a_list_each() {
    let ast = resolved(
        "function a() { class P<T = number> { v!: T } const x = new P(); }\n\
         function b() { class P<T = string> { v!: T } const y = new P(); }",
    );
    assert_eq!(
        new_args(&ast),
        vec![new("P", &[], &["number"]), new("P", &[], &["string"])]
    );
}

#[test]
fn a_renamed_class_keeps_its_list() {
    let mut ast = parsed("class Box<T = number> { v!: T }\nconst b = new Box();");
    for s in ast.stmts.iter_mut() {
        if let Stmt::ClassDecl { name, .. } = s {
            *name = "__m1_Box".to_string();
        }
    }
    for e in ast.exprs.iter_mut() {
        if let Expr::New { class_name, .. } = e {
            *class_name = "__m1_Box".to_string();
        }
    }
    crate::ast::resolve_type_decls(&mut ast).expect("type decls");
    assert_eq!(new_args(&ast), vec![new("__m1_Box", &[], &["number"])]);
}

#[test]
fn every_new_without_arguments_records_its_defaults() {
    // the inference reads the contextual type first, so no position
    // writes the defaults in
    let ast = resolved(
        "class S<T = number> { items: T[] = []; }\n\
         const a: S<string> = new S();\n\
         function mk(): S<string> { return new S(); }\n\
         const n = [new S()];\n\
         new S();",
    );
    let s = || new("S", &[], &["number"]);
    assert_eq!(new_args(&ast), vec![s(), s(), s(), s()]);
}

#[test]
fn a_default_reads_the_names_of_its_declaration_scope() {
    // the body's own `Inner` does not capture the outer one a default
    // names, and a default naming a nested type reads its hoisted name
    let ast = resolved(
        "type Inner = { n: number };\n\
         class Outer<T = Inner> { v!: T }\n\
         function f() { type Inner = { s: string }; const o: Outer = new Outer(); }\n\
         function g() { type K = { k: string }; class C<T = K> { v!: T } const c: C = new C(); }",
    );
    let in_body = |f: &str, name: &str| {
        let body = ast.stmts.iter().find_map(|s| match s {
            Stmt::FnDecl { name: n, body, .. } if n == f => Some(body),
            _ => None,
        });
        body.and_then(|b| {
            b.iter().find_map(|s| match s {
                Stmt::LetDecl {
                    name: n, type_ann, ..
                } if n == name => type_ann.clone(),
                _ => None,
            })
        })
    };
    assert_eq!(in_body("f", "o").as_deref(), Some("Outer<Inner>"));
    let c = in_body("g", "c").expect("c");
    // the nested class is spelled for its scope until the class hoist names it
    assert!(c.starts_with("C$$class") && c.contains("<K$$scope"), "{c}");
    let news = new_args(&ast);
    assert_eq!(news[0], new("Outer", &[], &["Inner"]));
    assert!(news[1].2[0].starts_with("K$$scope"), "{:?}", news[1]);
}

#[test]
fn two_subclasses_of_a_name_extend_their_own_parent() {
    let ast = resolved(
        "class P<T = number> { v!: T }\n\
         class Q<T = string> { v!: T }\n\
         function a() { class D extends P {} }\n\
         function b() { class D extends Q {} }",
    );
    let mut heritage: Vec<&Vec<String>> = ast.decl_type_params.heritage.values().collect();
    heritage.sort();
    let one = |t: &str| vec![t.to_string()];
    assert_eq!(heritage, vec![&one("number"), &one("string")]);
}

/// Each `new`'s record in arena order: the type parameters a
/// specialization may replace in its defaults, and how many type
/// arguments it wrote.
fn opens(ast: &Ast) -> Vec<(Vec<String>, usize)> {
    let mut v: Vec<_> = (ast.decl_type_params.news.iter())
        .map(|(e, n)| (e.0, n.open.clone(), n.written))
        .collect();
    v.sort();
    v.into_iter().map(|(_, o, w)| (o, w)).collect()
}

#[test]
fn a_default_names_the_type_parameters_of_its_own_scope_only() {
    // `T` in Pair's default is Pair's own and `Item` in Box's is the
    // top-level type, not g's parameter; `X` is the parameter of the
    // body around C, inside h as well, whose own `X` is spelled anew
    let ast = resolved(
        "type Item = { n: number };\n\
         class Pair<T, U = T> { a!: T; b!: U }\n\
         class Box<T = Item> { v!: T }\n\
         function mk<T>(n: number, tag: T) { return new Pair(n); }\n\
         function g<Item>() { new Box(); return new Pair<Item>(); }\n\
         function k<X>() { class C<T = X> { v!: T } new C(); function h<X>() { return new C(); } }",
    );
    let none = |w| (Vec::<String>::new(), w);
    let x = (vec!["X".to_string()], 0);
    assert_eq!(opens(&ast), vec![none(0), none(0), none(1), x.clone(), x]);
}

#[test]
fn a_specialization_replaces_only_what_the_new_sees_of_its_body() {
    let new = crate::ast::NewDefaults {
        params: vec!["A".into(), "B".into(), "C".into()],
        defaults: vec![None, Some("A[]".into()), Some("X|Item".into())],
        written: 1,
        open: vec!["X".into()],
    };
    let s: Vec<(String, String)> = [("A", "boolean"), ("Item", "string"), ("X", "number")]
        .map(|(a, b)| (a.to_string(), b.to_string()))
        .into();
    let args: Vec<String> = ["Item", "Item[]", "X|Item"].map(String::from).into();
    let want = ["string", "string[]", "number|Item"];
    assert_eq!(new.specialize_args(&args, &s), want);
    let spec = new.specialize(&s);
    assert_eq!(spec.defaults[1].as_deref(), Some("A[]"));
    assert_eq!(spec.defaults[2].as_deref(), Some("number|Item"));
    assert!(spec.open.is_empty());
}
