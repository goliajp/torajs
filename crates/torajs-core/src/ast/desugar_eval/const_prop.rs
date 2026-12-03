//! Constant propagation into `eval` argument position — the extension
//! of the literal-concat fold to a NAMED source string:
//!
//!   var evalStr = '…' + '…';   →   eval(evalStr)  ≡  eval('…' + '…')
//!
//! which test262 writes constantly (S10.2.3_A* builds the source in a
//! `var`, the sm/eval exhaustive family builds it inside the test fn).
//! After this rewrite every downstream eval pass sees a plain literal
//! call and needs no knowledge of the binding. The argument texts of a
//! `Function(...)` / `new Function(...)` call get the same treatment
//! (`var source = '…'; Function(source)`): §20.2.1.1 reads each
//! argument's value the same way, so the dynamic-function desugar then
//! sees the literal form it resolves.
//!
//! Safety is static, not approximate. A name propagates only when ALL
//! of the following hold:
//! - its declaration's initializer is a compile-time string
//!   (`const_string`: literal or a `+` tree of literals);
//! - the name is declared exactly ONCE in the whole program — a
//!   second declaration anywhere is a shadow that could rebind it;
//! - nothing ever assigns to it (`Assign` / `PostIncr` targets), and
//!   no parameter / loop variable / catch binding / fn / class / type
//!   name reuses it;
//! - the declaration sits in the INERT PREFIX of its statement list:
//!   every statement before it is a declaration (fn / type / import)
//!   or a let/var whose initializer cannot call user code. Any
//!   execution path entering that list therefore runs the declaration
//!   before it can reach a call — including a call to a closure
//!   defined earlier in the same prefix — so no use site can observe
//!   the pre-init value (`undefined` under var hoisting). A
//!   declaration past the first executable statement never
//!   propagates.

use std::collections::{HashMap, HashSet};

use super::super::{Ast, Expr, ExprId, Stmt};
use super::recognize::{callee_eval_form, const_string};
use taint::collect_taint;

mod taint;

/// `eval_ok` / `fn_ok`: the program does not rebind `eval` /
/// `Function`, so a call through that name is the intrinsic.
pub(super) fn propagate_const_source_args(ast: &mut Ast, eval_ok: bool, fn_ok: bool) {
    if !eval_ok && !fn_ok {
        return;
    }
    let mut cands: HashMap<String, String> = HashMap::new();
    let mut decl_counts: HashMap<String, u32> = HashMap::new();
    scan_seq(&ast.stmts, ast, &mut cands, &mut decl_counts);
    if cands.is_empty() {
        return;
    }
    let mut tainted: HashSet<String> = HashSet::new();
    collect_taint(ast, &cands, &mut tainted, &mut decl_counts);
    cands.retain(|n, _| decl_counts.get(n) == Some(&1) && !tainted.contains(n));
    if cands.is_empty() {
        return;
    }
    for i in 0..ast.exprs.len() {
        let args: Vec<ExprId> = match &ast.exprs[i] {
            Expr::Call { callee, args }
                if eval_ok && args.len() == 1 && callee_eval_form(*callee, ast).is_some() =>
            {
                args.clone()
            }
            Expr::Call { callee, args }
                if fn_ok && matches!(ast.get_expr(*callee), Expr::Ident(n) if n == "Function") =>
            {
                args.clone()
            }
            Expr::New {
                class_name, args, ..
            } if fn_ok && class_name == "Function" => args.clone(),
            _ => continue,
        };
        for (k, arg) in args.into_iter().enumerate() {
            let Some(Expr::Ident(n)) = ast.exprs.get(arg.0 as usize) else {
                continue;
            };
            let Some(val) = cands.get(n) else { continue };
            let lit = ast.add_expr(Expr::String(val.clone().into()));
            if let Expr::Call { args, .. } | Expr::New { args, .. } = &mut ast.exprs[i] {
                args[k] = lit;
            }
        }
    }
}

