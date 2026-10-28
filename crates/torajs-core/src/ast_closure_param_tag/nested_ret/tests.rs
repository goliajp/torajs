use super::*;

#[test]
fn inner_return_takes_the_closure_repr() {
    assert_eq!(
        align_ret(
            "__cls()->(__fn(number)->(number))",
            "__cls(number)->(number)"
        ),
        "__cls()->(__cls(number)->(number))"
    );
}

#[test]
fn a_bare_inner_return_keeps_its_spelling() {
    let a = "__cls()->(__fn(number)->(number))";
    assert_eq!(align_ret(a, "__fn(number)->(number)"), a);
}

#[test]
fn nullable_and_nested_levels_align() {
    assert_eq!(
        align_ret(
            "__fn()->(__fn()->(__nullable(__fn(number)->(unknown))))",
            "__cls()->(__nullable(__cls(number)->(number)))"
        ),
        "__fn()->(__cls()->(__nullable(__cls(number)->(unknown))))"
    );
}

#[test]
fn a_non_fn_return_is_left_alone() {
    assert_eq!(
        align_ret("__cls()->(number)", "number"),
        "__cls()->(number)"
    );
    assert!(split("__mth()->(number)").is_none());
    assert_eq!(depth("__cls()->(__fn(number)->(number))"), 2);
}

pub(super) fn pass_output(src: &str) -> Ast {
    let toks = crate::lexer::tokenize(src).expect("lex");
    let mut ast = crate::parser::parse(src, &toks).expect("parse");
    crate::ast::lift_arrow_fns(&mut ast);
    super::super::tag_closure_arg_params(&mut ast);
    ast
}

fn decl<'a>(ast: &'a Ast, f: &str) -> &'a Stmt {
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl { name, .. } = s
            && name == f
        {
            return s;
        }
        push_child_stmts(s, &mut stack);
    }
    panic!("no decl {f}")
}

pub(super) fn ret_ann(ast: &Ast, f: &str) -> String {
    match decl(ast, f) {
        Stmt::FnDecl { return_type, .. } => return_type.clone().expect("annotated decl"),
        _ => unreachable!(),
    }
}

pub(super) fn param_ann(ast: &Ast, f: &str) -> String {
    match decl(ast, f) {
        Stmt::FnDecl { params, .. } => params[0].type_ann.clone().expect("param ann"),
        _ => unreachable!(),
    }
}

pub(super) const HEAD: &str = "const f: (x: number) => number = (x) => x + 1;\n\
                    function inc(x: number): number { return x + 10; }\n";
const BARE: &str = "__cls()->(__fn(number)->(number))";
pub(super) const CLS: &str = "__cls()->(__cls(number)->(number))";

#[test]
fn a_returned_literal_relaying_a_closure_retags_the_inner_return() {
    let ast = pass_output(&format!(
        "{HEAD}function mk(): () => (x: number) => number {{ return () => f; }}\nconsole.log(mk()()(1));\n"
    ));
    assert_eq!(ret_ann(&ast, "mk"), CLS);
}

#[test]
fn a_returned_literal_handing_back_a_declared_fn_keeps_the_bare_lane() {
    let ast = pass_output(&format!(
        "{HEAD}function mk(): () => (x: number) => number {{ return () => inc; }}\nconsole.log(mk()()(1));\n"
    ));
    assert_eq!(ret_ann(&ast, "mk"), BARE);
}

#[test]
fn a_parameter_read_as_a_value_keeps_its_spelling() {
    let src = format!(
        "{HEAD}function app(p: () => (x: number) => number): number {{ return p()(1); }}\n"
    );
    let direct = pass_output(&format!("{src}app(() => f);\n"));
    let aliased = pass_output(&format!("{src}const a = app;\napp(() => f);\n"));
    assert_eq!(param_ann(&direct, "app"), CLS);
    assert_eq!(param_ann(&aliased, "app"), BARE);
}

#[test]
fn a_rebound_parameter_keeps_its_spelling() {
    let ast = pass_output(&format!(
        "{HEAD}function g(): (x: number) => number {{ return inc; }}\n\
         function app(p: () => (x: number) => number, b: boolean): number {{ if (b) p = g; return p()(1); }}\n\
         app(() => f, true);\n"
    ));
    assert_eq!(param_ann(&ast, "app"), BARE);
}

