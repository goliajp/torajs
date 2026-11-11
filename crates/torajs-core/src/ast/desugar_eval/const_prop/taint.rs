//! The taint half of the eval constant propagation (`const_prop`):
//! every name the program writes, rebinds, or introduces through a
//! binding form other than a single `let` / `var`, plus the shadow
//! counts of the declarations that live inside arrow bodies.
//!
//! Writes the program spells only as text count too: a source string
//! handed to `eval` runs as code in the caller's scope, so
//! `eval("src = '2'")` assigns `src` without an `Assign` node anywhere
//! in the tree. Under the sloppy script goal a top-level `var` is a
//! property of the global object (§9.1.1.4), so two more writes reach
//! it there: the text of a `Function(...)` call, which runs in the
//! global scope (`Function("src = 'return 2'")()`), and a store
//! through the global object (`globalThis.src = …`, or `this.src = …`
//! where `this` may be the global object). Under the module goal
//! neither reaches a top-level `var`, which is not a global property.

use std::collections::{HashMap, HashSet};

use super::super::super::{Ast, Expr, ExprId, Stmt};
use super::super::recognize::{callee_eval_form, const_string};
use crate::lexer::{self, TemplatePart, Token};

/// Names that are ever written, rebound, or introduced by a non-let
/// binding form anywhere in the program. Arrow-fn bodies live in the
/// expression arena — scan_seq never enters them, so their let
/// declarations register their shadow COUNTS here instead (an arrow
/// body's own `let s` must kill an outer candidate `s` its `eval(s)`
/// would otherwise resolve to).
pub(super) fn collect_taint(
    ast: &Ast,
    cands: &HashMap<String, String>,
    out: &mut HashSet<String>,
    counts: &mut HashMap<String, u32>,
) {
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                match ast.exprs.get(target.0 as usize) {
                    Some(Expr::Ident(n)) => {
                        out.insert(n.clone());
                    }
                    Some(Expr::Member { obj, name }) if global_object_store(*obj, ast) => {
                        out.insert(name.clone());
                    }
                    Some(Expr::Index { obj, index }) if global_object_store(*obj, ast) => {
                        if let Some(n) = const_string(*index, ast) {
                            out.insert(n);
                        }
                    }
                    _ => {}
                }
            }
            Expr::Call { callee, args } if runs_source_text(*callee, ast) => {
                source_text_taint(args, ast, cands, out);
            }
            Expr::New {
                class_name, args, ..
            } if class_name == "Function" && ast.sloppy_script_goal => {
                source_text_taint(args, ast, cands, out)
            }
            Expr::ArrowFn { params, body, .. } => {
                for p in params {
                    out.insert(p.name.clone());
                }
                count_letdecls(body, counts);
                collect_stmt_taint(body, out);
            }
            _ => {}
        }
    }
    collect_stmt_taint(&ast.stmts, out);
}

/// A store whose receiver is `globalThis`, or a `this` that may be
/// the global object, under the goal where that reaches a top-level
/// `var`.
fn global_object_store(obj: ExprId, ast: &Ast) -> bool {
    ast.sloppy_script_goal
        && (matches!(ast.get_expr(obj), Expr::This)
            || matches!(ast.get_expr(obj), Expr::Ident(n) if n == "globalThis"))
}

/// A callee that runs an argument string as code where it can write a
/// top-level `var`: an eval form, or (script goal) `Function` called
/// directly or through `.call` / `.apply`.
fn runs_source_text(callee: ExprId, ast: &Ast) -> bool {
    if callee_eval_form(callee, ast).is_some() {
        return true;
    }
    if !ast.sloppy_script_goal {
        return false;
    }
    match ast.get_expr(callee) {
        Expr::Ident(n) => n == "Function",
        Expr::Member { obj, name } => {
            matches!(name.as_str(), "call" | "apply")
                && matches!(ast.get_expr(*obj), Expr::Ident(n) if n == "Function")
        }
        _ => false,
    }
}

/// Every identifier the constant source texts among `args` spell (an
/// array literal's elements too, for `Function.apply`), including the
/// ones a string or template inside that text spells in turn.
fn source_text_taint(
    args: &[ExprId],
    ast: &Ast,
    cands: &HashMap<String, String>,
    out: &mut HashSet<String>,
) {
    for &a in args {
        let text = match ast.get_expr(a) {
            Expr::Ident(n) => cands.get(n).cloned(),
            Expr::Array(items) => {
                source_text_taint(items, ast, cands, out);
                None
            }
            _ => const_string(a, ast),
        };
        if let Some(t) = text {
            text_idents(&t, out);
        }
    }
}

fn text_idents(text: &str, out: &mut HashSet<String>) {
    // a text that does not lex throws before it runs
    if let Ok(ts) = lexer::tokenize_script(text) {
        token_idents(&ts, out);
    }
}

fn token_idents(ts: &[lexer::Spanned], out: &mut HashSet<String>) {
    for t in ts {
        match &t.token {
            Token::Ident(n) | Token::EscapedIdent(n) => {
                out.insert(n.clone());
            }
            Token::String(s) => text_idents(&s.to_string_lossy_owned(), out),
            Token::Template { parts } => {
                for p in parts {
                    match p {
                        TemplatePart::Lit { cooked, .. } => {
                            text_idents(&cooked.to_string_lossy_owned(), out)
                        }
                        TemplatePart::Expr(inner) => token_idents(inner, out),
                    }
                }
            }
            _ => {}
        }
    }
}