/// Walk every statement list. Candidates are collected only from a
/// list's inert prefix; declaration COUNTS are collected everywhere
/// (a same-named let in any scope is a shadow and kills the name).
fn scan_seq(
    stmts: &[Stmt],
    ast: &Ast,
    cands: &mut HashMap<String, String>,
    counts: &mut HashMap<String, u32>,
) {
    let mut prefix_inert = true;
    for s in stmts {
        match s {
            Stmt::LetDecl { name, init, .. } => {
                *counts.entry(name.clone()).or_insert(0) += 1;
                if prefix_inert {
                    if let Some(v) = const_string(*init, ast) {
                        cands.insert(name.clone(), v);
                    } else if expr_calls_out(*init, ast) {
                        prefix_inert = false;
                    }
                }
            }
            // A statement that cannot CALL anything cannot run a
            // closure either — the test262 harness prelude is exactly
            // this shape (`assert.sameValue = function () {…};`), and
            // it must not break the prefix for the case underneath.
            Stmt::Expr(e) => {
                if prefix_inert && expr_calls_out(*e, ast) {
                    prefix_inert = false;
                }
            }
            Stmt::FnDecl { body, .. } => scan_seq(body, ast, cands, counts),
            Stmt::TypeDecl { .. } | Stmt::ImportDecl { .. } => {}
            // A class declaration executes user code at declaration
            // time only through static initializers or computed keys
            // (the heritage clause is a bare name in this AST). The
            // test262 harness opens with `class Test262Error extends
            // Error {}` — it must not break the prefix.
            Stmt::ClassDecl {
                decl_id,
                ctor,
                methods,
                static_methods,
                static_init,
                ..
            } => {
                if !static_init.is_empty()
                    || crate::ast::class_computed_owner::has_any(ast, *decl_id)
                {
                    prefix_inert = false;
                }
                if let Some(c) = ctor {
                    scan_seq(&c.body, ast, cands, counts);
                }
                for m in methods.iter().chain(static_methods) {
                    scan_seq(&m.body, ast, cands, counts);
                }
            }
            other => {
                prefix_inert = false;
                walk_nested(other, ast, counts);
            }
        }
    }
}

