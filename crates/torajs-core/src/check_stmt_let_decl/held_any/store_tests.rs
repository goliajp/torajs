//! The checker and the lowering give a store the same hold, each over
//! its own spelling of the slot.

use std::collections::HashMap;

use super::store::{Hold, SsaSlot, held_repr, held_ty, hold_ann, store_hold};
use crate::ast::{Expr, ExprId, Stmt};
use crate::check::Type as T;
use crate::ssa::{ArrLayouts, FnSigs, Type};

const PRELUDE: &str = "function go(w: any, src: any[], m: Map<string, number>, c: boolean, ys: Map<string, number>[]): void {\n";

/// The holds of `const xs: <ann> = <init>` as the checker and the
/// lowering work them out, and the two slot types they give.
fn holds(ann: &str, init: &str) -> (Hold, Hold, T, Type, ArrLayouts) {
    let src = format!("{PRELUDE}  const xs: {ann} = {init};\n  console.log(xs);\n}}\n");
    let tokens = crate::lexer::tokenize(&src).expect("lex");
    let mut ast = crate::parser::parse(&src, &tokens).expect("parse");
    crate::ast::lift_arrow_fns(&mut ast);
    let (_, types) = crate::check::check_with_types(&ast).expect("check");
    let mut found: Option<(ExprId, String)> = None;
    crate::ast::walk_stmts(&ast.stmts, &mut |s| {
        if let Stmt::LetDecl {
            name,
            init,
            type_ann: Some(t),
            ..
        } = s
            && name == "xs"
        {
            found = Some((*init, t.clone()));
        }
    });
    // the parser's spelling of the annotation, which both sides read
    let (value, parsed) = found.expect("the binding");
    let ann = parsed.as_str();
    assert!(!matches!(ast.get_expr(value), Expr::Ident(_)));
    let slot =
        crate::check_type_ann::resolve_type_ann_decl(ann, &HashMap::new(), &[], &HashMap::new())
            .unwrap_or_else(|| panic!("{ann} resolves"));
    let mut layouts = ArrLayouts::default();
    let ssa = crate::ssa_lower_parse_type::parse_type(
        Some(ann),
        &HashMap::new(),
        &mut layouts,
        &mut FnSigs::default(),
        &HashMap::new(),
        &mut Vec::new(),
        &mut Default::default(),
    );
    let checker = store_hold(&&slot, value, &ast, &types);
    let lowering = store_hold(&SsaSlot(&ssa, &layouts), value, &ast, &types);
    (checker, lowering, slot, ssa, layouts)
}

fn agree(ann: &str, init: &str, want: Hold) {
    let (checker, lowering, slot, ssa, layouts) = holds(ann, init);
    // a lowering that already lays the elements out as `any` holds them
    let laid_any = shape(&ssa, &layouts) == "[Any]";
    let lowering = if laid_any && lowering == Hold::None {
        want
    } else {
        lowering
    };
    assert_eq!(
        (checker, lowering),
        (want, want),
        "`{ann}` = `{init}`: {slot:?} / {}",
        shape(&ssa, &layouts)
    );
}

#[test]
fn both_sides_hold_an_any_element_at_its_layer() {
    let map = "Map<string, number>";
    let nmap = "(Map<string, number> | undefined)";
    agree(&format!("{map}[]"), "[w]", Hold::Elems(1));
    agree(&format!("{nmap}[]"), "[w]", Hold::Elems(1));
    agree(&format!("{map}[] | null"), "[w]", Hold::Elems(1));
    agree(
        &format!("({map} | null)[] | null"),
        "[m, w]",
        Hold::Elems(1),
    );
    agree(&format!("[{map} | undefined]"), "[w]", Hold::Elems(1));
    agree(&format!("{nmap}[]"), "[...src]", Hold::Elems(1));
    agree(&format!("{nmap}[]"), "[...ys, w]", Hold::Elems(1));
    agree(&format!("{map}[][]"), "[[w]]", Hold::Elems(2));
    agree(&format!("{nmap}[][]"), "[[w]]", Hold::Elems(2));
    agree(&format!("{map}[][]"), "[[w], [m]]", Hold::Elems(2));
    agree(&format!("{map}[][]"), "[[w], ys]", Hold::Elems(2));
    agree(&format!("{map}[][]"), "[w]", Hold::Elems(1));
    agree(&format!("{map}[][]"), "[[w], w]", Hold::Elems(1));
    agree("(Date | null)[]", "(c, [w])", Hold::Elems(1));
    agree("(Date | null)[]", "[w] as (Date | null)[]", Hold::Elems(1));
    agree("(Promise<number> | undefined)[]", "[w]", Hold::Elems(1));
}

#[test]
fn both_sides_hold_a_conditional_the_checker_types_any_whole() {
    // the checker types these conditionals `any`, so the value is
    // unproven as a whole; a slot the lowering already lays out as `any`
    // elements has nothing more to hold
    let map = "Map<string, number>";
    agree("(Date | null)[]", "c ? [w] : [null]", Hold::Whole);
    agree(&format!("{map}[]"), "c ? [w] : ys", Hold::Whole);
    agree(&format!("{map}[]"), "c ? ys : [w]", Hold::Whole);
    agree(&format!("{map}[]"), "c ? (c ? [w] : ys) : [m]", Hold::Whole);
}

