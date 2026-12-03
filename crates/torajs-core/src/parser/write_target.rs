//! What an assignment or an update writes to: the §13.15.1 / §13.4.1
//! AssignmentTargetType early errors every assignment and update form
//! asks of its target, and the re-read of the target a compound form
//! desugars into.
//!
//! A TypeScript assertion around a target (`(x as T) = v`, `<T>x += 1`,
//! `x!++`, `[x as any] = src`) is no target of its own: tsc reads the
//! reference under the `as` / `<T>` / `!` layers as the target and emits
//! the bare reference, so the write lands in `x`. Anything else under
//! the layers is judged as the bare operand would be (`(f() as any) = 1`
//! is the call's early error), except an array / object literal: under
//! an assertion it is no destructuring pattern, so it stays wrapped and
//! the checker refuses it as before.
//!
//! The assertion only changes how the written value is typed. The
//! target is recorded in `Ast::asserted_targets` with the outermost
//! asserted type (`!` layers are transparent), and the checker checks
//! the value against that type as tsc does: `(k as number) = "s"` is a
//! type error whatever `k` is. A value that passes and fits a name's own
//! type is written as typed; one that does not fit it is held as `any`
//! (§13.15.2 converts nothing), and so is the number an update `(k as
//! any)++` steps a mutable `let` / `var` or a `string` or `boolean`
//! parameter to, and a `string` or `boolean` property steps through an
//! `any` receiver; the same update of a `const` is ToNumeric, then the
//! TypeError. Two TypeScript forms are not written yet, and the checker
//! refuses them: a property or an element given a value that does not
//! fit the field's or the element's type (a typed field or element slot
//! has no lane that holds a value of another type), and the same update
//! of any other property, an element, or a parameter of another type.

use super::*;
use crate::ast::type_ann::marker;

#[cfg(test)]
mod tests;

