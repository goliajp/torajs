//! How a value of the `test` module is used where the program reads
//! it: only called, or read one of [`EXPORT_MEMBERS`] off and called,
//! and which members of a test's context the functions it is handed
//! read.

use crate::ast::desugar_async_sm_this::{owns_this, reads_this};
use crate::ast::{Ast, BinOp, Expr, ExprId, Param, Stmt, top_ref_sites};
use std::collections::{HashMap, HashSet};

/// The members of an export a program may read and call without
/// reaching a tracker: each one runs or declares a test or a hook.
/// Any other but `mock` (`bind`, `valueOf`, `hasOwnProperty`, ...) may
/// hand the value or a tracker on, or tell whether the tracker is there.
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

/// The members of a test's context that may be read off it without
/// handing it on; `mock` reads a tracker.
const CONTEXT_MEMBERS: [&str; 12] = [
    "name",
    "test",
    "mock",
    "diagnostic",
    "skip",
    "todo",
    "before",
    "after",
    "beforeEach",
    "afterEach",
    "plan",
    "assert",
];

/// The context members taking functions the context is handed to in
/// turn: each must be called directly, as [`Uses::called_through`]
/// asks of an export.
const CONTEXT_CALLS: [&str; 5] = ["test", "before", "after", "beforeEach", "afterEach"];

/// What the program does with the values `test` hands it.
#[derive(Default)]
pub(super) struct Reach {
    /// some code may hold a test's context, or a value of the module
    /// used in a way the walk does not follow
    pub(super) escapes: bool,
    /// a tracker is read, off the module or off a context
    pub(super) tracker: bool,
    /// the members read off a context
    pub(super) members: HashSet<&'static str>,
}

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
    /// [`EXPORT_MEMBERS`], with arguments that cannot hand the context
    /// on, or has its `mock` read; what the arguments read off a
    /// context goes into `reach`.
    pub(super) fn called_through(&self, ast: &Ast, mut e: ExprId, reach: &mut Reach) -> bool {
        loop {
            if let Some(&call) = self.call_of.get(&e) {
                return self.args_hold_nothing(ast, call, reach);
            }
            match self.member(ast, e) {
                Some((m, name)) if EXPORT_MEMBERS.contains(&name) => e = m,
                Some((_, "mock")) => {
                    reach.tracker = true;
                    return true;
                }
                _ => return false,
            }
        }
    }

    fn args_hold_nothing(&self, ast: &Ast, call: ExprId, reach: &mut Reach) -> bool {
        let Expr::Call { args, .. } = ast.get_expr(call) else {
            return false;
        };
        args.iter().all(|a| self.arg_holds_nothing(ast, *a, reach))
    }

    /// Whether the argument `a` is a value no function can be made of,
    /// or a function literal taking the context as [`Self::takes_context`].
    fn arg_holds_nothing(&self, ast: &Ast, a: ExprId, reach: &mut Reach) -> bool {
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
                self.arg_holds_nothing(ast, *then_branch, reach)
                    && self.arg_holds_nothing(ast, *else_branch, reach)
            }
            // an options object; a parser-synthesized key is a spread,
            // an accessor or a computed key
            // a `plan` option sets the test's plan as its context's would
            Expr::ObjectLit { fields } => fields.iter().all(|(k, v)| {
                let key = k.as_str().filter(|k| !k.starts_with("__"));
                if key == Some("plan") {
                    reach.members.insert("plan");
                }
                key.is_some() && self.arg_holds_nothing(ast, *v, reach)
            }),
            // a function expression is called on the context, so its
            // own `this` is the context too
            Expr::ArrowFn { params, body, .. } => {
                !(owns_this(ast, a) && reads_this(ast, body))
                    && self.takes_context(ast, params, body, reach)
            }
            _ => false,
        }
    }

    /// Whether a function literal reads only [`CONTEXT_MEMBERS`] off its
    /// first parameter, calling each of [`CONTEXT_CALLS`] it reads.
    fn takes_context(&self, ast: &Ast, params: &[Param], body: &[Stmt], reach: &mut Reach) -> bool {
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
        let sites: Vec<ExprId> = (body.iter())
            .flat_map(|s| top_ref_sites(ast, s, &first.name, &[]))
            .collect();
        let mut seen = HashSet::new();
        sites.into_iter().all(|site| {
            if !seen.insert(site) || !matches!(ast.get_expr(site), Expr::Ident(_)) {
                return false;
            }
            let Some((m, name)) = self.member(ast, site) else {
                return false;
            };
            let Some(&known) = CONTEXT_MEMBERS.iter().find(|k| **k == name) else {
                return false;
            };
            reach.members.insert(known);
            reach.tracker |= known == "mock";
            !CONTEXT_CALLS.contains(&known)
                || (self.call_of.get(&m)).is_some_and(|c| self.args_hold_nothing(ast, *c, reach))
        })
    }
}
