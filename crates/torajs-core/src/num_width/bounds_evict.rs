//! What evicts a standing `(i, xs)` bounds pair.
//!
//! A pair says `i < xs.length` held at the guard. It keeps holding at
//! a later read only if nothing between the two can shorten an array,
//! write `i` or rebind `xs`. Anything that runs code the walk does not
//! see can do all three: a call, a getter, a `valueOf`, an `await`, a
//! `yield`. So the default is eviction, and the exceptions are listed
//! positively — a shape added to the AST later evicts until someone
//! decides otherwise.
//!
//! Two kinds of pair:
//!
//! - **exempt**: the counter is bound by the loop's own `let` and no
//!   closure captures that name, and `xs` is private (below). No other
//!   code can name either binding, so only the statement text can
//!   touch them, and the textual check
//!   ([`crate::ssa_lower_bounds_proven::stmt_taints`]) is the whole
//!   story. Each activation of a recursive or async function gets its
//!   own loop binding, so re-entry cannot share the counter.
//! - **every other pair** survives only statements built from the
//!   inert shapes of [`Census::expr_inert`]: no user code runs, no
//!   array gets shorter, `i` and `xs` are not written.
//!
//! `xs` is private when every binding of that name in the module is a
//! `let` / `const` initialized with a fresh array or string literal,
//! and every mention of the name is an indexed read or element write,
//! a `.length` read, or the receiver of `push` / `charCodeAt`. Such a
//! value has no alias and reaches no other code, and none of those
//! uses can shorten it — as long as `push` and `charCodeAt` are the
//! builtins and no accessor can reach the value, so a program that
//! patches either method or may hook element access has no private
//! name. Any other mention — an argument, a store, an
//! assignment, a capture, a for-of source, an export — and the name is
//! not private. The census reads every expression in the arena and
//! every binding site, so a shape it does not recognize counts against
//! privacy rather than past it.

mod loop_side;

pub(crate) use loop_side::StableSource;

/// Does this call walk an array with a callback: a callback method,
/// or `Array.from(src, fn)`?
pub(super) fn walks_with_callback(ast: &Ast, callee: ExprId, args: &[ExprId]) -> bool {
    loop_side::is_array_from(ast, callee, args)
        || matches!(ast.get_expr(callee), Expr::Member { name, .. }
            if loop_side::source_position(name).is_some())
}

use crate::ast::{Ast, BinOp, Expr, ExprId, Stmt, UnaryOp};
use crate::builtin_proto_shadow::ShadowSet;
use crate::check::Type;
use crate::ssa::id_hash::HashSet;

/// `Math` statics that take and return numbers and call nothing.
const MATH_FNS: &[&str] = &[
    "abs", "acos", "acosh", "asin", "asinh", "atan", "atan2", "atanh", "cbrt", "ceil", "clz32",
    "cos", "cosh", "exp", "expm1", "floor", "fround", "hypot", "imul", "log", "log10", "log1p",
    "log2", "max", "min", "pow", "random", "round", "sign", "sin", "sinh", "sqrt", "tan", "tanh",
    "trunc",
];

/// Property names through which a program can put an accessor on an
/// array, a prototype or the global object, or swap a prototype.
const HOOK_KEYS: &[&str] = &[
    "defineProperty",
    "defineProperties",
    "__defineGetter__",
    "__defineSetter__",
    "__proto__",
    "setPrototypeOf",
];

pub(super) struct Census {
    /// Names whose every binding and mention keeps the value private.
    private: HashSet<String>,
    /// Every name some binding in the module introduces.
    declared: HashSet<String>,
    /// Names some closure captured.
    captured: HashSet<String>,
    /// Like `private`, with one more mention a walk allows: the
    /// receiver of a callback method whose callback cannot be handed
    /// the receiver ([`loop_side`]).
    loop_private: HashSet<String>,
    /// Names bound more than once, and names some assignment rebinds:
    /// a callback spelled by one may not call the function its
    /// declaration names.
    rebound: HashSet<String>,
    /// A class extends the builtin array: a method of the subclass may
    /// answer for a call that reads as the builtin's.
    extends_array: bool,
    /// The program may run user code on an element or global read
    /// (an accessor, a proxy, a swapped prototype): nothing but
    /// literals is inert then.
    hooks: bool,
    /// `Math` may not be the builtin object.
    math_opaque: bool,
    shadow: ShadowSet,
}

