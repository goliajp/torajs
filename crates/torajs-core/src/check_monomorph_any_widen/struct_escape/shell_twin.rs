//! The relay shell's twin: the shell cloned onto an all-`any` face,
//! forwarding to the target's twin.

use super::twin_name;
use crate::ast::type_ann::kw;
use crate::ast::{Ast, Expr, ExprId, Param, ShellFace, Stmt};
use crate::check::Checker;

/// `<shell>$$anyws(__env, …user: any) { return <target twin>(…) }`,
/// registered the way a lifted clone is (551-03) and checked at the
/// original shell's construction site. A body that does not check
/// leaves the shell without a twin: the mono adapter then keeps the
/// coercion kernel for that function.
pub(super) fn mint_shell_twin(
    c: &mut Checker,
    ast: &mut Ast,
    shell: &str,
    target_params: &[Param],
    target_twin: &str,
    site: ExprId,
) {
    let twin = twin_name(shell);
    // the widen fixpoint reruns this pass: a twin already minted stays
    if c.globals.contains_key(&twin) {
        return;
    }
    let span = ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl { name, span, .. } if name == shell => Some(*span),
        _ => None,
    });
    let Some(span) = span else {
        return;
    };
    let user = any_face_params(target_params);
    let ret = Some(kw::any());
    let Ok(face) = crate::check_fn_type::build_fn_type_full(
        &twin,
        &user,
        &ret,
        &c.aliases,
        &[],
        &c.generic_alias_decls,
    ) else {
        return;
    };
    let decl = crate::ast::synth_forwarder_decl(
        ast,
        &twin,
        target_twin,
        &user,
        ret,
        span,
        ShellFace::of(shell),
    );
    spell_rest_spread(ast, &decl);
    c.globals.insert(twin.clone(), face);
    c.closure_fn_names.insert(twin.clone());
    if let Some(d) = c.fn_defaults.get(shell).cloned() {
        c.fn_defaults.insert(twin.clone(), d);
    }
    crate::check_monomorph_closures::mirror_name_keyed_tables(ast, shell, &twin);
    c.widen_clone_origin.insert(twin.clone(), shell.to_string());
    ast.stmts.push(decl);
    let saved_errors = c.errors.len();
    let checked = crate::check_type_of_fn::check_closure_body(c, ast, site, &twin, Vec::new());
    if checked.is_err() || c.errors.len() > saved_errors {
        c.errors.truncate(saved_errors);
        ast.stmts
            .retain(|s| !matches!(s, Stmt::FnDecl { name, .. } if *name == twin));
        c.globals.remove(&twin);
        c.closure_fn_names.remove(&twin);
        c.fn_defaults.remove(&twin);
        c.widen_clone_origin.remove(&twin);
    }
}

/// The target twin's own face: every slot `any`, a rest slot as the target
/// spelled it (the shell forwards it as a spread of the same element type).
fn any_face_params(target_params: &[Param]) -> Vec<Param> {
    target_params
        .iter()
        .map(|p| Param {
            name: p.name.clone(),
            type_ann: if p.is_rest {
                p.type_ann.clone()
            } else {
                Some(kw::any())
            },
            default: p.default,
            is_rest: p.is_rest,
        })
        .collect()
}

/// The pass that packs a call's rest tail (`ast::apply_rest_args`) ran
/// at desugar time; its single-spread form, a fresh array over the
/// source (§10.4.2 CreateArrayFromList), is spelled here.
fn spell_rest_spread(ast: &mut Ast, decl: &Stmt) {
    if let Stmt::FnDecl { body, .. } = decl
        && let [Stmt::Return(Some(call))] = body.as_slice()
        && let Expr::Call { args, .. } = ast.get_expr(*call).clone()
    {
        for a in args {
            let Expr::Spread { expr: src } = *ast.get_expr(a) else {
                continue;
            };
            let array_id = ast.add_expr(Expr::Ident("Array".into()));
            let from_id = ast.add_expr(Expr::Member {
                obj: array_id,
                name: "from".into(),
            });
            ast.exprs[a.0 as usize] = Expr::Call {
                callee: from_id,
                args: vec![src],
            };
        }
    }
}
