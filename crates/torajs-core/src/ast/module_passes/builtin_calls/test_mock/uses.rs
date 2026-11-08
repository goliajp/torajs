//! How a value of the `test` module is used where the program reads
//! it: only called, or read one of [`EXPORT_MEMBERS`] off and called.

use crate::ast::desugar_async_sm_this::{owns_this, reads_this};
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt, top_ref_sites};
use std::collections::{HashMap, HashSet};

/// The members of an export a program may read and call without
/// reaching a tracker: each one runs or declares a test or a hook.
/// Any other (`mock`, `bind`, `valueOf`, `hasOwnProperty`, ...) may hand
/// the value or a tracker on, or tell whether the tracker is there.
pub(super) const EXPORT_MEMBERS: [&str; 11] = [
    "skip",
    "todo",
    "only",
    "test",
    "it",
    "describe",
    "suite",
    "before",
    "after",
    "beforeEach",
    "afterEach",
];

/// Where each node sits in its parent, as far as the walk asks.
pub(super) struct Uses {
    /// A member access's receiver → the access.
    member_of: HashMap<ExprId, ExprId>,
    /// A call's callee → the call.
    call_of: HashMap<ExprId, ExprId>,
}

impl Uses {
    pub(super) fn of(ast: &Ast) -> Uses {
        let mut uses = Uses {
            member_of: HashMap::new(),
            call_of: HashMap::new(),
        };
        for (i, e) in ast.exprs.iter().enumerate() {
            match e {
                Expr::Member { obj, .. } => {
                    uses.member_of.insert(*obj, ExprId(i as u32));
                }
                Expr::Call { callee, .. } => {
                    uses.call_of.insert(*callee, ExprId(i as u32));
                }
                _ => {}
            }
        }
        uses
    }

    /// The member `name` read off `e`, when `e` is a receiver.
    fn member<'a>(&self, ast: &'a Ast, e: ExprId) -> Option<(ExprId, &'a str)> {
        let m = *self.member_of.get(&e)?;
        match ast.get_expr(m) {
            Expr::Member { name, .. } => Some((m, name.as_str())),
            _ => None,
        }
    }

    /// Whether the value at `e` is only called, directly or through
    /// [`EXPORT_MEMBERS`], with arguments that cannot hand the context on.
    pub(super) fn called_through(&self, ast: &Ast, mut e: ExprId) -> bool {
        loop {
            if let Some(&call) = self.call_of.get(&e) {
                return self.args_hold_nothing(ast, call);
            }
            match self.member(ast, e) {
                Some((m, name)) if EXPORT_MEMBERS.contains(&name) => e = m,
                _ => return false,
            }
        }
    }

    fn args_hold_nothing(&self, ast: &Ast, call: ExprId) -> bool {
        let Expr::Call { args, .. } = ast.get_expr(call) else {
            return false;
        };
        args.iter().all(|a| self.arg_holds_nothing(ast, *a))
    }

    /// Whether the argument `a` is a value no function can be made of,
    /// or a function literal taking the context as [`Self::takes_context`].
    fn arg_holds_nothing(&self, ast: &Ast, a: ExprId) -> bool {
        match ast.get_expr(a) {
            Expr::String(_)
            | Expr::Number(_)
            | Expr::BigInt { .. }
            | Expr::Bool(_)
            | Expr::Null => true,
            Expr::Ident(n) => n == "undefined",
            // a sum is a string or a number
            Expr::BinOp { op: BinOp::Add, .. } => true,
            Expr::Ternary {
                then_branch,
                else_branch,
                ..
            } => {
                self.arg_holds_nothing(ast, *then_branch)
                    && self.arg_holds_nothing(ast, *else_branch)
            }
            // an options object; a parser-synthesized key is a spread,
            // an accessor or a computed key
            Expr::ObjectLit { fields } => fields.iter().all(|(k, v)| {
                k.as_str().is_some_and(|k| !k.starts_with("__")) && self.arg_holds_nothing(ast, *v)
            }),
            // a function expression is called on the context, so its
            // own `this` is the context too
            Expr::ArrowFn { params, body, .. } => {
                !(owns_this(ast, a) && reads_this(ast, body))
                    && self.takes_context(ast, params, body)
            }
            _ => false,
        }
    }

    /// Whether a function literal reads only `name` off its first
    /// parameter, or calls its `test` directly as [`Self::called_through`]
    /// asks of an export.
    fn takes_context(&self, ast: &Ast, params: &[Param], body: &[Stmt]) -> bool {
        // a function taking no parameter still reads the context there
        if params.iter().any(|p| p.default.is_some())
            || (body.iter()).any(|s| !top_ref_sites(ast, s, "arguments", &[]).is_empty())
        {
            return false;
        }
        let Some(first) = params.first() else {
            return true;
        };
        if first.is_rest {
            return false;
        }
        let mut seen = HashSet::new();
        (body.iter())
            .flat_map(|s| top_ref_sites(ast, s, &first.name, &[]))
            .all(|site| {
                seen.insert(site)
                    && matches!(ast.get_expr(site), Expr::Ident(_))
                    && match self.member(ast, site) {
                        Some((m, "test")) => {
                            (self.call_of.get(&m)).is_some_and(|c| self.args_hold_nothing(ast, *c))
                        }
                        Some((_, name)) => name == "name",
                        None => false,
                    }
            })
    }
}
