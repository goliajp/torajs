//! The `const` aliases a function-value choice may read through
//! (`const fp: F = inc; c ? fp : g`): a name a function body binds
//! once, by a `const`, holds its initializer's pointer, and so does a
//! `const` aliasing that one in turn.

use super::FnSigSnapshot;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};
use std::collections::{HashMap, HashSet};

/// The declarations a `const` alias stands for where a choice reads
/// that alias as an arm (`const a: F = half; c ? a : mk()()`), or a
/// call hands it on as an argument (`id(a)`, whose parameter may box
/// it into `any`) or an `any` slot takes it, through any chain of such
/// aliases (`const b = a`): the join or the box turns the alias into
/// its function's cell, so the forwarder has to exist. Keyed by name
/// across the program; a spare forwarder is never called.
pub(crate) fn choice_alias_targets(ast: &Ast, fn_sigs: &FnSigSnapshot) -> HashSet<String> {
    // a name no `const` anywhere binds, by an initializer that can
    // answer a name, is no alias: most programs stop here, before any
    // per-body reading
    let mut consts_anywhere: HashSet<&str> = HashSet::new();
    let mut arms: HashSet<&str> = HashSet::new();
    let mut stack: Vec<&Stmt> = ast.stmts.iter().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl {
            mutable,
            name,
            init,
            type_ann,
            is_var,
            ..
        } = s
        {
            let init_e = ast.get_expr(*init);
            let passes = matches!(
                init_e,
                Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Sequence { .. } | Expr::As { .. }
            );
            if !*mutable && (passes || is_choice(init_e)) {
                consts_anywhere.insert(name);
            }
            // an `any` slot boxes what it is initialized with
            if (*is_var || type_ann.as_deref().is_some_and(|a| kw::is_any(a.trim())))
                && let Expr::Ident(n) = init_e
            {
                arms.insert(n);
            }
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    if consts_anywhere.is_empty() {
        return HashSet::new();
    }
    let mut arm = |e: ExprId| {
        if let Expr::Ident(n) = ast.get_expr(e)
            && consts_anywhere.contains(n.as_str())
        {
            arms.insert(n);
        }
    };
    for (i, e) in ast.exprs.iter().enumerate() {
        if let Expr::Call { args, .. } | Expr::OptCall { args, .. } = e {
            args.iter().for_each(|&a| arm(a));
        } else if is_choice(e) {
            leaves(ast, ExprId(i as u32)).into_iter().for_each(&mut arm);
        }
    }
    arms.retain(|n| consts_anywhere.contains(n));
    let mut out = HashSet::new();
    if arms.is_empty() {
        return out;
    }
    let bodies = crate::ast::toplevel_stmts_flat(ast)
        .into_iter()
        .filter_map(|s| match s {
            Stmt::FnDecl { body, .. } => Some(body.as_slice()),
            _ => None,
        })
        .chain([ast.stmts.as_slice()]);
    for body in bodies {
        let consts = const_aliases(body);
        for n in &arms {
            alias_targets(ast, fn_sigs, &consts, n, &mut Vec::new(), &mut out);
        }
    }
    out
}

fn is_choice(e: &Expr) -> bool {
    matches!(
        e,
        Expr::Ternary { .. }
            | Expr::Nullish { .. }
            | Expr::BinOp {
                op: crate::ast::BinOp::LAnd | crate::ast::BinOp::LOr,
                ..
            }
    )
}

fn leaves(ast: &Ast, e: ExprId) -> Vec<ExprId> {
    crate::ast_closure_param_tag_member::passthrough_leaves(ast, e)
}

/// The declarations the alias `n` among `consts` stands for, into
/// `out`. A name the body binds is the alias before any function of
/// that name; `seen` ends a self-referring chain.
fn alias_targets<'a>(
    ast: &'a Ast,
    fn_sigs: &FnSigSnapshot,
    consts: &HashMap<&str, ExprId>,
    n: &'a str,
    seen: &mut Vec<&'a str>,
    out: &mut HashSet<String>,
) {
    let Some(&init) = consts.get(n).filter(|_| !seen.contains(&n)) else {
        return;
    };
    seen.push(n);
    for leaf in leaves(ast, init) {
        if let Expr::Ident(f) = ast.get_expr(leaf) {
            if consts.contains_key(f.as_str()) {
                alias_targets(ast, fn_sigs, consts, f, seen, out);
            } else if fn_sigs.contains_key(f) {
                out.insert(f.clone());
            }
        }
    }
    seen.pop();
}

/// The initializer of `n` when `body` binds that name exactly once, by
/// a `const` ([`const_aliases`]).
pub(crate) fn const_alias_init(body: &[Stmt], n: &str) -> Option<ExprId> {
    const_aliases(body).get(n).copied()
}

/// Every name `body` binds exactly once, by a `const`, with its
/// initializer: every read of the name in the body that reaches a local
/// reaches it, and it never changes. A binding of the name anywhere
/// else in the body (a nested function's, a block's) leaves it open.
fn const_aliases<'a>(body: &'a [Stmt]) -> HashMap<&'a str, ExprId> {
    let mut binds: HashMap<&'a str, (u32, Option<ExprId>)> = HashMap::new();
    let mut stack: Vec<&Stmt> = body.iter().collect();
    while let Some(s) = stack.pop() {
        let mut bind = |n: &'a str, init: Option<ExprId>, w: u32| {
            let b = binds.entry(n).or_default();
            b.0 += w;
            b.1 = init;
        };
        match s {
            Stmt::LetDecl {
                mutable,
                name,
                init,
                ..
            } => bind(name, (!*mutable).then_some(*init), 1),
            Stmt::FnDecl { name, params, .. } => {
                bind(name, None, 2);
                for p in params {
                    bind(&p.name, None, 2);
                }
            }
            Stmt::ClassDecl { name, .. } => bind(name, None, 2),
            Stmt::ForOf { var_name, .. } | Stmt::ForOfSplitIter { var_name, .. } => {
                bind(var_name, None, 2)
            }
            Stmt::Try {
                catch_param: Some(c),
                ..
            } => bind(c, None, 2),
            _ => {}
        }
        crate::ast_closure_param_tag::push_child_stmts(s, &mut stack);
    }
    binds
        .into_iter()
        .filter_map(|(n, (count, init))| Some((n, init.filter(|_| count == 1)?)))
        .collect()
}