#[test]
fn a_return_naming_a_parameter_or_a_block_const_is_no_slot() {
    // `return c` reads the parameter, not the block's own `c`
    let shadowed = pass_output(&format!(
        "{HEAD}let t = false;\n\
         function mk(c: () => (x: number) => number): () => (x: number) => number {{ if (t) {{ const c = () => f; c(); }} return c; }}\n\
         console.log(mk(() => inc)()(1));\n"
    ));
    assert_eq!(ret_ann(&shadowed, "mk"), BARE);
    // the loop variable is not the block's const either
    let looped = pass_output(&format!(
        "{HEAD}function pick(fs: (() => (x: number) => number)[]): () => (x: number) => number {{\n\
         for (const c of fs) return c;\n\
         {{ const c = () => f; return c; }}\n}}\n\
         console.log(pick([() => inc])()(1));\n"
    ));
    assert_eq!(ret_ann(&looped, "pick"), BARE);
}

#[test]
fn a_top_level_const_read_only_by_returns_fills_the_slot() {
    let ast = pass_output(&format!(
        "{HEAD}function via(): () => (x: number) => number {{ const c = () => f; return c; }}\n\
         console.log(via()()(1));\n"
    ));
    assert_eq!(ret_ann(&ast, "via"), CLS);
}

pub(super) const MIX: &str = "function mix(b: boolean): () => (x: number) => number {\n\
                   if (b) return () => f;\n  return () => inc;\n}\n";

#[test]
fn mixed_closures_answer_together_where_every_read_calls_through() {
    let ast = pass_output(&format!(
        "{HEAD}{MIX}console.log(mix(true)()(1), mix(false)()(1));\n"
    ));
    assert_eq!(ret_ann(&ast, "mix"), CLS);
}

#[test]
fn mixed_closures_whose_value_escapes_keep_their_reprs() {
    let tail = "const g: () => (x: number) => number = mix(false);\nconsole.log(g()(1));\n";
    let ast = pass_output(&format!("{HEAD}{MIX}{tail}"));
    assert_eq!(ret_ann(&ast, "mix"), BARE);
}

#[test]
fn mixed_closures_keep_their_reprs_wherever_the_value_goes() {
    for tail in [
        "const m = new Map();\nm.set(\"a\", mix(false));\nconsole.log(m.get(\"a\")()(1));\n",
        "const o = { h: mix(false) };\nconsole.log(o.h()(1));\n",
        "console.log([...[mix(false)]][0]()(1));\n",
        "async function a() { return mix(false); }\na().then((g) => console.log(g()(1)));\n",
    ] {
        let ast = pass_output(&format!("{HEAD}{MIX}{tail}"));
        assert_eq!(ret_ann(&ast, "mix"), BARE, "{tail}");
    }
}

/// The lifted function a `const` arrow initializes.
fn lifted_of(ast: &Ast, c: &str) -> String {
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { name, init, .. } = s
            && name == c
            && let Some(l) = lifted_name(ast, *init)
        {
            return l;
        }
        push_child_stmts(s, &mut stack);
    }
    panic!("no const arrow {c}")
}

const MIX_ARROW: &str = "const mixA = (b: boolean): (() => (x: number) => number) => {\n\
                         if (b) return () => f;\n  return () => inc;\n};\n";

/// The closure repr a return spelling gives the function it hands back.
pub(super) fn inner_cls(ann: &str) -> bool {
    split(ann).is_some_and(|(_, _, _, r)| split(r).is_some_and(|(_, m, _, _)| m == "__cls"))
}

#[test]
fn a_const_arrow_answers_together_only_where_its_const_calls_through() {
    let called = pass_output(&format!(
        "{HEAD}{MIX_ARROW}console.log(mixA(true)()(1), mixA(false)()(1));\n"
    ));
    let a = ret_ann(&called, &lifted_of(&called, "mixA"));
    assert!(inner_cls(&a), "{a}");
    let escaped = pass_output(&format!(
        "{HEAD}{MIX_ARROW}const g: () => (x: number) => number = mixA(false);\nconsole.log(g()(1));\n"
    ));
    let a = ret_ann(&escaped, &lifted_of(&escaped, "mixA"));
    assert!(!inner_cls(&a), "{a}");
}

