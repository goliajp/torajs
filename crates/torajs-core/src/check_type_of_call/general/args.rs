//! The per-argument loop of [`super::general_call`], moved out of it
//! whole: each argument against its parameter, with the route the
//! call takes when it is admitted.

use super::arg_admitted::arg_admitted;
use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};
use crate::check_stmt_let_decl::held_any::face as held_face;
use crate::check_type_of_call_generic_ident::context::type_of_in;

/// Checks every argument against its parameter. `Some(boxed)` says
/// whether the call rides the callee's boxed entry; `None` means a
/// callback slot recorded its runtime throw, and the call answers its
/// return type as is.
pub(super) fn check(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    params: &[Type],
    args: &[ExprId],
) -> Result<Option<bool>, String> {
    // M5.1 class-method dispatch flag derived in
    // [`crate::check_type_of_call_dispatch_flags`] (chunk 306;
    // M6.1 String borrow flag pruned in chunk 311).
    let is_class_method = crate::check_type_of_call_dispatch_flags::derive(ast, callee);
    let mut boxed_entry = false;
    // a union parameter is `any` to the call; the argument still
    // expects the union (`f(new Stack())` of `f(s: Stack<string> |
    // Queue<string>)` binds `Stack`'s parameter from its member)
    let declared = (checker.declared_params(ast, *callee))
        .filter(|d| d.len() == params.len())
        .map(<[Type]>::to_vec);
    for (i, (param_ty, arg_id)) in params.iter().zip(args.iter()).enumerate() {
        let expected = match declared.as_ref().map(|d| &d[i]) {
            Some(u @ Type::Union(_)) => u,
            _ => param_ty,
        };
        let arg_ty = type_of_in(checker, ast, *arg_id, expected)?;
        let arg_ty =
            crate::check_assignable::in_declared_order(checker, ast, param_ty, *arg_id, arg_ty);
        let arg_ty = crate::check_type_of_call::source_array_param::face_view(
            checker, ast, *callee, param_ty, &arg_ty,
        )
        .unwrap_or(arg_ty);
        // an `any` or union `init` of `URLSearchParams` (or of a
        // subclass that hands it on) is converted by its helper, not
        // admitted as a string
        use crate::ast::injected_globals::url;
        if let crate::ast::Expr::Ident(f) = ast.get_expr(*callee)
            && let Some(read) = url::dynamic_init(ast, f, i, *arg_id, &arg_ty)
        {
            checker.url_arg_reads.insert((eid, i, read));
            continue;
        }
        // a call of the typed `fetch` with an input it does not take,
        // or with an `init`, is sent elsewhere by the hand-over
        use crate::ast::injected_globals::fetch_direct;
        if let crate::ast::Expr::Ident(f) = ast.get_expr(*callee)
            && i == 0
            && fetch_direct::is_direct(ast, f)
        {
            // the call as written: the arity wedge drops the `init` the
            // typed function has no parameter for
            let args = match ast.get_expr(eid) {
                crate::ast::Expr::Call { args, .. } => args.as_slice(),
                _ => args,
            };
            for &rest in &args[1..] {
                checker.type_of(ast, rest)?;
            }
            if let Some(read) = fetch_direct::arg_read(ast, &checker.expr_types, args, &arg_ty) {
                checker.fetch_arg_reads.insert((eid, read));
                return Ok(Some(false));
            }
        }
        held_face::check_arg(checker, ast, (i, *arg_id), param_ty)?;
        crate::check_type_ann::generic_fn::slot::check_arg(checker, ast, *callee, (i, *arg_id))?;
        let route = crate::check_assignable::class_crossing::literal_scope(
            ast,
            crate::check_assignable::lit_pin::call_site(
                ast,
                eid,
                *callee,
                checker.expr_types.get(callee),
            ),
            (*arg_id, &arg_ty),
            || {
                arg_route(
                    checker,
                    ast,
                    eid,
                    callee,
                    is_class_method,
                    i,
                    param_ty,
                    &arg_ty,
                    arg_id,
                )
            },
        );
        let Some(boxed) = route else {
            // §7.2 middle tier — a callback slot handed a value no
            // type of which is callable. The spec has a runtime
            // answer for that (throw, after the arguments evaluate),
            // so refusing the program here would be the static-subset
            // answer. See `crate::check_type_of_call::callback_slot_throw`.
            if let Some(msg) = crate::check_type_of_call::callback_slot_throw::message_for(
                checker, ast, *callee, param_ty, &arg_ty,
            ) {
                for &rest in &args[i + 1..] {
                    checker.type_of(ast, rest)?;
                }
                checker.spec_throws.insert(eid, msg);
                return Ok(None);
            }
            // a `URL` where the `URL` entries take a string reads as its
            // href (WebIDL's USVString conversion of it), and a
            // `URLSearchParams` init as the string of its list
            if let crate::ast::Expr::Ident(f) = ast.get_expr(*callee)
                && let Some(read) =
                    crate::ast::injected_globals::url::arg_read(ast, f, i, *arg_id, &arg_ty)
            {
                checker.url_arg_reads.insert((eid, i, read));
                continue;
            }
            use crate::check_assignable::hidden_any;
            if hidden_any::hides_shown_any(checker, ast, param_ty, (*arg_id, &arg_ty)) {
                return Err(hidden_any::refusal(&arg_position(checker, ast, *callee, i)));
            }
            return Err(format!(
                "argument {i}: expected {param_ty:?}, got {arg_ty:?}"
            ));
        };
        boxed_entry |= boxed;
        // an object literal argument stores its members into the
        // parameter's fields, as an annotated binding's initializer does
        crate::check::face_slots::record_objlit_stores(checker, ast, param_ty, *arg_id);
        crate::iface_witness::note_flow(param_ty, &arg_ty, true);
        // TS-shape: function parameters SHARE non-Copy args —
        // calling `f(x)` never marks `x` moved. The consuming-
        // params bitmap retired in chunk 568: every store lane
        // takes its own +1 (chunks 564-567), so the historical
        // caller-side consume double-counted into a leak.
        //
        // Rotation 412 — TS contextual typing for a literal Array
        // ARGUMENT: once admitted, its recorded type is the param's
        // (the chunk-702 let-decl story, same helper). Without this
        // a uniform-kind literal against an `any[]` param (the ctor
        // rest relay's `[true]`) minted the typed flavor and the
        // callee's Arr<Any> readers mis-decoded the slots.
        crate::check_stmt_let_decl::apply_contextual_array_ann(checker, ast, *arg_id, param_ty);
    }
    Ok(Some(boxed_entry))
}