impl Census {
    pub(super) fn of(ast: &Ast, types: &std::collections::HashMap<ExprId, Type>) -> Self {
        let mut b = super::bounds_binders::Binders::new(ast);
        for s in &ast.stmts {
            b.stmt(s);
        }
        let mut allowed: HashSet<ExprId> = HashSet::default();
        let mut forbidden: HashSet<ExprId> = HashSet::default();
        let mut captured: HashSet<String> = HashSet::default();
        let mut dynamic = false;
        let mut hooks = false;
        let mut math_opaque = false;
        let ident_of = |e: ExprId| match ast.get_expr(e) {
            Expr::Ident(_) => Some(e),
            _ => None,
        };
        // `Math` read through by name and nothing else; any other
        // mention may hand the object (or a stand-in) around
        let mut math_reads: HashSet<ExprId> = HashSet::default();
        // receivers of callback methods: `(receiver ident, callback,
        // the callback argument the receiver is handed in)`
        let mut walk_recv: Vec<(ExprId, ExprId, usize)> = Vec::new();
        let mut assigned: HashSet<String> = HashSet::default();
        for e in &ast.exprs {
            match e {
                Expr::Ident(name) => match name.as_str() {
                    "eval" | "Function" => dynamic = true,
                    "Proxy" => hooks = true,
                    "globalThis" | "global" | "window" | "self" => math_opaque = true,
                    _ => {}
                },
                Expr::Index { obj, index } => {
                    if matches!(types.get(index), Some(Type::Number)) {
                        allowed.extend(ident_of(*obj));
                    }
                    match ast.get_expr(*index) {
                        Expr::String(k) => {
                            let k = k.to_string_lossy_owned();
                            hooks |= HOOK_KEYS.contains(&k.as_str());
                            math_opaque |= k == "Math";
                        }
                        // a computed key on a reflective namespace may
                        // spell any of them
                        _ => {
                            hooks |= matches!(ast.get_expr(*obj),
                                Expr::Ident(n) if n == "Object" || n == "Reflect");
                        }
                    }
                }
                Expr::Member { obj, name } => {
                    if name == "length" {
                        allowed.extend(ident_of(*obj));
                    }
                    hooks |= HOOK_KEYS.contains(&name.as_str());
                    math_opaque |= name == "Math";
                    if matches!(ast.get_expr(*obj), Expr::Ident(m) if m == "Math") {
                        math_reads.insert(*obj);
                    }
                }
                Expr::Call { callee, args } => {
                    if let Expr::Member { obj, name } = ast.get_expr(*callee) {
                        if name == "push" || name == "charCodeAt" {
                            allowed.extend(ident_of(*obj));
                        }
                        if let (Some(o), Some(r), Some(cb)) = (
                            loop_side::source_position(name),
                            ident_of(*obj),
                            args.first(),
                        ) {
                            walk_recv.push((r, *cb, o));
                        }
                    }
                }
                Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => {
                    match ast.get_expr(*target) {
                        Expr::Member { obj, .. } => forbidden.extend(ident_of(*obj)),
                        Expr::Ident(n) => {
                            assigned.insert(n.clone());
                        }
                        _ => {}
                    }
                }
                Expr::Delete { expr } => {
                    if let Expr::Index { obj, .. } | Expr::Member { obj, .. } = ast.get_expr(*expr)
                    {
                        forbidden.extend(ident_of(*obj));
                    }
                }
                Expr::Closure { captures, .. } => captured.extend(captures.iter().cloned()),
                Expr::ArrowFn { params, body, .. } => {
                    for p in params {
                        b.bind(&p.name, false);
                    }
                    for s in body {
                        b.stmt(s);
                    }
                }
                _ => {}
            }
        }
        let mut shared = b.shared.clone();
        shared.extend(captured.iter().cloned());
        for (n, e) in ast.exprs.iter().enumerate() {
            let eid = ExprId(n as u32);
            let Expr::Ident(name) = e else { continue };
            if !allowed.contains(&eid) || forbidden.contains(&eid) {
                shared.insert(name.clone());
            }
            if name == "Math" && (!math_reads.contains(&eid) || forbidden.contains(&eid)) {
                math_opaque = true;
            }
        }
        let shadow = crate::builtin_proto_shadow::collect_shadowed_builtin_methods(ast);
        let hooks = hooks || dynamic || shadow.may_reach_element_accessor();
        // a replaced `push` or `charCodeAt` runs with the private value
        // as `this`, and so does an accessor reached through a hole
        let receivers_patched =
            shadow.shadows("Array", "push") || shadow.shadows("String", "charCodeAt");
        let private = if hooks || receivers_patched {
            HashSet::default()
        } else {
            b.fresh.difference(&shared).cloned().collect()
        };
        let mut rebound = b.rebound;
        rebound.extend(assigned);
        let extends_array = ast.builtin_class_parents.values().any(|p| p == "Array");
        let loop_private = if hooks || receivers_patched || extends_array {
            HashSet::default()
        } else {
            let walk = loop_side::WalkMentions {
                ast,
                rebound: &rebound,
                allowed: &allowed,
                forbidden: &forbidden,
                walk_recv: &walk_recv,
            };
            let mut loop_shared = walk.shared();
            loop_shared.extend(b.shared.iter().cloned());
            loop_shared.extend(captured.iter().cloned());
            b.fresh.difference(&loop_shared).cloned().collect()
        };
        Census {
            private,
            declared: b.declared,
            captured,
            loop_private,
            rebound,
            extends_array,
            hooks,
            math_opaque,
            shadow,
        }
    }

