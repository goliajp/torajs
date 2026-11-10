//! The guard a default moved into a function body becomes, and where
//! in the body it goes.

use super::super::sloppy_this_prologue::directive_prologue_len;
use super::{Ast, Conv, Expr, ExprId, Stmt};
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
        crate::check_monomorph_clone_tables::carry(ast, &mut id_map);
        let p = &params[pi];
        let kind = match p.type_ann.as_deref().map(str::trim) {
            Some(ann) if ann != "any" && !widened.contains(&pi) => {
                Conv::TypedNarrow(d, ann.to_string())
            }
            _ => Conv::Any(d),
        };
        conv.push((pi, p.name.clone(), kind));
    }
    if conv.is_empty() {
        return;
    }
    let (mut guards, pads) = build_guards_and_pads(ast, conv, &[]);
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

/// Param patch entries: `(param index, pad ExprId, TypedNarrow
/// carrier name)`.
type ParamPads = Vec<(usize, ExprId, Option<String>)>;

/// Build one fn's guard block and param patch list from its sorted
/// conversion plan. Guards run in PARAM ORDER with each TypedNarrow
/// param's `var` immediately after its guard, so a later default
/// reading an earlier param (`(x: number = 1, y: number = x)`) sees
/// the NARROWED typed local, per §9.2 ordering; a body `var` of the
/// same name redeclares it and starts from its value (§10.2.11).
/// `keep`: the parameters that keep their names in the body, whose
/// dead zone a moved default's closure may reach
/// ([`super::later_tdz`]); each flag planned there is declared at the
/// head of the block and set once its parameter is bound.
pub(super) fn build_guards_and_pads(
    ast: &mut Ast,
    conv: Vec<(usize, String, Conv)>,
    keep: &[(usize, String)],
) -> (Vec<Stmt>, ParamPads) {
    let flags = super::later_tdz::flag_later_params(ast, keep, &conv);
    let mut guards: Vec<Stmt> = flags
        .iter()
        .map(|(_, f)| flag_stmt(ast, f, false))
        .collect();
    let mut pads: ParamPads = Vec::new();
    let mut set = flags.iter().peekable();
    for (pi, name, kind) in conv {
        while let Some((_, f)) = set.next_if(|(j, _)| *j < pi) {
            guards.push(flag_stmt(ast, f, true));
        }
        let pad_undef = ast.add_expr(Expr::Ident("undefined".into()));
        match kind {
            Conv::Any(d) => {
                guards.push(build_default_guard(ast, &name, d));
                pads.push((pi, pad_undef, None));
            }
            Conv::TypedNarrow(d, ann) => {
                let carrier = format!("__dflt_{name}");
                guards.push(build_default_guard(ast, &carrier, d));
                let init = ast.add_expr(Expr::Ident(carrier.clone()));
                guards.push(Stmt::LetDecl {
                    mutable: true,
                    name,
                    type_ann: Some(ann),
                    init,
                    is_var: true,
                });
                pads.push((pi, pad_undef, Some(carrier)));
            }
            // the carrier spelling of the param's own name keeps it
            // and widens the slot to `any`
            Conv::Relay => pads.push((pi, pad_undef, Some(name))),
        }
    }
    for (_, f) in set {
        guards.push(flag_stmt(ast, f, true));
    }
    (guards, pads)
}

/// `let <flag>: boolean = false`, or `<flag> = true` once the
/// parameter it watches is bound.
fn flag_stmt(ast: &mut Ast, flag: &str, bound: bool) -> Stmt {
    let value = ast.add_expr(Expr::Bool(bound));
    if !bound {
        return Stmt::LetDecl {
            mutable: true,
            name: flag.to_string(),
            type_ann: Some("boolean".into()),
            init: value,
            is_var: false,
        };
    }
    let target = ast.add_expr(Expr::Ident(flag.to_string()));
    Stmt::Expr(ast.add_expr(Expr::Assign { target, value }))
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