/// The slot position argument `i` of a call through `callee` fills: an
/// element of the receiver for an array's `push` / `unshift`.
fn arg_position(checker: &Checker, ast: &Ast, callee: ExprId, i: usize) -> String {
    match ast.get_expr(callee) {
        crate::ast::Expr::Member { obj, name }
            if matches!(name.as_str(), "push" | "unshift")
                && matches!(checker.expr_types.get(obj), Some(Type::Array(_))) =>
        {
            "array element".into()
        }
        _ => format!("argument {i}"),
    }
}

/// Is the argument admitted, and does the call then ride the callee's
/// boxed entry? None refuses it. [`arg_admitted`], then an `any`
/// argument into an object parameter of a function value
/// ([`crate::check_type_of_call::any_struct_slot`]).
#[allow(clippy::too_many_arguments)]
fn arg_route(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    is_class_method: bool,
    i: usize,
    param_ty: &Type,
    arg_ty: &Type,
    arg_id: &ExprId,
) -> Option<bool> {
    use crate::check_type_of_call::any_struct_slot::{Route, admit};
    if arg_admitted(
        checker,
        ast,
        eid,
        callee,
        is_class_method,
        i,
        param_ty,
        arg_ty,
        arg_id,
    ) {
        // a stored callee out of sight, handed another face
        // (`fn_face::unseen_callee`)
        return Some(checker.face_slots.boxed_calls.contains(&eid));
    }
    if is_class_method {
        return None;
    }
    admit(checker, ast, eid, *callee, i, arg_ty, param_ty).map(|r| matches!(r, Route::Boxed))
}