    /// Does the pair keep standing on statement text alone?
    pub(super) fn exempt(&self, i: &str, xs: &str, loop_owns_counter: bool) -> bool {
        loop_owns_counter && !self.captured.contains(i) && self.private.contains(xs)
    }

    /// Is every expression of this statement inert, and does it bind
    /// neither guard name?
    pub(super) fn stmt_inert(&self, a: &Ctx, s: &Stmt) -> bool {
        match s {
            Stmt::Expr(e) => self.expr_inert(a, *e),
            Stmt::Return(o) => o.is_none_or(|e| self.expr_inert(a, e)),
            Stmt::Break(_) | Stmt::Continue(_) => true,
            Stmt::LetDecl { name, init, .. } => {
                name != a.i && name != a.xs && self.expr_inert(a, *init)
            }
            Stmt::Block(v) | Stmt::Multi(v) => v.iter().all(|s| self.stmt_inert(a, s)),
            Stmt::If {
                cond,
                then_branch,
                else_branch,
            } => {
                self.expr_inert(a, *cond)
                    && self.stmt_inert(a, then_branch)
                    && else_branch.as_ref().is_none_or(|e| self.stmt_inert(a, e))
            }
            Stmt::While { cond, body } | Stmt::DoWhile { body, cond } => {
                self.expr_inert(a, *cond) && self.stmt_inert(a, body)
            }
            Stmt::For {
                init,
                cond,
                step,
                body,
            } => {
                init.as_ref().is_none_or(|s| self.stmt_inert(a, s))
                    && cond.is_none_or(|e| self.expr_inert(a, e))
                    && step.is_none_or(|e| self.expr_inert(a, e))
                    && self.stmt_inert(a, body)
            }
            Stmt::Labeled { body, .. } => self.stmt_inert(a, body),
            _ => false,
        }
    }

