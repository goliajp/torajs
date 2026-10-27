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

fn pass_output(src: &str) -> Ast {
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

fn ret_ann(ast: &Ast, f: &str) -> String {
    match decl(ast, f) {
        Stmt::FnDecl { return_type, .. } => return_type.clone().expect("annotated decl"),
        _ => unreachable!(),
    }
}

fn param_ann(ast: &Ast, f: &str) -> String {
    match decl(ast, f) {
        Stmt::FnDecl { params, .. } => params[0].type_ann.clone().expect("param ann"),
        _ => unreachable!(),
    }
}

const HEAD: &str = "const f: (x: number) => number = (x) => x + 1;\n\
                    function inc(x: number): number { return x + 10; }\n";
const BARE: &str = "__cls()->(__fn(number)->(number))";
const CLS: &str = "__cls()->(__cls(number)->(number))";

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

const MIX: &str = "function mix(b: boolean): () => (x: number) => number {\n\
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
    for tail in [
        "const g: () => (x: number) => number = mix(false);\nconsole.log(g()(1));\n",
        "const h: (x: number) => number = mix(false)();\nconsole.log(h(1));\n",
        "console.log([1].map(mix(false)()));\n",
    ] {
        let ast = pass_output(&format!("{HEAD}{MIX}{tail}"));
        assert_eq!(ret_ann(&ast, "mix"), BARE, "{tail}");
    }
}
