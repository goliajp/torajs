use super::{Built, LitSite, as_named, assert_pinned, pins};
use crate::ast::{Ast, Expr, ExprId};
use std::collections::BTreeSet;

#[test]
fn the_seven_checked_positions_read_the_table() {
    // the positions whose comparison the checker scopes, one per call
    // of `literal_scope` (an assignment to a binding at two of them)
    let pinned = [
        LitSite::LetAnnotated,
        LitSite::Return,
        LitSite::AssignIdent,
        LitSite::AssignField,
        LitSite::CallArg,
    ];
    assert!(pinned.into_iter().all(pins));
    assert!(!pins(LitSite::ArrayPushArg));
    assert!(!pins(LitSite::OptCallArg));
    assert!(!pins(LitSite::RestCalleeArg));
    assert!(pins(LitSite::AsCast { named: true }));
    assert!(!pins(LitSite::AsCast { named: false }));
}

#[test]
fn a_push_or_unshift_argument_is_no_call_argument() {
    let src = "const xs: number[] = [];\nxs.push(1);\nxs.unshift(2);\nMath.max(3);\nconst f: ((n: number) => number) | undefined = undefined;\nf?.(4);\n";
    let tokens = crate::lexer::tokenize(src).unwrap();
    let ast = crate::parser::parse(src, &tokens).unwrap();
    let sites: Vec<LitSite> = (0..ast.exprs.len() as u32)
        .map(ExprId)
        .filter_map(|e| match ast.get_expr(e) {
            Expr::Call { callee, .. } | Expr::OptCall { callee, .. } => {
                Some(super::call_site(&ast, e, *callee, None))
            }
            _ => None,
        })
        .collect();
    let want = [
        LitSite::ArrayPushArg,
        LitSite::ArrayPushArg,
        LitSite::CallArg,
        LitSite::OptCallArg,
    ];
    assert_eq!(sites, want);
}

#[test]
fn a_rest_tail_callee_takes_its_arguments_boxed() {
    use crate::check::{Nullish, Type};
    let src = "f(1);\n";
    let tokens = crate::lexer::tokenize(src).unwrap();
    let ast = crate::parser::parse(src, &tokens).unwrap();
    let (call, callee) = (0..ast.exprs.len() as u32)
        .map(ExprId)
        .find_map(|e| match ast.get_expr(e) {
            Expr::Call { callee, .. } => Some((e, *callee)),
            _ => None,
        })
        .unwrap();
    let site = |t: &Type| super::call_site(&ast, call, callee, Some(t));
    let rest = Type::Function(
        vec![Type::Number, Type::Rest(Box::new(Type::Number))],
        Box::new(Type::Number),
    );
    assert_eq!(site(&rest), LitSite::RestCalleeArg);
    let maybe = Type::Nullable(Box::new(rest), Nullish::Undefined);
    assert_eq!(site(&maybe), LitSite::RestCalleeArg);
    let fixed = Type::Function(vec![Type::Number], Box::new(Type::Number));
    assert_eq!(site(&fixed), LitSite::CallArg);
}

#[test]
fn a_field_fits_its_slot_as_the_lowering_stores_it() {
    use super::field_pins;
    use crate::check::{Nullish, Type};
    let obj = Type::Struct(vec![(crate::ast::PropKey::from("k"), Type::Number)].into());
    let fun = Type::Function(vec![], Box::new(Type::Number));
    // into an `any` slot: boxed scalars, null literals, heap objects
    for v in [
        Type::Number,
        Type::Boolean,
        Type::Null,
        Type::Undefined,
        Type::BigInt,
    ] {
        assert!(field_pins(&Type::Any, &v), "{v:?}");
    }
    assert!(field_pins(&Type::Any, &obj));
    assert!(field_pins(&Type::Any, &Type::Array(Box::new(Type::Number))));
    // a closure and a string view stay unboxed
    assert!(!field_pins(&Type::Any, &fun));
    assert!(!field_pins(&Type::Any, &Type::String));
    // out of an `any` value: unboxed into a scalar, string or bigint
    for s in [Type::Number, Type::Boolean, Type::String, Type::BigInt] {
        assert!(field_pins(&s, &Type::Any), "{s:?}");
    }
    assert!(!field_pins(&fun, &Type::Any));
    assert!(!field_pins(&obj, &Type::Any));
    let maybe = Type::Nullable(Box::new(Type::Number), Nullish::Undefined);
    assert!(!field_pins(&maybe, &Type::Any));
    // a pair with no `any` side crosses nothing
    assert!(field_pins(&fun, &fun));
}

#[test]
fn only_a_types_name_is_a_named_cast_target() {
    assert!(as_named("P"));
    assert!(as_named(" Box_2 "));
    assert!(!as_named("{ b: number }"));
    assert!(!as_named("P[]"));
    assert!(!as_named("Box<number>"));
    assert!(!as_named(""));
}

fn literal_ast() -> (Ast, ExprId) {
    let src = "const o = { p: 1 };\n";
    let tokens = crate::lexer::tokenize(src).unwrap();
    let ast = crate::parser::parse(src, &tokens).unwrap();
    let lit = (0..ast.exprs.len() as u32)
        .map(ExprId)
        .find(|&e| matches!(ast.get_expr(e), Expr::ObjectLit { .. }))
        .unwrap();
    (ast, lit)
}

fn built(lowered: &[ExprId], pinned: &[ExprId]) -> Built {
    Built {
        unpinned: (lowered.iter().copied())
            .filter(|e| !pinned.contains(e))
            .collect(),
    }
}

#[test]
fn every_exempt_literal_built_pinned_passes() {
    let (mut ast, lit) = literal_ast();
    ast.lit_pins.insert(lit);
    assert_pinned(&ast, &built(&[lit], &[lit]));
    // a literal no lowered body builds makes no cell
    assert_pinned(&ast, &built(&[], &[]));
    // nor does a literal the checker took as a cell of its own layout
    assert_pinned(&literal_ast().0, &built(&[lit], &[]));
}

#[test]
#[should_panic(expected = "layout-pin-assert:")]
fn an_exempt_literal_the_lowering_left_unpinned_panics() {
    let (mut ast, lit) = literal_ast();
    ast.lit_pins.insert(lit);
    assert_pinned(&ast, &built(&[lit], &[]));
}

#[test]
fn the_lowering_records_what_it_built() {
    let (a, b) = (ExprId(1), ExprId(2));
    super::BUILT.with(|c| *c.borrow_mut() = Built::default());
    super::built(a, true);
    super::built(b, false);
    super::BUILT.with(|c| assert_eq!(c.borrow().unpinned, BTreeSet::from([b])));
}

#[test]
#[should_panic(expected = "layout-pin-assert:")]
fn one_unpinned_build_of_a_literal_lowered_twice_panics() {
    let (mut ast, lit) = literal_ast();
    ast.lit_pins.insert(lit);
    super::BUILT.with(|c| *c.borrow_mut() = Built::default());
    super::built(lit, true);
    super::built(lit, false);
    super::BUILT.with(|c| assert_pinned(&ast, &c.borrow()));
}
