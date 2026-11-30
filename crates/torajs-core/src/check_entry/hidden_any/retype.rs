//! The rewrites a round applies to the program it checks next: a
//! binding, a function's return or an object literal field's value
//! spelled `any`.

use std::collections::HashSet;

use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Stmt};

/// Spell `<value> as any` for each object literal field value in
/// `vals` that is still the field's value. The field may be stored a
/// value of another kind later, which the store keeps as is, and its
/// slot takes the kind of the value it is initialized with. A namespace
/// object's field has no slot of its own: it reads its binding on every
/// access and is never stored, and the lowering finds the binding off
/// the field's own `Ident`.
pub(super) fn spell_fields_any(r: &mut Ast, vals: &HashSet<ExprId>) {
    for i in 0..r.exprs.len() {
        let Expr::ObjectLit { fields } = &r.exprs[i] else {
            continue;
        };
        let hits: Vec<(usize, ExprId)> = (fields.iter().enumerate())
            .filter(|(_, (_, v))| vals.contains(v) && !r.ns_binding_fields.contains(v))
            .map(|(j, (_, v))| (j, *v))
            .collect();
        for (j, v) in hits {
            let span = r.expr_spans[v.0 as usize];
            let w = r.add_expr(Expr::As {
                expr: v,
                ty_ann: kw::any(),
            });
            r.set_expr_span(w, span);
            if let Expr::ObjectLit { fields } = &mut r.exprs[i] {
                fields[j].1 = w;
            }
        }
    }
}

/// Annotate `any` every `let` / `const` whose initializer is in
/// `inits`. Such a binding can be handed a value of any kind at run
/// time, and an assignment stores it as is; the annotation gives it the
/// boxed slot every `any` binding has, in the checker and the lowering
/// alike.
pub(super) fn retype_any(stmts: &mut [Stmt], inits: &HashSet<ExprId>) {
    let mut stack: Vec<&mut Stmt> = stmts.iter_mut().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::LetDecl { init, type_ann, .. } = s
            && inits.contains(init)
        {
            *type_ann = Some(kw::any());
        }
        crate::ast_closure_param_tag_retag::push_child_stmts_mut(s, &mut stack);
    }
}

/// Annotate `any` the return of every function in `fns`. It may hand
/// back a value of any kind, which a `return` hands back as is.
pub(super) fn retype_returns_any(stmts: &mut [Stmt], fns: &HashSet<String>) {
    let mut stack: Vec<&mut Stmt> = stmts.iter_mut().collect();
    while let Some(s) = stack.pop() {
        if let Stmt::FnDecl {
            name, return_type, ..
        } = s
            && fns.contains(name)
        {
            *return_type = Some(kw::any());
        }
        crate::ast_closure_param_tag_retag::push_child_stmts_mut(s, &mut stack);
    }
}