impl Parser<'_> {
    /// The reference under the assertion layers of an assignment's
    /// `target` (`target` itself when it is no assertion or wraps an
    /// array / object literal), recorded with the asserted type.
    pub(super) fn peel_write_target(&mut self, target: ExprId) -> ExprId {
        let (inner, view) = self.peel_asserted_target(target);
        if let Some(view) = view {
            self.ast.asserted_targets.insert(inner, view);
        }
        inner
    }

    /// The operand an update `++` / `--` writes: the reference under
    /// the assertion layers of `target`, refused unless it is simple,
    /// and recorded with the asserted type.
    pub(super) fn update_target(&mut self, target: ExprId) -> Result<ExprId, String> {
        let (target, view) = self.peel_asserted_target(target);
        self.reject_invalid_assignment_target(target)?;
        self.reject_invalid_update_target(target)?;
        if let Some(view) = view {
            self.ast.asserted_targets.insert(target, view);
        }
        Ok(target)
    }

    /// The operand under the `as` / `!` layers of `target` and the
    /// outermost asserted type; `target` itself when it is no assertion
    /// or wraps an array / object literal.
    fn peel_asserted_target(&self, target: ExprId) -> (ExprId, Option<String>) {
        let (mut inner, mut view) = (target, None);
        while let Expr::As { expr, ty_ann } = self.ast.get_expr(inner) {
            if view.is_none() && !marker::is_nonnull(ty_ann) {
                view = Some(ty_ann.trim().to_string());
            }
            inner = *expr;
        }
        match self.ast.get_expr(inner) {
            Expr::Array(_) | Expr::ObjectLit { .. } => (target, None),
            _ => (inner, view),
        }
    }

    /// §13.15.1 / §13.4.2-5 AssignmentTargetType early errors —
    /// every assignment / update form (`=`, compounds, `++`/`--`)
    /// routes its target through here.
    ///
    /// - A YieldExpression target (`(yield) = v`, `(yield)++`) is a
    ///   SyntaxError at parse time. After hoisting the yield reads
    ///   back as a `__yx_` temp, so a target that IS the temp ident
    ///   can only come from a parenthesized yield in target position
    ///   (`__yx_` is the reserved desugar namespace, same assumption
    ///   `expr_yield_temps` already makes).
    /// - A CallExpression target (`f() = v`, `import(x)++` — the
    ///   ImportCall rewrites to a `Promise.resolve(...)` Call) has
    ///   AssignmentTargetType invalid (rotation 288: the
    ///   statement-position ImportCall dispatch exposed 15 test262
    ///   negatives that previously "passed" on an unrelated parse
    ///   error).
    /// - An `eval` / `arguments` target has AssignmentTargetType
    ///   invalid in strict code (§13.1.3), which is the one arm that
    ///   depends on strictness: the same name READ is legal in the
    ///   strictest module there is, and in sloppy code writing it is
    ///   legal too. Strict by goal is deferred to the prelude gate,
    ///   the shape every strict-refused name already uses.
    pub(super) fn reject_invalid_assignment_target(
        &mut self,
        target: ExprId,
    ) -> Result<(), String> {
        // Classified before anything is recorded: the goal half needs
        // `&mut self`, and the scrutinee's borrow of the arena runs to
        // the end of the match.
        let strict_only = match self.ast.get_expr(target) {
            Expr::Ident(n) if n.starts_with("__yx_") => {
                return Err(format!(
                    "`yield` is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            // §13.3.12.1 — `new.target`'s AssignmentTargetType is
            // invalid. Rejected here at parse time; a later pass gives
            // a plain function's read a parameter to stand in for it.
            Expr::NewTarget => {
                return Err(format!(
                    "`new.target` is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            // §13.15.1 — `this`'s AssignmentTargetType is invalid, so
            // `this = 1` is an EARLY error, not a runtime one. The
            // distinction matters and test262 asserts it
            // (`negative: phase: parse`): `const x = 1; x = 2` has a
            // SIMPLE target and is §6.2.5.6's runtime TypeError,
            // while this one never reaches evaluation at all.
            //
            // It used to be caught further down by accident — the
            // module-level `this` desugars to an immutable binding
            // named `__module_this`, and the checker refused writes
            // to any immutable binding outright. Once that refusal
            // became band B (a warning plus a runtime throw, which is
            // right for a `const`), the three cases asserting the
            // parse phase started failing. The accident is now a
            // rule, in the place the rule belongs.
            Expr::This => {
                return Err(format!(
                    "`this` is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            Expr::Call { .. } | Expr::OptCall { .. } => {
                return Err(format!(
                    "a call expression is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            // A comma expression, or an EFFECTFUL `void <expr>` (the
            // fold keeps the Sequence shape for those) — invalid
            // AssignmentTargetType either way.
            Expr::Sequence { .. } => {
                return Err(format!(
                    "expression is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            // The folded `void <literal>` — the plain `undefined`
            // ident everywhere EXCEPT as an assignment target, where
            // the erased `void` still decides (§13.15.1).
            Expr::Ident(n) if n == "undefined" && self.invalid_target_ids.contains(&target.0) => {
                return Err(format!(
                    "`void` expression is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            Expr::ObjectLit { .. } | Expr::Array(_)
                if self.invalid_target_ids.contains(&target.0) =>
            {
                return Err(format!(
                    "a parenthesized literal is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            // An OptionalExpression's AssignmentTargetType is invalid
            // wherever the `?.` sits in the chain (`a?.b = 1`,
            // `a?.b.c += 1`, `(a?.b as any) = 1`).
            _ if self.in_optional_chain(target) => {
                return Err(format!(
                    "an optional chain is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
            Expr::Ident(n) if n == "eval" || n == "arguments" => n.clone(),
            _ => return Ok(()),
        };
        if self.in_strict_fn {
            return Err(format!(
                "`{strict_only}` is not a valid assignment target in strict code at {} (ES §13.1.3)",
                self.at()
            ));
        }
        self.record_strict_goal_site(&strict_only);
        Ok(())
    }

    /// §13.4.1 early error — an UpdateExpression's operand must have
    /// simple AssignmentTargetType: an identifier reference or a
    /// property access (`x`, `o.f`, `a[i]`, parenthesized or not). A
    /// literal, a call, an operator expression, an optional chain
    /// (§13.4 forbids `a?.b++`) is a SyntaxError at parse time. The
    /// prefix form desugared to `x = x + 1` until rotation 626 and
    /// took its reject from the compound clone's own refusal; both
    /// forms are one node now and ask this once, after the
    /// assignment-target check the two share.
    pub(super) fn reject_invalid_update_target(&self, target: ExprId) -> Result<(), String> {
        match self.ast.get_expr(target) {
            Expr::Ident(_) | Expr::UndefSlot(_) | Expr::Member { .. } | Expr::Index { .. } => {
                Ok(())
            }
            _ => Err(format!(
                "expression is not a valid update target at {} (ES §13.4.1)",
                self.at()
            )),
        }
    }

    /// Whether `target` is an optional chain, or a member / element /
    /// call continuation of one that no parentheses end (§13.3.9:
    /// `(a?.b).c` and `(a?.()).c` are member accesses of a
    /// parenthesized expression).
    pub(super) fn in_optional_chain(&self, target: ExprId) -> bool {
        let mut link = target;
        loop {
            if link != target && self.ast.optchain.paren.contains(&link) {
                return false;
            }
            match self.ast.get_expr(link) {
                Expr::OptChain { .. } | Expr::OptIndex { .. } | Expr::OptCall { .. } => {
                    return true;
                }
                Expr::Member { obj, .. } | Expr::Index { obj, .. } => link = *obj,
                Expr::Call { callee, .. } => link = *callee,
                _ => return false,
            }
        }
    }

    /// Compound assign desugar helper: produce a fresh `ExprId` that
    /// references the same identifier/member/index as `eid`. We can
    /// share scalar/binop sub-trees, but the LHS appears twice in the
    /// desugared `x = x + v`, and treating it as a literal share would
    /// confuse downstream passes that index by ExprId. So make a
    /// fresh top-level node — for the shapes the parser produces here
    /// (`Ident`, `Member`, `Index`) the read is side-effect-free.
    ///
    /// Those three shapes are also exactly §13.15.1's simple
    /// AssignmentTargetType, which every caller of this helper
    /// requires: a compound / logical / bitwise assignment and the
    /// prefix `++` / `--` all read the target before writing it, and
    /// none of them may destructure. So anything else here is the
    /// early Syntax Error the spec names — `1 += 1`, `"s" += "t"`,
    /// `a++ += 1`, `++1` — reported at parse phase where it belongs
    /// rather than crashing the compiler.
    /// (`reject_invalid_assignment_target` runs first and owns the
    /// shapes that are invalid for PLAIN `=` too, which this helper
    /// never sees: a call, a comma expression, `yield`, `void`.)
    pub(super) fn clone_expr_for_compound(&mut self, eid: ExprId) -> Result<ExprId, String> {
        let cloned = match self.ast.get_expr(eid) {
            Expr::Ident(name) => Expr::Ident(name.clone()),
            Expr::Member { obj, name } => Expr::Member {
                obj: *obj,
                name: name.clone(),
            },
            Expr::Index { obj, index } => Expr::Index {
                obj: *obj,
                index: *index,
            },
            _ => {
                return Err(format!(
                    "expression is not a valid assignment target at {} (ES §13.15.1)",
                    self.at()
                ));
            }
        };
        Ok(self.ast.add_expr(cloned))
    }
}