    /// Runs no user code, shortens no array, writes neither guard
    /// name. Every operand type comes from the checker; an expression
    /// without one is not inert.
    fn expr_inert(&self, a: &Ctx, eid: ExprId) -> bool {
        let ast = a.ast;
        if self.hooks {
            return matches!(
                ast.get_expr(eid),
                Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null
            );
        }
        let ty = |e: ExprId| a.types.get(&e);
        let prim = |e: ExprId| matches!(ty(e), Some(Type::Number | Type::Boolean));
        let string = |e: ExprId| matches!(ty(e), Some(Type::String));
        let array = |e: ExprId| matches!(ty(e), Some(Type::Array(_)));
        let inert = |e: ExprId| self.expr_inert(a, e);
        let local = |n: &str| n != a.i && n != a.xs && self.declared.contains(n);
        match ast.get_expr(eid) {
            Expr::Number(_)
            | Expr::String(_)
            | Expr::Bool(_)
            | Expr::Null
            | Expr::Uninit
            | Expr::BigInt { .. } => true,
            Expr::Ident(n) => {
                self.declared.contains(n) || matches!(n.as_str(), "undefined" | "NaN" | "Infinity")
            }
            Expr::Assign { target, value } => {
                inert(*value)
                    && match ast.get_expr(*target) {
                        Expr::Ident(n) => local(n),
                        Expr::Index { obj, index } => {
                            array(*obj) && prim(*index) && inert(*obj) && inert(*index)
                        }
                        _ => false,
                    }
            }
            Expr::PostIncr { target, .. } => {
                prim(*target)
                    && match ast.get_expr(*target) {
                        Expr::Ident(n) => local(n),
                        Expr::Index { obj, index } => {
                            array(*obj) && prim(*index) && inert(*obj) && inert(*index)
                        }
                        _ => false,
                    }
            }
            Expr::BinOp { op, left, right } => {
                let (l, r) = (*left, *right);
                inert(l)
                    && inert(r)
                    && match op {
                        BinOp::Eq | BinOp::Neq | BinOp::LAnd | BinOp::LOr => true,
                        BinOp::Add
                        | BinOp::Lt
                        | BinOp::Gt
                        | BinOp::Le
                        | BinOp::Ge
                        | BinOp::LooseEq
                        | BinOp::LooseNeq => (prim(l) && prim(r)) || (string(l) && string(r)),
                        _ => prim(l) && prim(r),
                    }
            }
            Expr::Unary { op, expr } => inert(*expr) && (*op == UnaryOp::Not || prim(*expr)),
            Expr::TypeOf { expr } | Expr::As { expr, .. } => inert(*expr),
            Expr::Nullish {
                lhs: left,
                rhs: right,
            }
            | Expr::Sequence { left, right } => inert(*left) && inert(*right),
            Expr::Ternary {
                cond,
                then_branch,
                else_branch,
            } => inert(*cond) && inert(*then_branch) && inert(*else_branch),
            Expr::Index { obj, index } => {
                (array(*obj) || string(*obj)) && prim(*index) && inert(*obj) && inert(*index)
            }
            Expr::Member { obj, name } => {
                name == "length" && (array(*obj) || string(*obj)) && inert(*obj)
            }
            Expr::Call { callee, args } => {
                let Expr::Member { obj, name } = ast.get_expr(*callee) else {
                    return false;
                };
                let args_inert = args.iter().all(|e| inert(*e));
                let math = matches!(ast.get_expr(*obj), Expr::Ident(m) if m == "Math")
                    && !self.math_opaque
                    && !self.declared.contains("Math")
                    && MATH_FNS.contains(&name.as_str())
                    && !self.shadow.writes_static("Math", name)
                    && args.iter().all(|e| prim(*e));
                let push = name == "push" && array(*obj) && !self.shadow.shadows("Array", "push");
                let char_code = name == "charCodeAt"
                    && string(*obj)
                    && !self.shadow.shadows("String", "charCodeAt")
                    && args.iter().all(|e| prim(*e));
                args_inert && (math || ((push || char_code) && inert(*obj)))
            }
            _ => false,
        }
    }
}

/// What an inertness question is about.
pub(super) struct Ctx<'c> {
    pub(super) ast: &'c Ast,
    pub(super) types: &'c std::collections::HashMap<ExprId, Type>,
    pub(super) i: &'c str,
    pub(super) xs: &'c str,
}
