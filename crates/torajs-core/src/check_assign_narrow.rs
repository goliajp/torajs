//! Straight-line assignment narrowing (ut3 — `let b: string | null =
//! null; b = "x"; b.length`).
//!
//! TS control-flow analysis narrows a union-typed binding to the
//! assigned value's type after an assignment. The checker's V3-18
//! narrow machinery only fired on guard shapes (`if (b !== null)`),
//! so a straight-line assign left the binding `Nullable<T>` and every
//! subsequent member/arith use was rejected. This module is the
//! conservative basic-block subset of the TS behavior:
//!
//! - A narrow is only minted by a STATEMENT-level `Ident = value`
//!   assign (`check_stmt`'s `Stmt::Expr(Assign)` path via
//!   `check_assign_ident`); an assign buried in a ternary arm or a
//!   short-circuit rhs never narrows (it may not execute).
//! - Assigning `null` (or any non-narrowable value) restores the
//!   declared type immediately — the following uses see `Nullable<T>`
//!   again.
//! - Every compound-statement boundary flushes the ledger (restores
//!   every narrowed binding to its declared type): branch joins
//!   (if/switch/try segment ends), loop back-edges (while/for/for-of
//!   entry + exit), and fn-body entry. A narrow therefore never
//!   outlives the straight-line segment that established it — the
//!   checker stays sound without a fixpoint CFA.
//!
//! The ledger stores the DECLARED type so `check_assign_ident` can
//! validate later assigns against the union (`b = null` after
//! `b = "x"` is legal — the narrow must not shrink the assignable
//! surface), and so a flush restores the true declared type rather
//! than a stacked narrow.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Nullish, Type};
use crate::check_assignable::is_assignable_to_resolved;

impl Checker {
    /// The declared (pre-narrow) type of `name` — the ledger entry
    /// when the binding is currently narrowed, else the guard's declared
    /// type, else the type its first null narrow replaced, the live
    /// binding type otherwise.
    ///
    /// Two faces need it. Assignability, because a narrow must not
    /// shrink what the binding may be assigned (`b = null` after
    /// `b = "x"` is legal). And the null GUARD, because a narrow does
    /// not remove the declared possibility of being null either — the
    /// guard is asking about the binding, not about this segment's
    /// belief about it. `collect_null_narrow` used to ask the live
    /// type, so once a straight-line assign had narrowed the binding
    /// the cond no longer looked nullable and no narrow was collected
    /// at all: harmless for `if (x !== null)`, whose then-branch runs
    /// on the surviving narrow, and fatal for `if (x === null) {}
    /// else { x.f }`, because the flush at the end of the then-branch
    /// restores the union and the else-branch has nothing to restore
    /// it FROM. `q = {x: 1}; if (q === null) {} else { q.x }` was
    /// refused outright — a program with no null in it anywhere.
    pub(crate) fn assign_declared_ty(&self, name: &str, live_ty: &Type) -> Type {
        self.narrows
            .assign
            .get(name)
            .or_else(|| self.guard_declared(name))
            .cloned()
            .or_else(|| self.lookup(name)?.null_declared)
            .unwrap_or_else(|| live_ty.clone())
    }

    /// Statement-level `name = value` narrowing hook. A non-null
    /// value assignable to the Nullable's inner type narrows the
    /// binding to the inner type, a nullish or nullable one to the
    /// members it may hold; anything else restores the declared type.
    /// No-op for non-Nullable declared types.
    pub(crate) fn apply_assign_narrow(&mut self, name: &str, value_ty: &Type) {
        let Some(live) = self.lookup(name) else {
            return;
        };
        let declared = self.assign_declared_ty(name, &live.ty);
        let Type::Nullable(inner, admits) = declared.clone() else {
            return;
        };
        let held = Nullish::held_by(value_ty);
        let fewer = held
            .and_then(|h| admits.meet(h))
            .filter(|left| *left != admits);
        let narrowable = !matches!(
            value_ty,
            Type::Null | Type::Undefined | Type::Nullable(_, _) | Type::Void | Type::Any
        ) && is_assignable_to_resolved(
            &inner,
            value_ty,
            &self.class_structs,
            &self.aliases,
            &self.generic_alias_decls,
        );
        // inside a guarded region (`check_assigns_to`) the guard's
        // narrow is the binding's state until a write retires it
        let guarded =
            !self.narrows.assign.contains_key(name) && self.guard_declared(name).is_some();
        if narrowable {
            if guarded && !matches!(live.ty, Type::Nullable(_, _)) {
                return;
            }
            self.apply_narrow(name, (*inner).clone());
            self.narrows
                .assign
                .entry(name.to_string())
                .or_insert(declared);
        } else if let Some(left) = fewer {
            self.apply_narrow(name, Type::Nullable(inner, left));
            if !guarded {
                self.narrows
                    .assign
                    .entry(name.to_string())
                    .or_insert(declared);
            }
        } else if let Some(d) = self.narrows.assign.remove(name) {
            self.apply_narrow(name, d);
        } else if guarded {
            self.apply_narrow(name, declared);
        }
    }