/// Statement lists nested under an executable statement (loop bodies,
/// branches, try arms…) never hold a propagatable declaration, but
/// still contribute shadow counts and may define fns of their own.
fn walk_nested(s: &Stmt, ast: &Ast, counts: &mut HashMap<String, u32>) {
    let mut bump = |lists: &[&[Stmt]]| {
        for l in lists {
            let mut inner_cands = HashMap::new();
            scan_seq(l, ast, &mut inner_cands, counts);
        }
    };
    match s {
        Stmt::Block(b) | Stmt::Multi(b) => bump(&[b]),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            bump(&[std::slice::from_ref(then_branch)]);
            if let Some(e) = else_branch {
                bump(&[std::slice::from_ref(e)]);
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::Labeled { body, .. }
        | Stmt::ForOfSplitIter { body, .. }
        | Stmt::ForOf { body, .. } => bump(&[std::slice::from_ref(body)]),
        Stmt::For { init, body, .. } => {
            if let Some(i) = init {
                bump(&[std::slice::from_ref(i)]);
            }
            bump(&[std::slice::from_ref(body)]);
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            bump(&[body, catch_body]);
            if let Some(f) = finally_body {
                bump(&[f]);
            }
        }
        Stmt::Switch { cases, default, .. } => {
            for c in cases {
                bump(&[&c.body]);
            }
            if let Some(d) = default {
                bump(&[d]);
            }
        }
        _ => {}
    }
}

/// Can evaluating this expression transfer control into user code?
/// Only a call-like node can (a plain property write cannot — a setter
/// would first need a defineProperty CALL earlier in the prefix, which
/// this walk would already have flagged). Unknown / future variants
/// answer true, keeping the gate conservative.
fn expr_calls_out(eid: ExprId, ast: &Ast) -> bool {
    let Some(e) = ast.exprs.get(eid.0 as usize) else {
        return true;
    };
    let rec = |id: &ExprId| expr_calls_out(*id, ast);
    match e {
        Expr::Ident(_)
        | Expr::UndefSlot(_)
        | Expr::String(_)
        | Expr::Number(_)
        | Expr::BigInt { .. }
        | Expr::Bool(_)
        | Expr::Uninit
        | Expr::Regex { .. }
        | Expr::Null
        | Expr::This
        | Expr::NewTarget
        | Expr::Elision
        | Expr::Closure { .. }
        | Expr::ArrowFn { .. } => false,
        Expr::BinOp { left, right, .. } => rec(left) || rec(right),
        Expr::Unary { expr, .. }
        | Expr::TypeOf { expr }
        | Expr::Delete { expr }
        | Expr::Spread { expr }
        | Expr::As { expr, .. } => rec(expr),
        Expr::InstanceOf { expr, rhs } => rec(expr) || rec(rhs),
        Expr::PostIncr { target, .. } => rec(target),
        Expr::Member { obj, .. } | Expr::OptChain { obj, .. } => rec(obj),
        Expr::Index { obj, index } | Expr::OptIndex { obj, index } => rec(obj) || rec(index),
        Expr::Assign { target, value } => rec(target) || rec(value),
        Expr::Array(items) => items.iter().any(rec),
        Expr::ObjectLit { fields } => fields.iter().any(|(_, v)| rec(v)),
        Expr::Ternary {
            cond,
            then_branch,
            else_branch,
        } => rec(cond) || rec(then_branch) || rec(else_branch),
        Expr::Sequence { left, right } => rec(left) || rec(right),
        Expr::Nullish { lhs, rhs } => rec(lhs) || rec(rhs),
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::propagate_const_source_args;
    use crate::ast::{Ast, Expr, ExprId};
    use crate::lexer::tokenize;
    use crate::parser::parse;

    /// The argument nodes of every `Function(...)` / `new Function(...)`
    /// after the propagation: `Some(text)` for a string literal, `None`
    /// for anything else.
    fn fn_ctor_args(src: &str, fn_ok: bool) -> Vec<Vec<Option<String>>> {
        fn_ctor_args_goal(src, fn_ok, false)
    }

    fn fn_ctor_args_goal(src: &str, fn_ok: bool, script: bool) -> Vec<Vec<Option<String>>> {
        let tokens = tokenize(src).expect("tokenize");
        let mut ast: Ast = parse(src, &tokens).expect("parse");
        ast.sloppy_script_goal = script;
        propagate_const_source_args(&mut ast, true, fn_ok);
        let text = |a: &ExprId| match ast.get_expr(*a) {
            Expr::String(s) => Some(s.to_string()),
            _ => None,
        };
        ast.exprs
            .iter()
            .filter_map(|e| match e {
                Expr::Call { callee, args }
                    if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == "Function") =>
                {
                    Some(args.iter().map(text).collect())
                }
                Expr::New {
                    class_name, args, ..
                } if class_name == "Function" => Some(args.iter().map(text).collect()),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn named_constant_reaches_function_args() {
        let got = fn_ctor_args(
            "var p = \"a\";\nvar s = \"return a\";\nFunction(s);\nnew Function(p, s);\n",
            true,
        );
        let one = |t: &str| Some(t.to_string());
        assert_eq!(
            got,
            vec![vec![one("return a")], vec![one("a"), one("return a")]]
        );
    }

    #[test]
    fn reassigned_or_shadowed_name_stays_a_name() {
        let got = fn_ctor_args(
            "var s = \"return 1\";\ns = \"return 2\";\nFunction(s);\n",
            true,
        );
        assert_eq!(got, vec![vec![None]]);
        let got = fn_ctor_args(
            "var s = \"return 1\";\nfunction g() { let s = \"x\"; return s; }\nFunction(s);\n",
            true,
        );
        assert_eq!(got, vec![vec![None]]);
    }

    #[test]
    fn a_write_spelled_in_function_text_taints_the_name_under_the_script_goal() {
        let script = |src: &str| fn_ctor_args_goal(src, true, true);
        let one = vec![Some("return 1".to_string())];
        let src = "var src = \"return 1\";\nFunction(\"src = 'return 2'\")();\nFunction(src);\n";
        assert_eq!(script(src)[1], vec![None]);
        // a module's top-level var is not the global the text assigns
        assert_eq!(fn_ctor_args(src, true)[1], one);
        let nested = "var src = \"return 1\";\nFunction(\"eval('src = 2')\");\nFunction(src);\n";
        assert_eq!(script(nested)[1], vec![None]);
        let named =
            "var w = \"src = 'x'\";\nvar src = \"return 1\";\nFunction(w);\nFunction(src);\n";
        assert_eq!(script(named)[1], vec![None]);
        let global = "var src = \"return 1\";\nglobalThis.src = \"return 2\";\nFunction(src);\n";
        assert_eq!(script(global), vec![vec![None]]);
        assert_eq!(fn_ctor_args(global, true), vec![one.clone()]);
        let untouched = "var src = \"return 1\";\nFunction(\"return other\");\nFunction(src);\n";
        assert_eq!(script(untouched)[1], one);
    }

    #[test]
    fn a_write_spelled_in_eval_text_taints_the_name() {
        let src = "var s = \"1\";\neval(\"s = '2'\");\neval(s);\n";
        let tokens = tokenize(src).expect("tokenize");
        let mut ast: Ast = parse(src, &tokens).expect("parse");
        propagate_const_source_args(&mut ast, true, true);
        let last_arg = ast
            .exprs
            .iter()
            .filter_map(|e| match e {
                Expr::Call { callee, args }
                    if matches!(ast.get_expr(*callee), Expr::Ident(n) if n == "eval") =>
                {
                    Some(args[0])
                }
                _ => None,
            })
            .last()
            .expect("an eval call");
        assert!(matches!(ast.get_expr(last_arg), Expr::Ident(n) if n == "s"));
    }

    #[test]
    fn rebound_function_name_is_left_alone() {
        let got = fn_ctor_args("var s = \"return 1\";\nFunction(s);\n", false);
        assert_eq!(got, vec![vec![None]]);
    }
}
