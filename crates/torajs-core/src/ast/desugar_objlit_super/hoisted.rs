//! The early half of the object-literal super pass: literals whose
//! `async` or generator methods hold super sites.
//!
//! The parser hoists such a method out of its literal into a top-level
//! `__obj_async_method_N` / `__obj_gen_method_N` declaration, and the
//! prelude turns that declaration into a state machine long before
//! `desugar_objlit_super` runs; after that the body is no longer one a
//! walk can find. So these literals are claimed here, before the
//! machines are built, while the methods' `this` is still spelled as
//! the program wrote it — which is also the spelling the literal's
//! ordinary methods have at this point.
//!
//! Only a literal the top-level code evaluates at most once is claimed.
//! A hoisted method sees top-level bindings only, so its home binding
//! is a top-level one, and a literal in a loop or a function body would
//! overwrite it under the methods of an earlier evaluation. Those keep
//! their markers and stay loud.

use std::collections::HashMap;

use super::super::super_collect_prop::home_sites::Recv;
use super::super::{Ast, Stmt};
use super::home::{home_decl, stored_home_decls};
use super::{Claim, claim_in_place};

pub fn desugar_objlit_super_early(ast: &mut Ast) {
    // no site anywhere, nothing to claim: the method bodies below are
    // cloned only for a program that has one
    if !ast.exprs.iter().any(super::is_marker_ident) {
        return;
    }
    let hoisted: HashMap<_, _> = ast
        .stmts
        .iter()
        .filter_map(|s| match s {
            Stmt::FnDecl {
                name, params, body, ..
            } if name.starts_with("__obj_async_method_")
                || name.starts_with("__obj_gen_method_") =>
            {
                Some((name.clone(), (params.clone(), body.clone())))
            }
            _ => None,
        })
        .collect();
    if hoisted.is_empty() {
        return;
    }
    let mut cx = Claim {
        counter: 0,
        prefix: "__home_h",
        recv: Recv::This,
        hoisted,
        caller_declares: Some(Vec::new()),
    };
    // each home is declared just before the top-level statement that
    // stores it, directly in the program's list: a top-level function
    // reads that, not a binding nested in a block
    let mut out = Vec::with_capacity(ast.stmts.len());
    for mut s in std::mem::take(&mut ast.stmts) {
        once(ast, &mut s, &mut cx);
        let homes = cx
            .caller_declares
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default();
        for (h, stored) in homes {
            match stored {
                Some(lit) => out.extend(stored_home_decls(ast, h, lit)),
                None => out.push(home_decl(ast, h)),
            }
        }
        out.push(s);
    }
    ast.stmts = out;
}

/// Claim in `s` and in the statements it runs at most once per run of
/// the top-level code: not a loop body, not a function body.
fn once(ast: &mut Ast, s: &mut Stmt, cx: &mut Claim) {
    if claim_in_place(ast, s, cx) {
        return;
    }
    match s {
        Stmt::Block(list) | Stmt::Multi(list) => {
            for st in list.iter_mut() {
                once(ast, st, cx);
            }
        }
        Stmt::If {
            then_branch,
            else_branch,
            ..
        } => {
            once(ast, then_branch, cx);
            if let Some(eb) = else_branch {
                once(ast, eb, cx);
            }
        }
        Stmt::Try {
            body,
            catch_body,
            finally_body,
            ..
        } => {
            for st in body
                .iter_mut()
                .chain(catch_body.iter_mut())
                .chain(finally_body.iter_mut().flatten())
            {
                once(ast, st, cx);
            }
        }
        Stmt::ExportDecl {
            inner: Some(inner), ..
        } => once(ast, inner, cx),
        _ => {}
    }
}