#[test]
fn a_returned_arrow_never_bound_keeps_its_reprs() {
    // the arrow is handed on, not bound to a name: where its results
    // land is not followed here
    let ast = pass_output(&format!(
        "{HEAD}function relay(): (b: boolean) => () => (x: number) => number {{\n\
         return (b: boolean): (() => (x: number) => number) => {{ if (b) return () => f; return () => inc; }};\n}}\n\
         const g: () => (x: number) => number = relay()(false);\nconsole.log(g()(1));\n"
    ));
    let lifted = match decl(&ast, "relay") {
        Stmt::FnDecl { body, .. } => body
            .iter()
            .find_map(|s| match s {
                Stmt::Return(Some(e)) => lifted_name(&ast, *e),
                _ => None,
            })
            .expect("returned arrow"),
        _ => unreachable!(),
    };
    let a = ret_ann(&ast, &lifted);
    assert!(!inner_cls(&a), "{a}");
}

fn class_pass_output(src: &str) -> Ast {
    let toks = crate::lexer::tokenize(src).expect("lex");
    let mut ast = crate::parser::parse(src, &toks).expect("parse");
    crate::ast::desugar_classes(&mut ast);
    crate::ast::lift_arrow_fns(&mut ast);
    super::super::tag_closure_arg_params(&mut ast);
    ast
}

const K_MIX: &str = "class K {\n\
                     mix(b: boolean): () => (x: number) => number { if (b) return () => f; return () => inc; }\n\
                     app(g: () => (x: number) => number): number { return g()(3); }\n}\n\
                     class J {\n\
                     mix(b: boolean): () => (x: number) => number { return () => inc; }\n\
                     app(g: () => (x: number) => number): number { return 7; }\n}\n\
                     const k = new K();\n";

// `super.m()` desugars to a call by name, while `k.m()` stays a member
// call (`J` declares `m` too) until lowering picks the class: the
// by-name call is not every use of the method

#[test]
fn a_method_called_through_super_keeps_its_return_open() {
    let ast = class_pass_output(&format!(
        "{HEAD}{K_MIX}class S extends K {{ run(): number {{ return super.mix(true)()(1); }} }}\n\
         const h: (x: number) => number = k.mix(false)();\n\
         console.log(h(1), new S().run());\n"
    ));
    assert_eq!(ret_ann(&ast, "__cm_K__mix"), BARE);
}

#[test]
fn a_method_handed_a_closure_through_super_keeps_its_parameter() {
    let ast = class_pass_output(&format!(
        "{HEAD}{K_MIX}class S extends K {{ go(): number {{ return super.app(() => f); }} }}\n\
         console.log(new S().go(), k.app(() => inc));\n"
    ));
    match decl(&ast, "__cm_K__app") {
        Stmt::FnDecl { params, .. } => {
            let p = params.iter().find(|p| p.name == "g").expect("param g");
            assert_eq!(p.type_ann.as_deref(), Some(BARE));
        }
        _ => unreachable!(),
    }
}

const K_ONLY: &str = "class K {\n\
                      mix(b: boolean): () => (x: number) => number { let m = 0.5; if (b) return () => (x) => x + m; return () => inc; }\n}\n\
                      const k = new K();\n";

// with `K` the only class declaring `mix`, every `k.mix()` desugars to a
// call by name, so those calls are every use of the method
#[test]
fn a_method_only_called_by_name_closes_its_return() {
    let ast = class_pass_output(&format!(
        "{HEAD}{K_ONLY}console.log(k.mix(true)()(1), k.mix(false)()(1));\n"
    ));
    assert_eq!(ret_ann(&ast, "__cm_K__mix"), CLS);
    for tail in [
        "const m = k.mix;\nconsole.log(m(true)()(1));\n",
        "class L extends K { go(): number { return this.mix(true)()(1); } }\nconsole.log(new L().go());\n",
    ] {
        let ast = class_pass_output(&format!("{HEAD}{K_ONLY}{tail}"));
        assert_eq!(ret_ann(&ast, "__cm_K__mix"), BARE, "{tail}");
    }
}
