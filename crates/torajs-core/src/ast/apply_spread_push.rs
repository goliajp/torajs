//! `xs.push(...ys)` statement desugar (chunk 687, spread longtail
//! #1-push).
//!
//! The push lane takes one element-typed arg, so a trailing dynamic
//! spread desugars the STATEMENT form into a per-element loop:
//!
//! ```text
//! xs.push(f(), 1, ...ys);
//!   ⇒ { const __spp_N_0 = f(); const __spn_N = ys.length;
//!       xs.push(__spp_N_0); xs.push(1);
//!       for (let __spi_N = 0; __spi_N < __spn_N; __spi_N = __spi_N + 1) {
//!         xs.push(ys[__spi_N]); } }
//! ```
//!
//! §13.3.8.1 evaluates every argument and iterates the spread before
//! the call appends anything, so the order is fixed: the prefix
//! arguments first (a literal has nothing to evaluate and stays in
//! place; anything else is held in a temporary), then the source's
//! length, then the appends. Reading the length once is what lets
//! `c.push(...c)` end: the loop visits the elements the source had,
//! not the ones it appends to itself.
//!
//! The loop test is recorded in `Ast::spread_len_guards` with the
//! source it bounds, so the bounds proof reads `__spi_N < __spn_N` as
//! `__spi_N < ys.length` (`ssa_lower_bounds_proven::guard_pair`).
//!
//! Everything downstream is existing surface: the element type flows
//! through the index-read + single-arg push lanes (number / string /
//! any element arrays all ride). Receiver and source must both be
//! Idents (an expression receiver would re-evaluate per iteration),
//! and both must be syntactically arrays (`apply_spread_evidence`):
//! N single-argument calls are one N-argument call only for
//! `Array.prototype.push` (§23.1.3.23), so a receiver whose `push`
//! may be anything else — an object literal's, an `any` that was
//! reassigned, a patched prototype's — keeps its one call on the
//! runtime method-spread lane, which iterates the source and passes
//! every element at once.
//! The EXPRESSION form (`const n = xs.push(...ys)`) keeps the
//! checker's loud reject — the loop shape has no value position.