    /// The declaration-position twin of [`Self::apply_assign_narrow`].
    /// `let x: T | null = v` narrows for the same reason `x = v`
    /// does — control-flow analysis reads an initializer as the
    /// binding's first assignment, and execution is at least as
    /// certain here as at a statement-level assign.
    ///
    /// It is not a nicety. `desugar_uninit_let` splices a follow-up
    /// write back ONTO its declaration, which moves that assignment
    /// out of the statement position the assign hook watches — so
    /// without this, two spellings of one program disagreed:
    /// `let c: C; log(c); c = new C()` narrowed, because the read
    /// made the splice decline and left a statement to see, while
    /// `let c: C | undefined; c = new C()` did not, and only the
    /// second was refused at `c.pub`.
    ///
    /// Everything it needs was settled first, which is why this
    /// arrives after three other cuts rather than with them: the
    /// narrow may not leave the binding's lane
    /// (`narrow_within_lane`), the guard has to keep asking the
    /// declared type once a narrow exists (`assign_declared_ty`), and
    /// a handler inferred from the declaration has to be admitted
    /// against the narrowed value (`handler_param_admits`). Landed on
    /// its own, this change reached all three as failures.
    ///
    /// A declaration with no initializer is unaffected: the `Uninit`
    /// sentinel types as `Undefined`, one of the values the shared
    /// hook refuses to narrow on, so `let x: T;` keeps its union and
    /// keeps reading undefined.
    pub(crate) fn apply_decl_narrow(&mut self, ast: &Ast, name: &str, init: ExprId) {
        if matches!(ast.get_expr(init), Expr::Uninit) {
            return;
        }
        self.union_decl_narrow(ast, name, init);
        let Some(ty) = self.expr_types.get(&init).cloned() else {
            return;
        };
        self.apply_assign_narrow(name, &ty);
    }

    /// Demote-only arm for EXPRESSION-level assigns (ternary arm /
    /// sequence / short-circuit rhs — paths that may not execute):
    /// a possibly-null value kills an existing narrow immediately,
    /// but a non-null value never mints one (that stays exclusive
    /// to the statement-level hook, where execution is certain).
    pub(crate) fn assign_narrow_demote(&mut self, name: &str, value_ty: &Type) {
        if matches!(
            value_ty,
            Type::Null | Type::Undefined | Type::Nullable(_, _) | Type::Void | Type::Any
        ) && let Some(d) = self
            .narrows
            .assign
            .remove(name)
            .or_else(|| self.guard_declared(name).cloned())
        {
            self.apply_narrow(name, d);
        }
    }

    /// Restore every assignment-narrowed binding to its declared
    /// type and clear the ledger. Called at compound-statement
    /// boundaries (see module doc). Every call site sits after the
    /// sub-structure's scope popped (or before a fn scope pushes),
    /// so the by-name restore always lands on the narrowed binding,
    /// never a shadow.
    /// The assignment narrows in force here: binding, live type and
    /// the declared type the ledger keeps, for [`Self::join_assign_narrows`].
    pub(crate) fn assign_narrow_state(&self) -> Vec<(String, Type, Type)> {
        let live = |n: &String| Some(self.lookup(n)?.ty.clone());
        let entries = self.narrows.assign.iter();
        entries
            .filter_map(|(n, d)| Some((n.clone(), live(n)?, d.clone())))
            .collect()
    }

    /// After an `if`, whose branches each flushed the ledger on the way
    /// out: a binding every branch that falls through (an absent else
    /// is the state before the `if`) left narrowed by assignment holds
    /// what any of them left it holding.
    pub(crate) fn join_assign_narrows(&mut self, ends: &[Vec<(String, Type, Type)>]) {
        let Some((first, rest)) = ends.split_first() else {
            return;
        };
        for (name, ty, declared) in first {
            let joined = rest.iter().try_fold(ty.clone(), |acc, end| {
                let (_, t, d) = end.iter().find(|e| e.0 == *name)?;
                (d == declared).then(|| join_live(&acc, t)).flatten()
            });
            // the flush put this binding (not a shadow) back to `declared`
            let back = self.lookup(name).is_some_and(|i| i.ty == *declared);
            if let Some(t) = joined.filter(|t| back && t != declared) {
                self.apply_narrow(name, t);
                self.narrows.assign.insert(name.clone(), declared.clone());
            }
        }
    }

    pub(crate) fn flush_assign_narrows(&mut self) {
        if self.narrows.assign.is_empty() {
            return;
        }
        let entries: Vec<(String, Type)> = self.narrows.assign.drain().collect();
        for (name, declared) in entries {
            self.restore_narrow(&name, declared);
        }
    }
}

/// What a binding narrowed to `a` on one path and `b` on another holds:
/// a nullable type takes the other side's members; None for two types
/// no single narrow covers.
fn join_live(a: &Type, b: &Type) -> Option<Type> {
    match (a, b) {
        (Type::Nullable(i, _), t) | (t, Type::Nullable(i, _)) if **i == *t => {
            Some(if a == t { b.clone() } else { a.clone() })
        }
        _ => a.join_members(b),
    }
}

/// The expression a null / truthiness guard tests. `(x = e) !== null`
/// and `while (x = e)` test the value just stored in `x`, so they narrow
/// `x` exactly as `x !== null` and `while (x)` do.
pub(crate) fn guard_operand(ast: &Ast, e: ExprId) -> &Expr {
    match ast.get_expr(e) {
        Expr::Assign { target, .. }
            if matches!(ast.get_expr(*target), Expr::Ident(_) | Expr::UndefSlot(_)) =>
        {
            ast.get_expr(*target)
        }
        other => other,
    }
}
