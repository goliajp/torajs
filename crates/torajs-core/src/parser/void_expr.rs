//! `void <expr>` — ES §13.5.2. Split out of `expr_prec.rs` (r443):
//! that file is at its size cap, so growing it in place was not
//! available (the delete_expr sibling precedent).

use std::collections::HashSet;

use super::Parser;
use crate::ast::globalthis_member::binds_anywhere;
use crate::ast::{Ast, Expr, ExprId};
use crate::lexer::Token;

impl Parser<'_> {
    /// V3-18 m1.h.30 — `void <expr>` evaluates expr (for side
    /// effects) then yields `undefined`. Desugars to
    /// `Expr::Sequence { left: <expr>, right: Expr::Ident
    /// ("undefined") }` so `void 0` is the same value as the
    /// `undefined` Ident wherever no declaration binds that name (see
    /// `settle_shadowed_voids` for programs that do): Type::Undefined at check
    /// time (binop undef-id hints fire), ConstPtrNull at SSA.
    /// RC-4 F1b-1: the earlier String("undefined") stand-in
    /// made `x !== void 0` a *content* compare (str_eq) — a
    /// real "undefined" string compared equal to the undefined
    /// literal, and a null-slot Str operand SIGSEGV'd inside
    /// str_eq (test262 S15.5.4.10 family).
    pub(super) fn parse_void_expr(&mut self) -> Result<ExprId, String> {
        debug_assert!(matches!(self.peek(), Token::Void));
        self.pos += 1;
        let inner = self.parse_unary()?;
        // RFC 20260713-array-proto-residual blade 5 — a pure
        // literal operand folds to the plain `undefined` ident
        // (ES §13.5.2 evaluates then discards; literals have no
        // effects). The Sequence wrapper defeated every
        // undefined-shape probe downstream (any-literal pack /
        // let-binding lanes tagged `void 0` as null — printed
        // "null", typeof "object"). Effectful operands keep the
        // Sequence (evaluation order preserved).
        if matches!(
            self.ast.get_expr(inner),
            Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null
        ) || matches!(self.ast.get_expr(inner), Expr::Ident(n) if n == "undefined")
        {
            let id = self.ast.add_expr(Expr::Ident("undefined".into()));
            // The fold erases the `void`, but an assignment TARGET
            // must still see it (§13.15.1 — invalid
            // AssignmentTargetType is a parse-time SyntaxError,
            // while `undefined = x` fails at runtime).
            self.invalid_target_ids.insert(id.0);
            return Ok(id);
        }
        let undef = self.ast.add_expr(Expr::Ident("undefined".into()));
        // recorded so `settle_shadowed_voids` can tell this ident from a
        // user-written `undefined`; it never is an assignment target itself
        self.invalid_target_ids.insert(undef.0);
        Ok(self.ast.add_expr(Expr::Sequence {
            left: inner,
            right: undef,
        }))
    }
}

/// The `undefined` a `void` yields is the value, not a name lookup: once
/// any declaration in the program binds `undefined`, every `undefined`
/// ident the parser minted for a `void` (the ids in `marked` that are
/// such idents) becomes an unnamed undefined slot, which no local can
/// capture (§13.5.2). Runs after the whole file is parsed, since the
/// binding may be hoisted from after the `void`.
pub(super) fn settle_shadowed_voids(ast: &mut Ast, marked: &HashSet<u32>) {
    let voids: Vec<u32> = marked
        .iter()
        .copied()
        .filter(|&id| matches!(ast.get_expr(ExprId(id)), Expr::Ident(n) if n == "undefined"))
        .collect();
    if voids.is_empty() || !binds_anywhere(ast, "undefined") {
        return;
    }
    for id in voids {
        ast.exprs[id as usize] = Expr::UndefSlot(crate::ast::type_ann::kw::UNDEFINED.to_string());
    }
}

#[cfg(test)]
mod tests {
    use crate::ast::Expr;

    fn shapes(src: &str) -> (usize, usize) {
        let tokens = crate::lexer::tokenize(src).unwrap();
        let ast = super::super::parse(src, &tokens).unwrap();
        let idents = ast
            .exprs
            .iter()
            .filter(|e| matches!(e, Expr::Ident(n) if n == "undefined"))
            .count();
        let slots = ast
            .exprs
            .iter()
            .filter(|e| matches!(e, Expr::UndefSlot(n) if n == "undefined"))
            .count();
        (idents, slots)
    }

    #[test]
    fn void_under_an_undefined_param_is_a_slot() {
        assert_eq!(
            shapes("function f(undefined: any) { return void 0; }"),
            (0, 1)
        );
    }

    #[test]
    fn void_without_the_binding_stays_an_ident() {
        assert_eq!(shapes("function f(x: any) { return void 0; }"), (1, 0));
    }
}
