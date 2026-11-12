use crate::ast::{Expr, ExprId};
use crate::check::Type;

/// The checked type of every `<ident>.<field>` read of `src`.
fn read(src: &str, ident: &str, field: &str) -> Type {
    let tokens = crate::lexer::tokenize(src).expect("tokenize");
    let mut ast = crate::parser::parse(src, &tokens).expect("parse");
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    let (_, types) = crate::check::check_with_types(&ast).expect("check");
    let mut ts = (ast.exprs.iter().enumerate()).filter_map(|(i, e)| match e {
        Expr::Member { obj, name } if name == field => match ast.get_expr(*obj) {
            Expr::Ident(n) if n == ident => types.get(&ExprId(i as u32)),
            _ => None,
        },
        _ => None,
    });
    let t = ts
        .next()
        .unwrap_or_else(|| panic!("no read of {ident}.{field}"));
    assert!(ts.all(|u| u == t), "{src}");
    t.clone()
}

#[test]
fn an_any_value_into_a_string_or_boolean_slot_retypes_its_reads() {
    let src = "type Name = string;\n\
               class C { n: Name; f: boolean; constructor(v: any) { this.n = v; this.f = v; } }\n\
               const c = new C(5);\nconsole.log(c.n, c.f);\n";
    assert_eq!(read(src, "c", "n"), Type::Any);
    assert_eq!(read(src, "c", "f"), Type::Any);
    let src = "class M { mode: \"r\" | \"w\"; t: true; constructor(v: any) { this.mode = v; this.t = v; } }\n\
               const m = new M(5);\nconsole.log(m.mode, m.t);\n";
    assert_eq!(read(src, "m", "mode"), Type::Any);
    assert_eq!(read(src, "m", "t"), Type::Any);
}

#[test]
fn a_value_the_slot_holds_keeps_the_reads_typed() {
    let src = "class R { method: string; ok: boolean;\n\
               constructor(m: \"GET\" | \"POST\", v: any) { this.method = m; this.method = v + \"!\"; this.ok = !v; } }\n\
               const r = new R(\"GET\", 1);\nconsole.log(r.method, r.ok);\n";
    assert_eq!(read(src, "r", "method"), Type::String);
    assert_eq!(read(src, "r", "ok"), Type::Boolean);
}

/// A typed store keys its field by the class (`Hit::Field`): another
/// class's field of the same name keeps its typed reads.
#[test]
fn a_store_into_one_class_leaves_another_class_field_typed() {
    let src = "class A { name: string; constructor(v: any) { this.name = v; } }\n\
               class B { name: string; constructor(v: string) { this.name = v; } }\n\
               const a = new A(1);\nconst b = new B(\"b\");\nconsole.log(a.name, b.name);\n";
    assert_eq!(read(src, "a", "name"), Type::Any);
    assert_eq!(read(src, "b", "name"), Type::String);
}

/// A `Box<any>` view may hold a `Box<number>` instance: a store of a
/// non-number through the view lands in that instance's sidecar, which
/// the instance's typed reads test for.
#[test]
fn a_store_through_a_generic_any_view_retypes_the_number_reads() {
    let src = "class Box<T> { v: T; constructor(v: T) { this.v = v; } }\n\
               const n = new Box<number>(1);\nconst y: Box<any> = n;\n\
               y.v = JSON.parse(\"\\\"s\\\"\");\nconsole.log(n.v);\n";
    assert_eq!(read(src, "n", "v"), Type::Any);
}
