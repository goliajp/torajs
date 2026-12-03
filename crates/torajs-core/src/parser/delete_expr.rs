//! `delete <expr>` operand triage — ES §13.5.1.
//!
//! A property reference (obj.k / obj[k]) is the real delete; a bare
//! name is the strict-mode SyntaxError §13.5.1.1 (a module, or a `"use strict"` prologue);
//! an optional chain stays a loud boundary (spec deletes through it —
//! silently answering true would be wrong); every other operand is not
//! a Reference Record, so §13.5.1.2 step 2 evaluates it for its
//! effects and the result is `true` (`delete 42`, `delete foo()`,
//! `delete this` — all legal in strict code, and bun runs them).
//!
//! Split out of `expr_prec.rs` (2026-08-10): that file is a registered
//! size-debt entry, so growing it in place was not available.

use super::Parser;
use crate::ast::{Expr, ExprId};

/// A TS type assertion emits no code, so it cannot change whether the
/// operand is a Reference — `delete (x as any)` is `delete x`, which
/// bun confirms in both goals: a SyntaxError under strict (§13.5.1.1
/// reads through the assertion the same way it reads through parens),
/// and §13.5.1.2's own answer under sloppy. Without this, every arm
/// below saw an `As` node, and all three answers were wrong at once:
/// `delete (declared as any)` said true where the binding is
/// non-configurable, `delete (undeclared as any)` died at compile time
/// on an unknown identifier, and the strict early error never fired.
/// Assertions nest (`x as any as string`), so this strips to the end.
fn strip_type_assertions(p: &Parser<'_>, mut id: ExprId) -> ExprId {
    while let Expr::As { expr, .. } = p.ast.get_expr(id) {
        id = *expr;
    }
    id
}

impl Parser<'_> {
    /// Enters with `delete` already consumed. Parses the operand and
    /// routes it to the delete node, an early error, or the
    /// non-reference true-lane.
    pub(super) fn parse_delete_operand(&mut self) -> Result<crate::ast::ExprId, String> {
        // `void <literal>` folds to the plain `undefined` Ident in the
        // arena (expr_prec), so `delete void 0` and the user-written
        // `delete undefined` arrive here IDENTICAL. The §13.5.1.1
        // early error is a SYNTAX judgement, so the source form
        // decides: an operand that opens with `void` was never an
        // IdentifierReference, whatever it folded to.
        let opens_with_void = matches!(self.peek(), crate::lexer::Token::Void);
        let inner = self.parse_unary()?;
        let inner = strip_type_assertions(self, inner);
        // §13.5.1.1 early error — the operand must not be a private
        // reference (`delete o.#m`), however the receiver is shaped.
        // Parens are transparent in the arena, so the covered forms
        // land here too. A private name parses to its
        // `__priv_<cls>__<n>` mangling (member_name_after_dot), so
        // that prefix is the marker.
        if let Expr::Member { name, .. } = self.ast.get_expr(inner)
            && (name.starts_with("__priv_") || name.starts_with("__privu_"))
        {
            let bare = name.rsplit("__").next().unwrap_or(name);
            return Err(format!(
                "deleting the private name `#{bare}` is forbidden at {}",
                self.at()
            ));
        }
        match self.ast.get_expr(inner) {
            Expr::Member { .. } | Expr::Index { .. } => {
                Ok(self.ast.add_expr(Expr::Delete { expr: inner }))
            }
            // The folded `void <literal>` — not a Reference, answers
            // true (§13.5.1.2 step 2; the literal had no effects).
            Expr::Ident(n) if n == "undefined" && opens_with_void => {
                Ok(self.ast.add_expr(Expr::Bool(true)))
            }
            // §13.5.1.1 — `delete x` on an unqualified name is a
            // strict-goal-ONLY early error, and the goal bit is
            // stamped after parsing (`.cts` = CommonJS sloppy, the
            // bun mapping) — so the judgement moves to the prelude
            // gate (`ast::triage_delete_bare_names`, rotation 372):
            // strict keeps the SyntaxError, sloppy resolves the
            // §13.5.1.2 answer statically. The node parses plain.
            Expr::Ident(_) | Expr::UndefSlot(_) => {
                Ok(self.ast.add_expr(Expr::Delete { expr: inner }))
            }
            // Deleting through `?.` is a real delete guarded by the
            // nullish check (§13.5.1.2 step 3) — routing it to the
            // true-lane would silently skip the deletion.
            Expr::OptChain { .. } | Expr::OptIndex { .. } | Expr::OptCall { .. } => Err(format!(
                "`delete` through an optional chain is not supported yet at {}",
                self.at()
            )),
            // Pure literal operand: no effects to keep (the
            // `void <literal>` fold in expr_prec is the precedent).
            Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null => {
                Ok(self.ast.add_expr(Expr::Bool(true)))
            }
            // Non-reference operand — evaluate for effects, then the
            // result is `true` (same Sequence shape as the `void`
            // desugar).
            _ => {
                let t = self.ast.add_expr(Expr::Bool(true));
                Ok(self.ast.add_expr(Expr::Sequence {
                    left: inner,
                    right: t,
                }))
            }
        }
    }
}
