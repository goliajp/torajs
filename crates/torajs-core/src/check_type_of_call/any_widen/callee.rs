//! The clonability gate of the any-widen wedges: which FnDecl a call
//! site may be retargeted to.

use crate::ast::Ast;
use crate::check::Checker;

/// The FnDecl the any-widen lane would clone for a call through the
/// identifier `n` written at the call. `None` when the lane cannot
/// serve the callee: a local binding of `n` in scope (it holds some
/// function value, not the declaration of that name), a generic, a
/// lifted body named directly, or a decl [`widenable_fn_decl`]
/// rejects.
///
/// 551-03 — a call through a top-level `const f = (…) => …` binding
/// names the BINDING, not the lifted decl behind it; the alias
/// resolves it (`lifted_closure_alias`) and the clone then carries
/// the `__env` head, which the clone lane serves through the same
/// path the hand-spelled `(x: any) => …` closure takes today.
pub(crate) fn clonable_read(checker: &Checker, ast: &Ast, n: &str, i: usize) -> Option<String> {
    clonable_read_slot(checker, ast, n, i, false)
}

/// [`clonable_read`], where `rest_ok` also lets the widened slot be a
/// rest parameter.
pub(super) fn clonable_read_slot(
    checker: &Checker,
    ast: &Ast,
    n: &str,
    i: usize,
    rest_ok: bool,
) -> Option<String> {
    let target = match lifted_closure_alias(checker, ast, n) {
        Some(f) => (f, true),
        None if checker.closure_fn_names.contains(n) => return None,
        None => (checker.top_fn_read(ast, n)?.to_string(), false),
    };
    clonable(checker, ast, target, i, rest_ok)
}

/// The declaration named `name` itself (a class method body), when
/// the lane can clone it: no scope stands between a declaration and
/// its own name.
pub(crate) fn clonable_decl(checker: &Checker, ast: &Ast, name: &str, i: usize) -> Option<String> {
    if checker.closure_fn_names.contains(name) {
        return None;
    }
    clonable(checker, ast, (name.to_string(), false), i, false)
}

/// [`clonable_read`] without the scope check: `n` is taken as the
/// top-level declaration of that name even where a local binding of
/// it is in scope. The object-parameter lanes (an `any` argument into
/// an object parameter, a struct argument read at its own face) still
/// ask this: there a local function value has no clone lane of its
/// own, and resolving the name would refuse calls the boxed call runs
/// right (`const op = fs[0]; op(v)` with `v: any` into `{ a: number }`).
pub(crate) fn clonable_callee(checker: &Checker, ast: &Ast, n: &str, i: usize) -> Option<String> {
    let target = match lifted_closure_alias(checker, ast, n) {
        Some(f) => (f, true),
        None if checker.closure_fn_names.contains(n) => return None,
        None => (n.to_string(), false),
    };
    clonable(checker, ast, target, i, false)
}

fn clonable(
    checker: &Checker,
    ast: &Ast,
    (name, lifted): (String, bool),
    i: usize,
    rest_ok: bool,
) -> Option<String> {
    let generic = !checker
        .generic_type_params
        .get(&name)
        .is_none_or(|tp| tp.is_empty());
    (!generic && widenable_fn_decl(ast, &name, i, lifted, rest_ok)).then_some(name)
}

/// 551-03 — the lifted decl behind a top-level `const` closure
/// binding, when the clone lane can stand in for it at this call.
/// The name must reach THAT binding: at top level, main's own frame
/// with no inner shadow; inside a body, either no local of the name
/// (the globals path) or a capture the checker marked as carrying
/// the top-level binding (`toplevel_captures`). The closure's own
/// captures must have resolved at its construction site (recorded
/// there, a promoted global, or a class sentinel) — the clone is
/// re-checked at that same level. And the body is a plain arrow: no
/// receiver channel, no argv face, no self-name, not async.
fn lifted_closure_alias(checker: &Checker, ast: &Ast, name: &str) -> Option<String> {
    let (fn_name, captures) = ast.stmts.iter().find_map(|s| match s {
        crate::ast::Stmt::LetDecl {
            mutable: false,
            is_var: false,
            name: n,
            init,
            ..
        } if n == name => match ast.get_expr(*init) {
            crate::ast::Expr::Closure { fn_name, captures } => {
                Some((fn_name.clone(), captures.clone()))
            }
            _ => None,
        },
        _ => None,
    })?;
    let in_fn = checker.expected_return.is_some();
    let frames_with = checker
        .scopes
        .iter()
        .filter(|s| s.contains_key(name))
        .count();
    let names_const = match (in_fn, frames_with) {
        (false, 1) => checker.scopes.first().is_some_and(|s| s.contains_key(name)),
        (true, 0) => true,
        (true, 1) => checker
            .toplevel_captures
            .last()
            .is_some_and(|s| s.contains(name)),
        _ => false,
    };
    if !names_const {
        return None;
    }
    let resolved = checker.closure_captures.get(&fn_name)?;
    let resolvable = captures.iter().all(|c| {
        resolved.iter().any(|(n, _)| n == c)
            || checker.globals.contains_key(c)
            || c.starts_with("__class_")
            || c.starts_with("__proto_")
    });
    let plain = !ast.fnexpr_recv_fns.contains(&fn_name)
        && !ast.closure_argv_fns.contains(&fn_name)
        && !ast.async_fns.contains(&fn_name)
        && !ast.async_generator_fns.contains(&fn_name)
        && !ast.closure_self_names.contains_key(&fn_name);
    (resolvable && plain).then_some(fn_name)
}

/// Gate: can the any-widen lane clone this callee with
/// param `i` widened? Requires a top-level non-generic non-generator
/// FnDecl that declares param `i` (T-28 pad / arity wedges can shift
/// counts) as a non-rest slot. `lifted` says the decl is a closure
/// body: its `__env` head is not a user param, so user index `i` is
/// AST slot `i + 1` (the head is what `check_pipeline` skips when it
/// builds the closure's fn type). A plain decl must not carry the
/// head, a lifted one must.
fn widenable_fn_decl(ast: &Ast, name: &str, i: usize, lifted: bool, rest_ok: bool) -> bool {
    let slot = i + usize::from(lifted);
    ast.stmts.iter().any(|s| {
        matches!(s, crate::ast::Stmt::FnDecl { name: n, type_params, is_generator, params, .. }
            if n == name
                && type_params.is_empty()
                && !*is_generator
                && params.first().is_some_and(|p| p.name == "__env") == lifted
                // Only the slot being widened has to be non-rest: its
                // annotation is rewritten to a scalar `any` / `any[]`,
                // which is not what a rest slot means. The others ride
                // the clone unchanged, and that shape is one the lane
                // already serves — spelling the widened slot `any` by
                // hand next to a `...rest` param works today, which is
                // exactly what the clone produces.
                // A rest slot widens only to `any[]`, for a call whose
                // tail is already packed into that one array.
                && params.get(slot).is_some_and(|p| !p.is_rest || rest_ok))
    })
}
