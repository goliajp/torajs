//! The manual iterator protocol's STEP (`desugar_generators_forof`,
//! RFC 20260915): `let __gfstep_N: any = <next call>` — a `for await`
//! awaits it through the machine's own suspend (an async generator's
//! `__AwaitMark`, an async function's plain yield; the step comes from
//! `__agen_step_call`, whose Async-from-Sync posture is decided by the
//! `@@asyncIterator` probe riding along), and a sync loop calls `next()`
//! with no argument (§7.4.4). Also the
//! `(src as any)[Symbol.<well_known>]` probe both protocols derive the
//! iterator from. Split out when the parent crossed the file-size line.

use super::desugar_generators_forof::Cx;
use super::desugar_generators_forof_close::Suspend;
use super::{Ast, Expr, Stmt};
use crate::ast::type_ann::kw;

/// The loop's step: `let __gfstep_N: any = <next call>` — awaited through
/// the machine's own suspend for a `for await`, a plain call for a sync
/// loop.
pub(super) fn build_step_decl(
    ast: &mut Ast,
    cx: &Cx,
    it_name: &str,
    am_name: &str,
    step_name: &str,
    is_await: bool,
) -> Stmt {
    let it_ref = ast.add_expr(Expr::Ident(it_name.to_string()));
    if is_await {
        let helper = ast.add_expr(Expr::Ident("__agen_step_call".into()));
        // The `@@asyncIterator` probe rides along: it decides whether a
        // throwing `next()` is the body's own throw (async) or the
        // Async-from-Sync wrapper's rejection (sync).
        let am_ref = ast.add_expr(Expr::Ident(am_name.to_string()));
        let call = ast.add_expr(Expr::Call {
            callee: helper,
            args: vec![it_ref, am_ref],
        });
        let operand = match cx.suspend {
            Suspend::Mark => super::desugar_generators_async::mint_await_mark(ast, call),
            // the driver awaits what an async function's machine
            // yields, so the step it sends back is this call's settled
            // value, as for a `let v = await e` the async rewrite made
            // (`yield_into_await_origins`)
            Suspend::Plain => {
                ast.await_yield_values.insert(call);
                call
            }
            Suspend::None => call,
        };
        Stmt::YieldInto {
            var: step_name.to_string(),
            type_ann: Some(kw::any()),
            value: operand,
        }
    } else {
        let next_member = ast.add_expr(Expr::Member {
            obj: it_ref,
            name: "next".into(),
        });
        // a plain `for…of` calls `next()` with no argument (§7.4.4)
        let next_call = ast.add_expr(Expr::Call {
            callee: next_member,
            args: Vec::new(),
        });
        Stmt::LetDecl {
            mutable: false,
            name: step_name.to_string(),
            type_ann: Some(kw::any()),
            init: next_call,
            is_var: false,
        }
    }
}

/// `(src as any)[Symbol.<well_known>]` — the symbol-keyed probe the
/// derive line reads (and, with `Call`, invokes: F0b index-call
/// receiver semantics make `o[k]()` take `o` as `this`).
pub(super) fn symbol_index_expr(
    ast: &mut Ast,
    src_ident: &str,
    well_known: &str,
) -> crate::ast::ExprId {
    let src_ref = ast.add_expr(Expr::Ident(src_ident.to_string()));
    let src_any = ast.add_expr(Expr::As {
        expr: src_ref,
        ty_ann: kw::any(),
    });
    let sym = ast.add_expr(Expr::Ident("Symbol".into()));
    let sym_key = ast.add_expr(Expr::Member {
        obj: sym,
        name: well_known.into(),
    });
    ast.add_expr(Expr::Index {
        obj: src_any,
        index: sym_key,
    })
}
