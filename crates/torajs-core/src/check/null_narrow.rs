//! Null narrowing across `if` / ternary guards: which binding a
//! condition narrows, and the narrow's application and restore.

use super::*;

impl Checker {
    /// A null-narrowing condition: `<ident> !== null`, `!== undefined`,
    /// `!= null`, a bare `<ident>` / `!<ident>`, or two of these joined
    /// by `&&` / `||`. Returns the binding, the type it narrows to, the
    /// polarity (true: the then-branch narrows, false: the else-branch)
    /// and the declared nullable type the narrow was taken from. A
    /// condition that rules out no member the binding admits narrows
    /// nothing.
    pub(crate) fn collect_null_narrow(
        &self,
        ast: &Ast,
        cond: ExprId,
    ) -> Option<(String, Type, bool, Type)> {
        let (name, gone, polarity) = self.null_test(ast, cond)?;
        let info = self.lookup(&name)?;
        // The DECLARED type, not the live one — see
        // `Checker::assign_declared_ty`; an earlier narrow that left the
        // binding nullable recorded it in `null_declared`
        let declared = (self.narrows.assign.get(&name))
            .or_else(|| self.guard_declared(&name))
            .or(info.null_declared.as_ref())
            .cloned()
            .unwrap_or_else(|| info.ty.clone());
        let Type::Nullable(inner, admits) = &declared else {
            return None;
        };
        if admits.without(gone) == Some(*admits) {
            return None;
        }
        // what the binding may still hold here: a live narrow (an
        // assignment, an earlier guard) has already ruled members out
        let holds = match &info.ty {
            Type::Nullable(_, live) => admits.meet(*live),
            _ => None,
        };
        // a guard that assigns the binding (`(x = e) !== null`) tests
        // the value just stored, which holds only the members `e` may
        let holds = match assigned_value(ast, cond, &name).and_then(|v| self.expr_types.get(&v)) {
            Some(Type::Nullable(_, stored)) => holds.and_then(|h| h.meet(*stored)),
            Some(t) => holds.and_then(|h| h.meet(Nullish::of_type(t)?)),
            None => holds,
        };
        let narrowed = match holds.and_then(|h| h.without(gone)) {
            Some(left) => Type::Nullable(inner.clone(), left),
            None => (**inner).clone(),
        };
        Some((name, narrowed, polarity, declared))
    }

    /// The binding a null test names, the nullish members it rules out
    /// on the narrowing side, and that side's polarity. Only a binding
    /// declared nullable is named.
    fn null_test(&self, ast: &Ast, cond: ExprId) -> Option<(String, Nullish, bool)> {
        // `a && b` is true only when both are, `a || b` false only when
        // both are: an operand's narrow on that side is the whole
        // condition's (`if (x === null || x.w < 2) return`), and two
        // operands testing one binding rule out what either does
        // (`x !== null && x !== undefined`), unless the right operand,
        // run after the left, writes the binding
        if let Expr::BinOp {
            op: op @ (BinOp::LAnd | BinOp::LOr),
            left,
            right,
        } = ast.get_expr(cond)
        {
            let side = *op == BinOp::LAnd;
            let from = |e| self.null_test(ast, e).filter(|n| n.2 == side);
            return match from(*left) {
                Some(l) if !crate::check_assigns_to::expr_writes(ast, *right, &l.0) => {
                    match from(*right) {
                        Some(r) if r.0 == l.0 => Some((l.0, l.1.join(r.1), side)),
                        _ => Some(l),
                    }
                }
                _ => from(*right),
            };
        }
        if let Expr::BinOp { op, left, right } = ast.get_expr(cond) {
            return self.eq_null_test(ast, op, *left, *right);
        }
        self.truthy_test(ast, cond)
    }