/// Shadow counter over a statement tree (arrow bodies only — the
/// scan_seq walk already counts every list it enters).
fn count_letdecls(stmts: &[Stmt], counts: &mut HashMap<String, u32>) {
    for s in stmts {
        if let Stmt::LetDecl { name, .. } = s {
            *counts.entry(name.clone()).or_insert(0) += 1;
        }
        for_each_child_list(s, &mut |l| count_letdecls(l, counts));
    }
}

/// Visit every direct child statement list of `s`.
fn for_each_child_list(s: &Stmt, f: &mut dyn FnMut(&[Stmt])) {
    match s {
        Stmt::Block(b) | Stmt::Multi(b) => f(b),
        Stmt::FnDecl { body, .. } => f(body),
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            f(std::slice::from_ref(then_branch));
            if let Some(e) = else_branch {
                f(std::slice::from_ref(e));
            }
        }
        Stmt::While { body, .. }
        | Stmt::DoWhile { body, .. }
        | Stmt::Labeled { body, .. }
        | Stmt::ForOf { body, .. }
        | Stmt::ForOfSplitIter { body, .. } => f(std::slice::from_ref(body)),
        Stmt::For { init, body, .. } => {
            if let Some(i) = init {
                f(std::slice::from_ref(i));
            }
            f(std::slice::from_ref(body));
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            f(body);
            f(catch_body);
            if let Some(fb) = finally_body {
                f(fb);
            }
        }
        Stmt::Switch { cases, default, .. } => {
            for c in cases {
                f(&c.body);
            }
            if let Some(d) = default {
                f(d);
            }
        }
        Stmt::ClassDecl {
            ctor,
            methods,
            static_methods,
            ..
        } => {
            if let Some(c) = ctor {
                f(&c.body);
            }
            for m in methods.iter().chain(static_methods) {
                f(&m.body);
            }
        }
        Stmt::ExportDecl { inner: Some(i), .. } => f(std::slice::from_ref(i)),
        _ => {}
    }
}

fn collect_stmt_taint(stmts: &[Stmt], out: &mut HashSet<String>) {
    for s in stmts {
        match s {
            Stmt::FnDecl {
                name, params, body, ..
            } => {
                out.insert(name.clone());
                for p in params {
                    out.insert(p.name.clone());
                }
                collect_stmt_taint(body, out);
            }
            Stmt::ClassDecl {
                name,
                ctor,
                methods,
                static_methods,
                ..
            } => {
                out.insert(name.clone());
                if let Some(c) = ctor {
                    for p in &c.params {
                        out.insert(p.name.clone());
                    }
                    collect_stmt_taint(&c.body, out);
                }
                for m in methods.iter().chain(static_methods) {
                    for p in &m.params {
                        out.insert(p.name.clone());
                    }
                    collect_stmt_taint(&m.body, out);
                }
            }
            Stmt::TypeDecl { name, .. } => {
                out.insert(name.clone());
            }
            Stmt::ForOf {
                var_name,
                i_ident,
                body,
                ..
            } => {
                out.insert(var_name.clone());
                out.insert(i_ident.clone());
                collect_stmt_taint(std::slice::from_ref(body), out);
            }
            Stmt::ForOfSplitIter { var_name, body, .. } => {
                out.insert(var_name.clone());
                collect_stmt_taint(std::slice::from_ref(body), out);
            }
            Stmt::Try {
                body,
                catch_param,
                catch_body,
                finally_body,
                ..
            } => {
                if let Some(p) = catch_param {
                    out.insert(p.clone());
                }
                collect_stmt_taint(body, out);
                collect_stmt_taint(catch_body, out);
                if let Some(f) = finally_body {
                    collect_stmt_taint(f, out);
                }
            }
            Stmt::YieldInto { var, .. } => {
                out.insert(var.clone());
            }
            Stmt::ImportDecl {
                default,
                namespace,
                named,
                ..
            } => {
                if let Some(d) = default {
                    out.insert(d.clone());
                }
                if let Some(n) = namespace {
                    out.insert(n.clone());
                }
                for (a, b) in named {
                    out.insert(b.clone().unwrap_or_else(|| a.clone()));
                }
            }
            Stmt::Block(b) | Stmt::Multi(b) => collect_stmt_taint(b, out),
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_stmt_taint(std::slice::from_ref(then_branch), out);
                if let Some(e) = else_branch {
                    collect_stmt_taint(std::slice::from_ref(e), out);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                collect_stmt_taint(std::slice::from_ref(body), out);
            }
            Stmt::For { init, body, .. } => {
                if let Some(i) = init {
                    collect_stmt_taint(std::slice::from_ref(i), out);
                }
                collect_stmt_taint(std::slice::from_ref(body), out);
            }
            Stmt::Switch { cases, default, .. } => {
                for c in cases {
                    collect_stmt_taint(&c.body, out);
                }
                if let Some(d) = default {
                    collect_stmt_taint(d, out);
                }
            }
            Stmt::ExportDecl { inner: Some(i), .. } => {
                collect_stmt_taint(std::slice::from_ref(i), out);
            }
            _ => {}
        }
    }
}