#[test]
fn both_sides_leave_a_proven_store_alone() {
    let map = "Map<string, number>";
    agree(&format!("{map}[]"), "[m]", Hold::None);
    agree(&format!("{map}[][]"), "[[m], ys]", Hold::None);
    agree("number[]", "[w]", Hold::None);
    agree("any[]", "[w]", Hold::None);
    agree(
        "(Promise<number> | undefined)[]",
        "[Promise.resolve(1)]",
        Hold::None,
    );
}

#[test]
fn the_held_types_keep_the_arrays_above_the_layer() {
    let (_, _, slot, ..) = holds("(Map<string, number> | null)[][] | null", "[[w]]");
    let any_arr = T::Array(Box::new(T::Any));
    let T::Nullable(_, kind) = &slot else {
        panic!("{slot:?}")
    };
    let want = T::Nullable(Box::new(T::Array(Box::new(any_arr.clone()))), *kind);
    assert_eq!(held_ty(&slot, 2), want);
    let T::Nullable(outer, _) = &slot else {
        unreachable!()
    };
    let T::Array(row) = &**outer else {
        panic!("{outer:?}")
    };
    assert_eq!(
        held_ty(&slot, 1),
        T::Nullable(Box::new(any_arr.clone()), *kind)
    );
    assert_eq!(held_ty(row, 1), any_arr);
    let (.., ssa, mut layouts) = holds("Map<string, number>[][]", "[[w]]");
    assert_eq!(shape(&ssa, &layouts), "[[Map]]");
    let two = held_repr(&ssa, 2, &mut layouts);
    assert_eq!(shape(&two, &layouts), "[[Any]]");
    let one = held_repr(&ssa, 1, &mut layouts);
    assert_eq!(shape(&one, &layouts), "[Any]");
}

/// A lowering slot spelled with its arrays resolved.
fn shape(t: &Type, layouts: &ArrLayouts) -> String {
    match t {
        Type::Arr(id) => format!("[{}]", shape(&layouts[id.0 as usize], layouts)),
        t => format!("{t:?}"),
    }
}

fn check_src(src: &str) -> Result<(), String> {
    let tokens = crate::lexer::tokenize(src).map_err(|e| format!("lex: {e}"))?;
    let mut ast = crate::parser::parse(src, &tokens).map_err(|e| format!("parse: {e}"))?;
    crate::ast::lift_arrow_fns(&mut ast);
    crate::check::check(&ast).map(|_| ())
}

#[test]
fn a_held_binding_keeps_its_declared_type_for_the_typescript_rules() {
    let read = |ann: &str, read: &str| {
        format!(
            "function go(w: any): void {{\n  const xs: {ann} = [w];\n  console.log({read});\n}}\ngo(5);\n"
        )
    };
    for ann in [
        "Map<string, number>[]",
        "(Map<string, number> | undefined)[]",
        "Map<string, number>[] | null",
    ] {
        let plain = (!ann.ends_with("null")).then_some("xs[0]");
        for elem in ["xs![0]"].into_iter().chain(plain) {
            let err = check_src(&read(ann, &format!("{elem}.nope")))
                .expect_err(&format!("{ann}: {elem}.nope reads a missing member"));
            assert!(err.contains("no member `.nope`"), "{ann}: {err}");
        }
    }
    let size = read("Map<string, number>[]", "xs[0].size");
    assert!(check_src(&size).is_ok(), "{:?}", check_src(&size));
    let rows = "function go(w: any, m: Map<string, number>): void {\n  const xs: Map<string, number>[][] = [[w], [m]];\n  xs.forEach((row: Map<string, number>[]) => console.log(row.length));\n}\n";
    assert!(check_src(rows).is_ok(), "{:?}", check_src(rows));
    let nested = "function go(w: any): void {\n  const xs: Map<string, number>[][] = [[w]];\n  console.log(xs[0][0].nope);\n}\ngo(5);\n";
    let err = check_src(nested).expect_err("a nested read of a missing member");
    assert!(err.contains("no member `.nope`"), "{err}");
}

#[test]
fn a_held_return_is_spelled_so_it_reads_back_as_the_held_type() {
    for ann in [
        "Map<string, number>[]",
        "Map<string, number>[] | null",
        "Map<string, number>[] | undefined",
        "(Map<string, number> | null)[][] | undefined",
    ] {
        let (.., slot, _, _) = holds(ann, "[w]");
        let spelled = hold_ann(&slot, Hold::Elems(2)).expect("an annotation");
        let back = crate::check_type_ann::resolve_type_ann_decl(
            &spelled,
            &HashMap::new(),
            &[],
            &HashMap::new(),
        );
        assert_eq!(back, Some(held_ty(&slot, 1)), "{ann} -> {spelled}");
    }
    let (.., slot, _, _) = holds("Map<string, number>[]", "[w]");
    assert_eq!(hold_ann(&slot, Hold::Whole).as_deref(), Some("any"));
    assert_eq!(hold_ann(&slot, Hold::None), None);
}