    /// `<ident> !== null` / `null !== <ident>`, the same against
    /// `undefined` (which parses as Ident("undefined")), and `===` for
    /// the inverse polarity. A strict test rules out the one member it
    /// names, a loose one both (§7.2.14 IsLooselyEqual: null ==
    /// undefined).
    fn eq_null_test(
        &self,
        ast: &Ast,
        op: &BinOp,
        left: ExprId,
        right: ExprId,
    ) -> Option<(String, Nullish, bool)> {
        let (polarity, loose) = eq_test(op)?;
        let (name, named) = match (
            crate::check_assign_narrow::guard_operand(ast, left),
            crate::check_assign_narrow::guard_operand(ast, right),
        ) {
            (Expr::Ident(n), Expr::Null) | (Expr::Null, Expr::Ident(n)) => {
                (n.clone(), Nullish::Null)
            }
            (Expr::Ident(a), Expr::Ident(b)) if b == "undefined" && a != "undefined" => {
                (a.clone(), Nullish::Undefined)
            }
            (Expr::Ident(a), Expr::Ident(b)) if a == "undefined" && b != "undefined" => {
                (b.clone(), Nullish::Undefined)
            }
            _ => return None,
        };
        let gone = if loose { Nullish::Both } else { named };
        self.declared_nullable(&name)
            .then_some((name, gone, polarity))
    }

    fn truthy_test(&self, ast: &Ast, cond: ExprId) -> Option<(String, Nullish, bool)> {
        // Truthiness: bare ident or `!ident`. Per §7.1.2 ToBoolean,
        // `null` and `undefined` are falsy, so `if (s) ...` narrows the
        // then-branch to T (or the else-branch via `!s`). For a number
        // the then-branch also excludes 0 and for a string "", which
        // only makes the value more constrained — it is still a valid
        // T, which is all the narrow promises.
        let (target, polarity) = match crate::check_assign_narrow::guard_operand(ast, cond) {
            Expr::Ident(n) => (n.clone(), true),
            Expr::Unary {
                op: crate::ast::UnaryOp::Not,
                expr,
            } => {
                if let Expr::Ident(n) = crate::check_assign_narrow::guard_operand(ast, *expr) {
                    (n.clone(), false)
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        self.declared_nullable(&target)
            .then_some((target, Nullish::Both, polarity))
    }

    fn declared_nullable(&self, name: &str) -> bool {
        self.lookup(name).is_some_and(|info| {
            matches!(self.assign_declared_ty(name, &info.ty), Type::Nullable(..))
        })
    }

    /// V3-18 wedge — narrow the binding `name` to `inner_ty`
    /// in the innermost scope that owns it; return the previous
    /// type so it can be restored after the narrowed branch.
    pub(crate) fn apply_narrow(&mut self, name: &str, inner_ty: Type) -> Option<Type> {
        for s in self.scopes.iter_mut().rev() {
            if let Some(info) = s.get_mut(name) {
                let prev = info.ty.clone();
                // A narrow may not move the binding out of the lane
                // its slot lives in — see `narrow_within_lane`.
                info.ty = crate::check::narrow_within_lane(&prev, inner_ty);
                // the first narrow that rules a member out records what
                // it replaced
                let fewer = match (&prev, &info.ty) {
                    (Type::Nullable(_, was), Type::Nullable(_, now)) => {
                        was != now && was.covers(*now)
                    }
                    (Type::Nullable(_, _), _) => true,
                    _ => false,
                };
                if fewer && info.null_declared.is_none() {
                    info.null_declared = Some(prev.clone());
                }
                return Some(prev);
            }
        }
        None
    }

    pub(crate) fn restore_narrow(&mut self, name: &str, prev_ty: Type) {
        for s in self.scopes.iter_mut().rev() {
            if let Some(info) = s.get_mut(name) {
                info.ty = prev_ty;
                return;
            }
        }
    }
}

/// An (in)equality's polarity (true for `!==` / `!=`, whose true side
/// is the one a nullish operand rules a value out on) and whether it is
/// loose.
pub(super) fn eq_test(op: &BinOp) -> Option<(bool, bool)> {
    match op {
        BinOp::Neq => Some((true, false)),
        BinOp::LooseNeq => Some((true, true)),
        BinOp::Eq => Some((false, false)),
        BinOp::LooseEq => Some((false, true)),
        _ => None,
    }
}

/// The value a condition stores into the binding `name` on its way to
/// testing it (`(x = e) !== null`, `while (x = e)`), if it does.
fn assigned_value(ast: &Ast, e: ExprId, name: &str) -> Option<ExprId> {
    match ast.get_expr(e) {
        Expr::Assign { target, value } if matches!(ast.get_expr(*target), Expr::Ident(n) if n == name) => {
            Some(*value)
        }
        Expr::BinOp { left, right, .. } => {
            assigned_value(ast, *left, name).or_else(|| assigned_value(ast, *right, name))
        }
        Expr::Unary { expr, .. } => assigned_value(ast, *expr, name),
        _ => None,
    }
}
