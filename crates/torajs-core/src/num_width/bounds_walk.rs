//! The guard-dominated bounds proof, riding along the constraint
//! walk. `walk.rs` answers what each node contributes to the width
//! fixpoint; this answers which `(i, xs)` pairs stand while it does,
//! and therefore which index reads come out proven in-bounds.
//!
//! It lives on this walk rather than beside it because the element
//! width and the proof have to be one judgment — see the
//! `index_read_proven` field on `WidthTable`, and
//! [`crate::ssa_lower_bounds_proven`] for what a pair is and what
//! taints one.

use super::{Analysis, Scope};
use crate::ast::{Expr, ExprId, Stmt};

impl Analysis<'_> {
    /// A `while`, `do`-`while` or `for` loop. Its test runs once per
    /// pass but before the guard it establishes holds, so a write in
    /// it is walked as its own unguarded loop.
    pub(super) fn walk_loop(&mut self, s: &Stmt, scope: &Scope) {
        let test = |a: &mut Self, c: ExprId| a.mag_loop(None, scope, |a| a.walk_expr(c, scope));
        match s {
            Stmt::While { cond, body } => {
                test(self, *cond);
                self.mag_loop(Some(*cond), scope, |a| {
                    a.bounds_guarded(Some(*cond), &|_: &str| false, body, |a| {
                        a.walk_stmt(body, scope)
                    })
                });
            }
            // A do-while's guard runs AFTER the body, so the first
            // iteration is unguarded — no pair, whatever the
            // condition spells. Lowering agrees by never pushing one.
            Stmt::DoWhile { body, cond } => {
                test(self, *cond);
                self.mag_loop(Some(*cond), scope, |a| a.walk_stmt(body, scope));
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                if let Some(i) = init {
                    self.walk_stmt(i, scope);
                }
                if let Some(c) = cond {
                    test(self, *c);
                }
                // The step is walked first, outside the window — the
                // lowerer likewise lowers it after the pop, so its
                // `i` write never taints the body.
                // a counter the loop's own `let` binds is a fresh
                // binding per activation, out of every other code's reach
                let owns = |n: &str| matches!(init.as_deref(), Some(Stmt::LetDecl { name, is_var: false, .. }) if name == n);
                self.mag_loop(*cond, scope, |a| {
                    if let Some(st) = step {
                        a.walk_expr(*st, scope);
                    }
                    a.bounds_guarded(*cond, &owns, body, |a| a.walk_stmt(body, scope));
                });
            }
            _ => unreachable!("walk_loop takes a while, do-while or for"),
        }
    }

    /// Walk something with the pair `cond` proves — if it proves one
    /// — standing, then drop it again. The third component is the
    /// lower half of the proof ([`super::bounds_lower`]): whether the
    /// counter is also provably non-negative here, which the elision
    /// does not need and the element width does.
    pub(super) fn bounds_guarded(
        &mut self,
        cond: Option<ExprId>,
        loop_owns: &dyn Fn(&str) -> bool,
        body: &Stmt,
        inner: impl FnOnce(&mut Self),
    ) {
        let ast = self.ast;
        let settled = cond.is_some_and(|c| self.lower_settled.contains(&c));
        let pair = cond
            .and_then(|c| crate::ssa_lower_bounds_proven::guard_pair(ast, c))
            .map(|(i, xs)| {
                let census = self.census();
                let exempt = census.exempt(&i, &xs, loop_owns(&i));
                GuardPair {
                    i,
                    xs,
                    settled,
                    exempt,
                }
            });
        if let Some(p) = pair.clone() {
            self.bounds_stack.push(p);
        }
        // a body that is one statement is a sequence of one: it gets
        // the same eviction a statement of a block gets
        if !matches!(body, Stmt::Block(_) | Stmt::Multi(_)) {
            self.bounds_evict(body);
        }
        inner(self);
        if let Some(p) = pair {
            self.bounds_stack.retain(|q| *q != p);
        }
    }

    fn census(&self) -> &super::bounds_evict::Census {
        self.bounds_census
            .get_or_init(|| super::bounds_evict::Census::of(self.ast, self.expr_types))
    }

    /// Drop every pair this statement may break, before it is walked —
    /// the eviction is positional within a sequence, so a read after
    /// the statement is no longer admitted while one before it still
    /// is.
    pub(super) fn bounds_evict(&mut self, s: &Stmt) {
        if self.bounds_stack.is_empty() {
            return;
        }
        let (ast, types) = (self.ast, self.expr_types);
        let census = self
            .bounds_census
            .get_or_init(|| super::bounds_evict::Census::of(ast, types));
        self.bounds_stack.retain(|p| {
            if p.exempt {
                return !crate::ssa_lower_bounds_proven::stmt_taints(ast, s, &p.i, &p.xs);
            }
            let cx = super::bounds_evict::Ctx {
                ast,
                types,
                i: &p.i,
                xs: &p.xs,
                grows: true,
            };
            census.stmt_inert(&cx, s)
        });
    }

    /// Record `obj[index]` as proven when it is exactly the `xs[i]`
    /// of a standing pair. Answers whether the pair that admitted it
    /// settles BOTH ends — the element seed's question, which the
    /// elision's is not (module doc on [`super::bounds_lower`]).
    pub(super) fn bounds_record(&mut self, eid: ExprId, obj: ExprId, index: ExprId) -> bool {
        if self.bounds_stack.is_empty() {
            return false;
        }
        let ast = self.ast;
        let Expr::Ident(xs) = ast.get_expr(obj) else {
            return false;
        };
        let Expr::Ident(i) = ast.get_expr(index) else {
            return false;
        };
        let mut both = false;
        let mut any = false;
        for p in &self.bounds_stack {
            if p.i == *i && p.xs == *xs {
                any = true;
                both |= p.settled;
            }
        }
        if any {
            self.proven_reads.insert(eid);
        }
        if both {
            self.settled_reads.insert(eid);
        }
        both
    }

    /// `xs.charCodeAt(i)` on a string under a standing pair that
    /// settles both ends: the index is inside `[0, length)`, so the
    /// code unit exists and the call never answers NaN (§22.1.3.2
    /// step 5). `width.rs` asks it for the value's width and
    /// `walk.rs` to record the call for lowering; both read the same
    /// stack within the same statement, so they agree.
    pub(super) fn char_code_in_bounds(&self, callee: ExprId, args: &[ExprId]) -> bool {
        if self.bounds_stack.is_empty() || args.len() != 1 {
            return false;
        }
        let ast = self.ast;
        let Expr::Member { obj, name } = ast.get_expr(callee) else {
            return false;
        };
        if name != "charCodeAt"
            || !matches!(self.expr_types.get(obj), Some(crate::check::Type::String))
        {
            return false;
        }
        let Expr::Ident(xs) = ast.get_expr(*obj) else {
            return false;
        };
        let Expr::Ident(i) = ast.get_expr(args[0]) else {
            return false;
        };
        self.bounds_stack
            .iter()
            .any(|p| p.settled && p.i == *i && p.xs == *xs)
    }
}

/// One `i < xs.length` guard standing at the walk's current point.
#[derive(Clone, PartialEq)]
pub(super) struct GuardPair {
    pub(super) i: String,
    pub(super) xs: String,
    /// The counter is also provably a non-negative integer
    /// ([`super::bounds_lower`]): the read never goes out of bounds
    /// at either end.
    pub(super) settled: bool,
    /// Only the statement text can break this pair
    /// ([`super::bounds_evict`]).
    pub(super) exempt: bool,
}
