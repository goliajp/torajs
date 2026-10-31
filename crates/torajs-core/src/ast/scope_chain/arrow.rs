use super::super::{Ast, Expr, ExprId, Stmt};
use super::fn_names;

/// What a function expression's body list sits inside: the frames
/// around it (`around`, from [`super::chains_by_arrow`]), its self-name, its
/// parameters and its body's `var`s.
pub(in crate::ast) fn arrow_frames(
    ast: &Ast,
    around: Option<&Vec<String>>,
    eid: ExprId,
    body: &[Stmt],
) -> Vec<String> {
    let mut out = around.cloned().unwrap_or_default();
    out.extend(ast.fn_expr_self_names.get(&eid).cloned());
    if let Expr::ArrowFn { params, .. } = &ast.exprs[eid.0 as usize] {
        fn_names(params, body, &mut out);
    }
    out
}
