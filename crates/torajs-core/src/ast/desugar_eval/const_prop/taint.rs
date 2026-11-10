//! The taint half of the eval constant propagation (`const_prop`):
//! every name the program writes, rebinds, or introduces through a
//! binding form other than a single `let` / `var`, plus the shadow
//! counts of the declarations that live inside arrow bodies.

use std::collections::{HashMap, HashSet};

use super::super::super::{Ast, Expr, Stmt};

/// Names that are ever written, rebound, or introduced by a non-let
/// binding form anywhere in the program. Arrow-fn bodies live in the
/// expression arena — scan_seq never enters them, so their let
/// declarations register their shadow COUNTS here instead (an arrow
/// body's own `let s` must kill an outer candidate `s` its `eval(s)`
/// would otherwise resolve to).
pub(super) fn collect_taint(
    ast: &Ast,
    out: &mut HashSet<String>,
    counts: &mut HashMap<String, u32>,
) {
    for e in &ast.exprs {
        match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                if let Some(Expr::Ident(n)) = ast.exprs.get(target.0 as usize) {
                    out.insert(n.clone());
                }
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
