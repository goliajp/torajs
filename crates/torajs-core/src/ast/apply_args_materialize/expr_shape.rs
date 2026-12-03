//! The two recursive walks over one default EXPRESSION — extracted
//! when the pad-reachability admission pushed the parent past the
//! file-size line.
//!
//! The seam is which half of the question each side answers. Its
//! sibling gates in the parent (`converting_default` /
//! `converting_typed_default`) read the PARAM — its annotation, its
//! position — to pick a lane. These two read only the expression
//! that was written after the `=`, and answer what it allows: may it
//! be evaluated inside the callee at all, and does it read a name
//! that only the callee's own scope binds.

use super::*;
use crate::ast::desugar_with::walk::expr_children;
use crate::ast::{Param, free_vars};

/// Whether the default is safe to evaluate inside the callee body —
/// [`runs_in_callee`] before the arrows are lifted: every bare name,
/// and a function literal whose free vars are all in `prior`: the owning fn's
/// PRIOR PARAMS (`h2(k, cb = (x) => x + k)` — the params are bound
/// before the guard runs) and, on a fn value or a nested declaration,
/// the names the owning fn itself captures (moved into the body, the
/// arrow captures them like any body closure). It also converts when
/// CLOSED (free-var set empty after the top-level-FnDecl / builtin
/// filter — the t262 abrupt template `(function() { throw new
/// Test262Error(); }())`), which is what lets an async fn's throwing
/// default reject instead of throwing synchronously (see
/// [`super::splice_guards`]). Any other capture stays on the
/// call-site pad: a top-level FnDecl passes no captured names, so its
/// IIFE default reading a top-level `let` (`_ = (() => { cc++; })()`)
/// runs at the top-level call site. A capture of the parameter itself
/// or a LATER one is in `prior` too ([`closure_params`]).
///
/// An assignment default (`n += 1`, `count++` — the t262
/// dflt-params-arg-val templates) is admitted on every lane: in a
/// named fn body it writes a top-level binding through the global
/// lane, in a fn value's body through the value's capture.
pub(super) fn body_safe_default(
    ast: &Ast,
    e: ExprId,
    global_fns: &[String],
    prior: &[String],
) -> bool {
    let reads = CalleeReads {
        names: prior,
        outer: Outer::BareOnly,
        form: LiteralForm::Arrow { global_fns },
        own_frame: true,
    };
    runs_in_callee(ast, e, &reads)
}

/// What a default may read once it runs at the head of the callee's
/// body instead of in the parameter list.
pub(crate) struct CalleeReads<'a> {
    /// Names every read may name: the parameters in scope, and whatever
    /// else the caller knows the body binds as the parameter list did.
    pub(crate) names: &'a [String],
    /// Which other names the parameter list and the body see alike.
    pub(crate) outer: Outer,
    /// How a function literal in the default is spelled at this pass.
    pub(crate) form: LiteralForm<'a>,
    /// Whether the default runs in the callee's own frame, where
    /// `new.target` is the callee's (a body guard does, a top-level
    /// thunk does not).
    pub(crate) own_frame: bool,
}

/// The names outside [`CalleeReads::names`] a default may read.
#[derive(Clone, Copy)]
pub(crate) enum Outer {
    /// Every name, read bare or captured by a function literal.
    All,
    /// Every name read bare; a function literal captures none.
    BareOnly,
    /// None.
    None,
}

/// A function literal is an inline `ArrowFn` before `lift_arrow_fns`
/// and a `Closure` naming its captures after it.
#[derive(Clone, Copy)]
pub(crate) enum LiteralForm<'a> {
    /// Free names are computed with the top-level functions in
    /// `global_fns` pre-bound.
    Arrow {
        global_fns: &'a [String],
    },
    Closure,
}

/// Whether the default `e` can run in the callee's body and read there
/// what it reads in the parameter list — a recursive WHITELIST over
/// expression shapes: a literal, an operator, a member read, a call or
/// construction, a `delete` and an assignment over such parts, a name
/// and a function literal as `reads` admits them, and `new.target` in
/// the callee's own frame. Unknown shapes answer false — keeping the
/// default with the caller is always safe.
pub(crate) fn runs_in_callee(ast: &Ast, e: ExprId, reads: &CalleeReads) -> bool {
    let named = |n: &str| reads.names.iter().any(|m| m == n);
    let rec = |a| runs_in_callee(ast, a, reads);
    match (ast.get_expr(e), reads.form) {
        (Expr::Number(_) | Expr::String(_) | Expr::Bool(_) | Expr::Null, _) => true,
        (Expr::NewTarget, _) => reads.own_frame,
        (Expr::Delete { expr }, _) => rec(*expr),
        (Expr::Ident(n), _) => !matches!(reads.outer, Outer::None) || named(n),
        (Expr::UndefSlot(_), _) => !matches!(reads.outer, Outer::None),
        (Expr::ArrowFn { params, body, .. }, LiteralForm::Arrow { global_fns }) => {
            matches!(reads.outer, Outer::All)
                || (free_vars_of_literal(ast, e, params, body, global_fns).iter()).all(|v| named(v))
        }
        (Expr::Closure { captures, .. }, LiteralForm::Closure) => {
            matches!(reads.outer, Outer::All) || captures.iter().all(|v| named(v))
        }
        (other, _) if composite(other) => expr_children(ast, e).into_iter().all(rec),
        (Expr::Assign { target, value }, _) => rec(*target) && rec(*value),
        (Expr::PostIncr { target, .. }, _) => rec(*target),
        _ => false,
    }
}

