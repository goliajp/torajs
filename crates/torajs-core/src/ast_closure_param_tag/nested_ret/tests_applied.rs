//! What `f()()` hands out, read where it lands, and the name a call is
//! keyed by: a slot found by name answers only for the top-level
//! function the name reaches.

use super::tests::{CLS, HEAD, MIX, inner_cls, param_ann, pass_output, ret_ann};
use super::*;

const USE: &str = "function use(p: (x: number) => number) { return p(1); }\n";

#[test]
fn mixed_closures_whose_innermost_function_escapes_answer_cells() {
    // what `mix(b)()` hands out lands where a cell is read as one: a
    // const re-reprs to it, a callback dispatches on its repr, an
    // assigned binding takes it, a parameter is marked, and so is one
    // an unannotated const hands it on to
    for (tail, marks_use) in [
        (
            "const h: (x: number) => number = mix(false)();\nh(1);\n",
            false,
        ),
        ("console.log([1].map(mix(false)()));\n", false),
        (
            "let h: (x: number) => number = inc;\nh = mix(false)();\nh(1);\n",
            false,
        ),
        ("use(mix(true)());\n", true),
        ("const h = mix(false)();\nuse(h);\n", true),
    ] {
        let ast = pass_output(&format!("{HEAD}{MIX}{USE}{tail}"));
        assert_eq!(ret_ann(&ast, "mix"), CLS, "{tail}");
        assert_eq!(
            param_ann(&ast, "use").starts_with("__cls("),
            marks_use,
            "{tail}"
        );
    }
}

const MK: &str = "function inc(x: number): number { return x + 1; }\n\
                  function mk(): () => (x: number) => number { let k = 3; return () => (x) => x + k; }\n";

/// The annotation of the binding `c`.
fn let_ann(ast: &Ast, c: &str) -> String {
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { name, type_ann, .. } = s
            && name == c
        {
            return type_ann.clone().expect("annotated binding");
        }
        push_child_stmts(s, &mut stack);
    }
    panic!("no binding {c}")
}

#[test]
fn a_local_of_the_name_takes_nothing_from_the_function() {
    let run = "function run(): number {\n\
               const mk = (): (() => (x: number) => number) => () => inc;\n\
               const h: () => (x: number) => number = mk();\n\
               return h()(1);\n}\n\
               console.log(run(), mk()()(2));\n";
    let ast = pass_output(&format!("{MK}{run}"));
    assert!(inner_cls(&ret_ann(&ast, "mk")));
    assert!(!inner_cls(&let_ann(&ast, "h")));
}

#[test]
fn a_parameter_of_the_name_keys_no_call() {
    let g = "function g(mk: () => () => (x: number) => number) { return use(mk()()); }\n\
             console.log(g(() => () => inc));\n";
    let ast = pass_output(&format!("{MK}{USE}{g}"));
    assert!(param_ann(&ast, "use").starts_with("__fn("));
}

#[test]
fn a_rebound_function_keys_no_call() {
    // every closure `mk` returns answers a cell on its own, so `mk()()`
    // is keyed; `mk = other` may hand it a bare pointer instead
    let mk = "function mk(): () => (x: number) => number { return () => f; }\n\
              function other(): () => (x: number) => number { return () => inc; }\n";
    for (rebind, marks_use) in [("", true), ("mk = other;\n", false)] {
        let tail = format!("{rebind}use(mk()());\n");
        let ast = pass_output(&format!("{HEAD}{USE}{mk}{tail}"));
        let ann = param_ann(&ast, "use");
        assert_eq!(ann.starts_with("__cls("), marks_use, "{rebind}: {ann}");
    }
}

#[test]
fn a_parameter_a_choice_joins_with_the_cell_is_marked() {
    for (body, marks) in [
        ("const q = p ?? mix(false)(); return q(1);", true),
        ("return (c ? p : mix(false)())(1);", true),
        ("return (p || mix(true)())(1);", true),
        ("const q = p && mix(true)(); return q ? q(1) : 0;", true),
        ("return (c ? p : inc)(1);", false),
        ("const q = p && inc; return q ? q(1) : 0;", false),
    ] {
        let g = format!(
            "function g(p: ((x: number) => number) | null, c: boolean): number {{ {body} }}\n\
             console.log(g(null, true), g(inc, false));\n"
        );
        let ast = pass_output(&format!("{HEAD}{MIX}{g}"));
        let ann = param_ann(&ast, "g");
        assert_eq!(ann.contains("__cls("), marks, "{body}: {ann}");
    }
}
