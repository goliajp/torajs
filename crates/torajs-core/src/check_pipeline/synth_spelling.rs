//! The annotation an un-annotated top-level binding registers from
//! when a named function body reads it. Moved out of [`super`] whole.

use crate::ast::type_ann::{kw, marker};
use crate::ast::{Ast, Expr, ExprId};
use crate::check::Checker;

/// The annotation spelling an UN-annotated top-level binding registers
/// from, when a named function body reads it (named functions have no
/// capture machinery; a captured binding, mutable or not, takes the
/// same global home — the capture filter resolves it there and the
/// lifted body's writes take the global lane). `None` keeps the binding
/// main-local. The lowerer parses the recorded string for the slot, so
/// the checker's type and the slot's cannot drift. The flag says the
/// init was widened to `any` (a cross-type write, or a literal only the
/// `any` slot can hold): its main binding widens too.
///
/// The arms, in order:
/// - a dynobj-degraded object literal is `any` — the degrade IS the
///   any-lane routing decision (`crate::dynobj_degrade`);
/// - an init a cross-type write widened is `any` (`let_widen`);
/// - an alias of a built-in object nothing assigns to is `any`, and its
///   main binding keeps its own type;
/// - a lifted arrow spells the signature synthesized from its lifted
///   decl's annotations (a variadic one carries its rest sentinel: the
///   lowerer gives it a Closure slot from the same string and routes
///   its calls through the boxed dual entry);
/// - an alias of such a binding (`const c = k`) spells the same, and
///   so does a read of a closure field of a top-level object literal
///   (`const g = src.g`);
/// - an all-literal object literal spells its `__inlobj(...)`, an
///   all-literal array its `T[]`, a `new C()` its class or collection;
/// - an init whose shape is certain only through a scalar binding
///   holding an `any` value is `any`;
/// - a literal / operator / named-fn-call init spells its scalar
///   shape (`ast_refs::infer_toplevel_slot_shape`);
/// - a `parseInt` / `parseFloat` call on the builtin route is `f64`,
///   and so is a `Number(v)` call no binding of the module shadows;
/// - `process.argv` / `Bun.argv` is `string[]`;
/// - an `as` assertion spells the type it asserts;
/// - a call result or literal no shape names, but the `any` slot can
///   hold (the test262 IIFE-iterator idiom), is `any`.
///   `var` stays main-local in every arm but the scalar shape (the hoist
///   escape hatch converts it first): the lowerer's promote loop only
///   takes `is_var: false`, and a checker-only registration would
///   typecheck programs whose lowering still aborts.
pub(super) fn synthesized_spelling(
    c: &Checker,
    ast: &Ast,
    name: &str,
    init: ExprId,
    is_var: bool,
    binding_refs: &crate::ast_refs::ToplevelBindingRefs,
) -> Option<(String, bool)> {
    if !binding_refs.named_fn_refs.contains(name) {
        return None;
    }
    if !is_var && c.dynobj_degraded.contains(&init) {
        return Some((kw::any(), false));
    }
    if !is_var && c.cross_type_widened.contains(&init) {
        return Some((kw::any(), true));
    }
    if !is_var && builtin_object_alias(ast, name, init) {
        return Some((kw::any(), false));
    }
    if let Expr::Closure { fn_name, .. } = ast.get_expr(init) {
        if is_var {
            return None;
        }
        return crate::ast_refs::lifted_closure_fn_canon(ast, fn_name).map(|s| (s, false));
    }
    if !is_var
        && let Some(ann) = crate::ast_refs::closure_alias_fn_canon(ast, init)
            .or_else(|| crate::ast_refs::objlit_literal_inlobj_ann(ast, init))
            .or_else(|| crate::ast_refs_arrlit::arrlit_literal_elem_ann(ast, init))
            .or_else(|| crate::ast_refs::new_class_ann(ast, init))
            .or_else(|| crate::ast_refs::collection_new_ann(ast, init))
            .or_else(|| {
                let (degraded, widened) = (&c.dynobj_degraded, &c.cross_type_widened);
                crate::ast_refs::closure_field_read_ann(ast, init, degraded, widened)
            })
    {
        return Some((ann, false));
    }
    // A binding annotated with a scalar but holding an `any` value
    // (`check_stmt_let_decl::any_scalar_slot`) is an uncertain hop:
    // its annotation says nothing about what it holds. So is an
    // un-annotated one a write widened to `any` (`let r = ""` that a
    // function later sets to an `any` value): its init no longer says
    // what it holds. An init whose shape only such a hop made certain
    // takes the `any` slot; an operator that answers its shape alone
    // (`n > 0`, `"x" + n`, `n >>> 0`) keeps its scalar slot.
    let held = |ann: Option<&str>, init: ExprId| {
        ann.is_none_or(crate::check_stmt_let_decl::any_scalar_slot::scalar_ann)
            && c.cross_type_widened.contains(&init)
    };
    let plain = crate::ast_refs::infer_toplevel_slot_shape(ast, init);
    let shape = if is_var {
        plain
    } else {
        crate::ast_refs::infer_toplevel_slot_shape_held(ast, init, Some(&held))
    };
    if shape.is_none() && plain.is_some() {
        return Some((kw::any(), true));
    }
    if let Some(shape) = shape {
        use crate::ast_refs::GlobalSlotShape as S;
        let spelling = match shape {
            S::I64 => kw::NUMBER,
            S::F64 => "f64",
            S::Str => kw::STRING,
            S::Bool => kw::BOOLEAN,
            S::Symbol => kw::SYMBOL,
            S::BigInt => kw::BIGINT,
            S::RegExp => "regex",
        };
        return Some((spelling.into(), false));
    }
    // §19.2.4 / §19.2.5 — the builtin parsers answer a Number on
    // every input and their route lowers to an f64; only a user
    // binding or a patched global of the name loses that certainty
    if let Expr::Call { callee, .. } = ast.get_expr(init)
        && let Expr::Ident(fname) = ast.get_expr(*callee)
        && matches!(fname.as_str(), "parseInt" | "parseFloat")
        && crate::check_type_of_call_bare_globals::takes_route(c, ast, fname)
    {
        return Some(("f64".into(), false));
    }
    // §21.1.1.1 — `Number(v)` called as a function answers a Number
    // primitive on every input, and its route lowers to an f64, unless
    // a binding of the module answers the name first
    if let Expr::Call { callee, args, .. } = ast.get_expr(init)
        && args
            .first()
            .is_some_and(|a| !matches!(ast.get_expr(*a), Expr::Spread { .. }))
        && let Expr::Ident(fname) = ast.get_expr(*callee)
        && fname == "Number"
        && !c.globals.contains_key(fname)
        && !crate::ast::toplevel_binds(ast, fname)
    {
        return Some(("f64".into(), false));
    }
    // the host's argument vector is a `string[]`
    if !is_var
        && let Expr::Member { obj, name } = ast.get_expr(init)
        && name == "argv"
        && let Expr::Ident(ns) = ast.get_expr(*obj)
        && (crate::modules::load_builtin::is_process(ns) || ns == "Bun")
        && !crate::ast::toplevel_binds(ast, ns)
    {
        return Some(("string[]".into(), false));
    }
    // an assertion spells the type it asserts, as the same type
    // written on the binding does; a non-null `!` asserts none
    if !is_var
        && let Expr::As { ty_ann, .. } = ast.get_expr(init)
        && !marker::is_nonnull(ty_ann)
    {
        return Some((ty_ann.clone(), false));
    }
    (!is_var && crate::ast_refs_any_promote::any_promote_init(ast, init)).then(|| (kw::any(), true))
}

/// An init that is the bare name of a built-in object, on a binding
/// nothing assigns to. The value such a name reads is already a boxed
/// one, so the `any` slot holds it as it is and the main binding keeps
/// the type its init gave it.
fn builtin_object_alias(ast: &Ast, name: &str, init: ExprId) -> bool {
    let Expr::Ident(n) = ast.get_expr(init) else {
        return false;
    };
    let builtin = crate::ssa_lower_member_builtin_namespace::proto_method_tag(n).is_some()
        || matches!(
            n.as_str(),
            "Math" | "JSON" | "Reflect" | "console" | "globalThis" | "Proxy"
        );
    builtin
        && !ast.class_parents.contains_key(n)
        && !crate::ast::toplevel_binds(ast, n)
        && !crate::ast_throw_info_fixpoint::assigned_names(ast).contains(name)
}