/// The parameters a closure in the default of `params[pi]` may capture
/// once the default runs in the body: every prior one, the parameter
/// itself, and every later one. §10.2.11 puts all of them in the one
/// parameter environment, so `(f = () => b, b = 7)` closes over the
/// parameter `b` and `(f = () => typeof f)` over `f`, neither of which
/// the pad at the call site could reach. A typed `b` is read by name
/// as well: it is either the typed parameter itself or, once its own
/// default moves, the typed local the guards narrow it into, a body
/// `var` the closure captures like any other. A call before `b` is
/// bound keeps its dead zone (`later_tdz`). The parameter's own
/// guard sits in the block being planned, so it is always in; the
/// later ones only when `later` is true.
pub(super) fn closure_params(params: &[Param], pi: usize, later: bool) -> Vec<String> {
    let upto = if later { params.len() } else { pi + 1 };
    params[..upto].iter().map(|q| q.name.clone()).collect()
}

/// The shapes whose parts alone decide: an operator, a member or index
/// read, a call or construction, a `typeof`, an optional chain, `??`,
/// `instanceof`, a spread, and the literals that build a fresh value.
fn composite(e: &Expr) -> bool {
    matches!(
        e,
        Expr::BinOp { .. }
            | Expr::Unary { .. }
            | Expr::As { .. }
            | Expr::Member { .. }
            | Expr::Index { .. }
            | Expr::Ternary { .. }
            | Expr::Sequence { .. }
            | Expr::Call { .. }
            | Expr::Array(_)
            | Expr::ObjectLit { .. }
            | Expr::New { .. }
            | Expr::NewDynamic { .. }
            | Expr::TypeOf { .. }
            | Expr::OptChain { .. }
            | Expr::OptIndex { .. }
            | Expr::OptCall { .. }
            | Expr::Nullish { .. }
            | Expr::InstanceOf { .. }
            | Expr::Spread { .. }
            | Expr::BigInt { .. }
            | Expr::Regex { .. }
    )
}

/// Whether the default expression reads `arguments` outside any nested
/// function literal. In a function expression's parameter list that
/// is the function's own arguments object (§10.2.11 steps 18-22 bind
/// it before the parameters are evaluated), which the call site
/// cannot name — so such a default has to move into the body.
pub(super) fn reads_arguments(ast: &Ast, d: ExprId) -> bool {
    let rec = |a| reads_arguments(ast, a);
    match ast.get_expr(d) {
        Expr::Ident(n) => n == "arguments",
        other
            if composite(other)
                || matches!(
                    other,
                    Expr::Assign { .. } | Expr::PostIncr { .. } | Expr::Delete { .. }
                ) =>
        {
            expr_children(ast, d).into_iter().any(rec)
        }
        _ => false,
    }
}

/// Whether the default expression reads a STRICTLY-PRIOR param name —
/// the one FnDecl shape whose call-site pad is unsound (§9.2 wants
/// the reference bound in the CALLEE's params environment; pasting it
/// at the call site read the caller's scope: `unknown identifier` +
/// runtime ReferenceError, the L3b ④ recon shape). Self/later
/// references outside a closure were already rewritten to throw IIFEs
/// by `desugar_dflt_param_tdz` (they carry no param reference and stay
/// on the pad). Only walks the
/// shapes [`body_safe_default`] admits; an ArrowFn references a
/// param through its FREE-VAR set (the capture, not a direct read),
/// and there the param itself and a LATER one count too: the closure
/// is created in the same parameter environment (`f: () => any = () =>
/// b, …, b`, `f: () => any = () => typeof f`).
pub(super) fn refs_prior_param(
    ast: &Ast,
    params: &[Param],
    pi: usize,
    d: ExprId,
    global_fns: &[String],
) -> bool {
    let rec = |a| refs_prior_param(ast, params, pi, a, global_fns);
    match ast.get_expr(d) {
        Expr::Ident(n) => params[..pi].iter().any(|p| p.name == *n),
        Expr::ArrowFn {
            params: aparams,
            body,
            ..
        } => free_vars_of_literal(ast, d, aparams, body, global_fns)
            .iter()
            .any(|v| closure_params(params, pi, true).contains(v)),
        other
            if composite(other)
                || matches!(
                    other,
                    Expr::Assign { .. } | Expr::PostIncr { .. } | Expr::Delete { .. }
                ) =>
        {
            expr_children(ast, d).into_iter().any(rec)
        }
        _ => false,
    }
}

/// The free names of the function literal `e`. Its self-name (a named
/// function expression's, or the cell a generator expression's wrapper
/// is minted) is bound by the literal's own environment, so it is
/// never a capture of the parameter list around it.
fn free_vars_of_literal(
    ast: &Ast,
    e: ExprId,
    params: &[Param],
    body: &[Stmt],
    global_fns: &[String],
) -> Vec<String> {
    let self_name = ast.fn_expr_self_names.get(&e).map(String::as_str);
    free_vars::free_vars_of_arrow(ast, params, body, global_fns, &[], self_name)
}
