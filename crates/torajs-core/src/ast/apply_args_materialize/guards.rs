//! The guard a default moved into a function body becomes, and where
//! in the body it goes.

use super::super::sloppy_this_prologue::directive_prologue_len;
use super::{Ast, Expr, ExprId, Stmt};
use crate::ast::BinOp;

/// Build one `if (name === undefined) name = <default>;` guard.
pub(in crate::ast) fn build_default_guard(ast: &mut Ast, name: &str, d: ExprId) -> Stmt {
    let undef = ast.add_expr(Expr::Ident("undefined".into()));
    let name_ref = ast.add_expr(Expr::Ident(name.to_string()));
    let cond = ast.add_expr(Expr::BinOp {
        op: BinOp::Eq,
        left: name_ref,
        right: undef,
    });
    let target = ast.add_expr(Expr::Ident(name.to_string()));
    let assign = ast.add_expr(Expr::Assign { target, value: d });
    Stmt::If {
        cond,
        then_branch: Box::new(Stmt::Expr(assign)),
        else_branch: None,
    }
}

/// Move the `moved` defaults into `body` as guards, in parameter
/// order, for an instantiation that takes the `widened` parameters as
/// `any` after this pass ran: their defaults stayed on the call-site
/// pad (a typed slot binds a run-time `undefined` argument's default
/// caller-side), and an `any` slot binds what is passed, so the body
/// has to test it. A widened parameter is guarded as an `any` one; a
/// later typed one takes the typed-narrow carrier, so the body still
/// reads it at its declared type. Each guard runs its own copy of the
/// default: the parameter list is shared with the generic declaration
/// and its other instantiations, which type the expression for
/// themselves.
pub(crate) fn guard_widened_defaults(
    ast: &mut Ast,
    params: &mut [super::super::Param],
    body: &mut Vec<Stmt>,
    widened: &[usize],
    moved: &[(usize, ExprId)],
) {
    let mut conv = Vec::new();
    for &(pi, d) in moved {
        let mut id_map = Vec::new();
        let d = crate::ssa_lower_deep_clone_expr::deep_clone_expr(ast, &mut id_map, d);
        crate::check_monomorph_clone_tables::carry(ast, &id_map);
        let p = &params[pi];
        let kind = match p.type_ann.as_deref().map(str::trim) {
            Some(ann) if ann != "any" && !widened.contains(&pi) => {
                super::Conv::TypedNarrow(d, ann.to_string())
            }
            _ => super::Conv::Any(d),
        };
        conv.push((pi, p.name.clone(), kind));
    }
    if conv.is_empty() {
        return;
    }
    let (mut guards, pads) = super::build_guards_and_pads(ast, conv);
    // the var hoist already turned every `var` into a body-head `let`
    // and runs no more, so the narrowed local is declared that way
    for g in &mut guards {
        if let Stmt::LetDecl { is_var, .. } = g {
            *is_var = false;
        }
    }
    super::patch_params(params, pads);
    splice_guards(body, guards, 0, &ast.exprs);
}

/// Splice the guard block into a function body. §15.8.4
/// EvaluateAsyncFunctionBody steps 2-3: an abrupt completion from
/// parameter instantiation REJECTS the async fn's promise instead
/// of propagating synchronously. The async desugar wraps a body as
/// exactly one `try { ... } catch (__async_err: any) { return
/// Promise.reject(__async_err); }` (`build_async_body`, same shape
/// for async class methods and async fn values), so guards for such
/// a body go INSIDE that try. (Generators — sync AND async — are not: their
/// factory body is never async-wrapped, and instantiation abrupt
/// completions there propagate synchronously per §27.3/§27.6.)
///
/// `at` is where the guards go in the (unwrapped) body — 0 for every
/// function but a class constructor, whose parser-prepended field
/// initializers must run first (§10.2.2 initializes the instance's
/// fields before FunctionDeclarationInstantiation evaluates the
/// defaults; `constructor(o = this.x)` reads the initialized field),
/// and never ahead of the prologue that says whether it is strict.
pub(in crate::ast) fn splice_guards(
    body: &mut Vec<Stmt>,
    guards: Vec<Stmt>,
    at: usize,
    exprs: &[Expr],
) {
    let list = guard_list_mut(body);
    let at = at.max(directive_prologue_len(list, exprs)).min(list.len());
    list.splice(at..at, guards);
}

/// The statement list the guards go into: the body itself, or the
/// try body of an async-wrapped one (see [`splice_guards`]).
pub(in crate::ast) fn guard_list_mut(body: &mut Vec<Stmt>) -> &mut Vec<Stmt> {
    let into_try = matches!(
        &body[..],
        [Stmt::Try {
            catch_param: Some(p),
            ..
        }] if p == "__async_err"
    );
    if !into_try {
        return body;
    }
    let Stmt::Try { body: tb, .. } = &mut body[0] else {
        unreachable!()
    };
    tb
}
