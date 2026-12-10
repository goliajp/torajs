//! Expression-position `JSON.parse(text)` — any-lane kernel dispatch
//! (RFC 20260808-json-parse-any blade 2).
//!
//! Every call, into an annotated binding or not, parses the whole
//! tree at runtime into NaN-boxed values (`__torajs_json_parse_any`,
//! torajs-anyvalue `json_any.rs` — ToString(text) + full ECMA-404
//! grammar + SyntaxError via pending-throw): an annotation converts
//! nothing (`check_stmt_let_decl::any_layout_slot`).
//!
//! Returns `Some(op)` on the `JSON.parse(x)` / `JSON.parse(x,
//! reviver)` Member-Ident shapes (blade 3 — a 0-arg call parses
//! `"undefined"`, the runtime SyntaxError; args past slot 2 evaluate
//! for side effects and only an owned temp among them is released,
//! a borrowed binding keeps its reference).

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

pub(crate) fn try_lower(
    ctx: &mut LowerCtx<'_>,
    callee: ExprId,
    args: &[ExprId],
) -> Option<Operand> {
    let Expr::Member {
        obj: ns_id,
        name: m_name,
    } = ctx.ast.get_expr(callee)
    else {
        return None;
    };
    if m_name != "parse" {
        return None;
    }
    let ns_id = *ns_id;
    let Expr::Ident(ns) = ctx.ast.get_expr(ns_id) else {
        return None;
    };
    if ns != "JSON" {
        return None;
    }
    // the kernels only read the text
    let text_read = args.first().map(|&text| {
        let op = ctx.lower_expr(text);
        ctx.box_for_read(text, op)
    });
    let arg = match &text_read {
        Some(b) => b.op,
        None => {
            let v = ctx.f.append_inst(
                ctx.cur_block,
                InstKind::BoxAny(5, Operand::ConstI64(0)),
                Type::Any,
                None,
            );
            Operand::Value(v)
        }
    };
    let (kernel, argv) = match args.get(1) {
        Some(&rev) => {
            let op = ctx.lower_expr(rev);
            let rev_arg = ctx.box_to_any_from_expr(rev, op);
            (ctx.intrinsics.json_parse_reviver, vec![arg, rev_arg])
        }
        None => (ctx.intrinsics.json_parse_any, vec![arg]),
    };
    for &extra in args.iter().skip(2) {
        let op = ctx.lower_expr(extra);
        ctx.release_owned_temp(extra, &op);
    }
    let out = ctx
        .f
        .append_inst(ctx.cur_block, InstKind::call(kernel, argv), Type::Any, None);
    ctx.check_kernel();
    if let Some(b) = text_read {
        ctx.release_read_box(b);
    }
    Some(Operand::Value(out))
}