use super::apply_spread_evidence::{ArrayEvidence, collect_array_evident};
use super::{Ast, BinOp, Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;
use crate::builtin_proto_shadow::ShadowSet;

pub(super) fn apply_spread_push(ast: &mut Ast, shadowed: &ShadowSet) {
    if shadowed.shadows("Array", "push") {
        return;
    }
    // Rotation 626 — the loop below indexes the source; only an
    // evident array is desugared (see `apply_spread_evidence`). A
    // generator source so looped pushed nothing: its `.length` is
    // undefined and the loop never entered. The rest ride the
    // runtime method-spread lane, which iterates.
    let evident = collect_array_evident(ast);
    let mut counter = 0usize;
    let mut stmts = std::mem::take(&mut ast.stmts);
    for s in &mut stmts {
        rewrite_stmt(ast, s, &mut counter, &evident);
    }
    ast.stmts = stmts;
}

fn rewrite_stmt(ast: &mut Ast, s: &mut Stmt, counter: &mut usize, evident: &ArrayEvidence) {
    if let Stmt::Expr(eid) = s {
        if let Some(replacement) = try_desugar_push_spread(ast, *eid, counter, evident) {
            *s = replacement;
        }
        return;
    }
    // an exported declaration is left alone, as the hoist pass leaves it
    if matches!(s, Stmt::ExportDecl { .. }) {
        return;
    }
    let mut children = Vec::new();
    crate::ast_closure_param_tag_retag::push_child_stmts_mut(s, &mut children);
    for c in children {
        rewrite_stmt(ast, c, counter, evident);
    }
}

/// `Stmt::Expr(xs.push(prefix…, ...ys))` → the block replacement,
/// or None when the shape doesn't match (multiple spreads,
/// non-trailing spread, non-Ident receiver/source, other callees).
fn try_desugar_push_spread(
    ast: &mut Ast,
    eid: ExprId,
    counter: &mut usize,
    evident: &ArrayEvidence,
) -> Option<Stmt> {
    let Expr::Call { callee, args } = ast.get_expr(eid) else {
        return None;
    };
    let Expr::Member { obj, name } = ast.get_expr(*callee) else {
        return None;
    };
    if name != "push" {
        return None;
    }
    let Expr::Ident(recv) = ast.get_expr(*obj) else {
        return None;
    };
    let spread_count = args
        .iter()
        .filter(|a| matches!(ast.get_expr(**a), Expr::Spread { .. }))
        .count();
    if spread_count != 1 {
        return None;
    }
    let (&last, prefix) = args.split_last()?;
    let Expr::Spread { expr } = ast.get_expr(last) else {
        return None;
    };
    let Expr::Ident(src) = ast.get_expr(*expr) else {
        return None;
    };
    if !evident.contains(ast, recv) || !evident.contains(ast, src) {
        return None;
    }
    let recv = recv.clone();
    let src = src.clone();
    let prefix: Vec<ExprId> = prefix.to_vec();
    let n = *counter;
    *counter += 1;
    let mut block: Vec<Stmt> = Vec::with_capacity(2 * prefix.len() + 2);
    let mut pushed: Vec<ExprId> = Vec::with_capacity(prefix.len());
    for (k, p) in prefix.into_iter().enumerate() {
        if is_literal(ast, p) {
            pushed.push(p);
            continue;
        }
        let tmp = format!("__spp_{n}_{k}");
        block.push(Stmt::LetDecl {
            mutable: false,
            name: tmp.clone(),
            type_ann: None,
            init: p,
            is_var: false,
        });
        pushed.push(ast.add_expr(Expr::Ident(tmp)));
    }
    let nvar = format!("__spn_{n}");
    let src_ref = ast.add_expr(Expr::Ident(src.clone()));
    let len = ast.add_expr(Expr::Member {
        obj: src_ref,
        name: "length".into(),
    });
    block.push(Stmt::LetDecl {
        mutable: false,
        name: nvar.clone(),
        type_ann: None,
        init: len,
        is_var: false,
    });
    for p in pushed {
        block.push(Stmt::Expr(emit_push(ast, &recv, p)));
    }
    let ivar = format!("__spi_{n}");
    let zero = ast.add_expr(Expr::Number(0.0));
    let i_decl = Stmt::LetDecl {
        mutable: true,
        name: ivar.clone(),
        type_ann: Some(kw::number()),
        init: zero,
        is_var: false,
    };
    let i_ref = ast.add_expr(Expr::Ident(ivar.clone()));
    let n_ref = ast.add_expr(Expr::Ident(nvar));
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::Lt,
        left: i_ref,
        right: n_ref,
    });
    ast.spread_len_guards.insert(cond, src.clone());
    let i_ref2 = ast.add_expr(Expr::Ident(ivar.clone()));
    let one = ast.add_expr(Expr::Number(1.0));
    let i_plus = ast.add_expr(Expr::BinOp {
        op: BinOp::Add,
        left: i_ref2,
        right: one,
    });
    let i_tgt = ast.add_expr(Expr::Ident(ivar.clone()));
    let step = ast.add_expr(Expr::Assign {
        target: i_tgt,
        value: i_plus,
    });
    let src_ref2 = ast.add_expr(Expr::Ident(src));
    let i_ref3 = ast.add_expr(Expr::Ident(ivar));
    let elem = ast.add_expr(Expr::Index {
        obj: src_ref2,
        index: i_ref3,
    });
    let push_call = emit_push(ast, &recv, elem);
    block.push(Stmt::For {
        init: Some(Box::new(i_decl)),
        cond: Some(cond),
        step: Some(step),
        body: Box::new(Stmt::Block(vec![Stmt::Expr(push_call)])),
    });
    Some(Stmt::Block(block))
}

/// A literal argument (an array literal of literals among them) reads
/// nothing and runs nothing, so pushing it after the source's length is
/// read is the same as evaluating it first. Left in place it also keeps
/// the receiver's element type as its context: `[]` held in a
/// temporary would be typed on its own, as `any[]`.
fn is_literal(ast: &Ast, eid: ExprId) -> bool {
    match ast.get_expr(eid) {
        Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null | Expr::BigInt { .. } => {
            true
        }
        Expr::Array(elems) => elems.iter().all(|e| is_literal(ast, *e)),
        _ => false,
    }
}

fn emit_push(ast: &mut Ast, recv: &str, arg: ExprId) -> ExprId {
    let recv_ref = ast.add_expr(Expr::Ident(recv.to_string()));
    let callee = ast.add_expr(Expr::Member {
        obj: recv_ref,
        name: "push".into(),
    });
    ast.add_expr(Expr::Call {
        callee,
        args: vec![arg],
    })
}
