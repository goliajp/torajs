//! What a lifted generator local's field annotation is, when the
//! shared sniff cannot answer at this point in the pipeline.
//!
//! Split from `desugar_generators_walkers` when the RFC
//! 20260805-async-fn-state-machine D0 knives took that file to the
//! 500-line HARD limit exactly. The walkers keep the lift; this file
//! keeps the question "what IS this initializer", which is the half
//! that grows every time another shape turns out to have been pinned
//! to `number`.

use super::desugar_generators_field_ann_compound::{array_ann, call_result_ann, objlit_ann};
use super::desugar_generators_walkers::LiftCtx;
use super::{Ast, BinOp, Expr, Stmt};
use crate::ast::type_ann::{array, kw, marker};

/// This file's answer for `eid`, or the shared sniff's.
///
/// The lift's caller composes the two exactly this way for the
/// initializer as a whole, but until now nothing composed them
/// *inside* an expression — so a shape this file knows stopped being
/// known the moment it appeared as somebody's sub-expression. A
/// generator holding `const ps = [Promise.resolve(2.5)]` fell back to
/// `number` ("field is Number, value is Array(Promise(Number))")
/// because the shared sniff's array arm recursed into its own arms
/// only, and `Promise` is a namespace it cannot type. Same for
/// `[new C()]`, and for `Promise.resolve(new C())`.
///
/// Composing this way rather than teaching the shared sniff keeps the
/// reach unchanged: every arm below declines where it has nothing to
/// say, so the shared sniff still answers everything it answered
/// before.
pub(super) fn field_ann(ast: &Ast, eid: super::ExprId, ctx: &LiftCtx) -> Option<String> {
    direct_field_ann(ast, eid, ctx).or_else(|| {
        super::infer_expr_ann_with(&ast.exprs, eid, ctx.params, &ctx.binds, ctx.fn_sigs)
    })
}

/// The field annotation for initializers the shared sniff cannot
/// answer at this point in the pipeline, or None to let it try.
///
/// Three shapes, each of which pinned a lifted local to `number` and
/// took every later use of it down:
///
/// * **an arrow** — `infer_expr_ann_with`'s `Expr::Closure` arm reads
///   a signature published under a lifted `__closure_*` name, and this
///   pass runs before `lift_arrow_fns`, so the node is still an
///   `Expr::ArrowFn` and no such name exists yet. See below for why
///   the answer is `__cls(` and not `__fn(`.
/// * **`new C()`** — the constructed class IS the annotation. The
///   shared sniff has no `New` arm and adding one reaches all of its
///   callers, so it is answered here, where the field being typed is.
///   `const s = new Set()` did not compile inside a `function*`.
/// * **`undefined`** — JS's untyped slot is `any`, and `number` made
///   the difference observable: a local holding `undefined` printed
///   `0`.
/// * **a call** — see `call_result_ann`: a class's generator method,
///   a local holding a closure, or a `Promise` static. The shared
///   sniff's method table is keyed on `string` / `T[]` receivers and
///   answers None for all three.
/// * **an array literal** — the shared sniff has this arm already, but
///   it recurses into its own arms, so an array OF any shape above was
///   still unreadable: `const ps = [Promise.resolve(2.5)]` and
///   `const cs = [new C()]` both took the `number` fallback. Repeated
///   here over `field_ann` so the elements get both halves. The
///   widening rule is the shared arm's, unchanged — the first element
///   anchors, anything that disagrees or cannot be read widens the
///   whole literal to `any[]` (the checker's T-10.c anchor widening;
///   answering the first element's type for a mixed literal stamps an
///   annotation its `Arr<Any>` lowering cannot satisfy).
///
/// `infer_expr_ann_with` cannot answer this one: its `Expr::Closure`
/// arm reads a signature `preinfer_closure_sigs` publishes under the
/// lifted `__closure_*` name, and this pass runs before
/// `lift_arrow_fns` — the arrow is still an `Expr::ArrowFn` and no
/// such name exists yet. The shape is right there in the node, so
/// read it.
///
/// `__cls(`, not `__fn(`: the lifted local becomes a *field* of the
/// `__Gen%*` class, and a field slot is a mutable position that can
/// hold a capturing closure — the same retag
/// `lift_arrow_fns::retag_field_fn_ann` performs for object-literal
/// fields, for the same reason.
///
/// Declines unless every parameter carries a written annotation. An
/// unannotated one is filled in later by
/// `infer_anonymous_closure_params`, which knows things this pass
/// does not; guessing `any` here would pin the field against whatever
/// that pass concludes, which is the failure this whole change exists
/// to stop repeating.
/// Is the name `new` names a value binding rather than a class: one
/// the lift already owns (`binds` — a lifted local or a parameter) or
/// a top-level function / `let` / `const` / `var` of that name. A
/// class declared anywhere, or a built-in class (`Map`, `Date` — not
/// yet a `ClassDecl` at this pass, `inject_builtin_classes` runs
/// later), is neither and keeps the class annotation.
fn new_target_is_value(ast: &Ast, name: &str, ctx: &LiftCtx) -> bool {
    ctx.binds.contains_key(name) || ast.stmts.iter().any(|s| {
        let inner = match s {
            Stmt::ExportDecl {
                inner: Some(inner), ..
            } => &**inner,
            other => other,
        };
        matches!(inner, Stmt::FnDecl { name: n, .. } | Stmt::LetDecl { name: n, .. } if n == name)
    })
}

fn direct_field_ann(ast: &Ast, init: super::ExprId, ctx: &LiftCtx) -> Option<String> {
    let (params, return_type, body) = match ast.get_expr(init) {
        Expr::ArrowFn {
            params,
            return_type,
            body,
        } => (params, return_type, body),
        // A class declared IN THIS GENERATOR BODY never reaches the
        // top-level class index — the capturing lane α-renames it to
        // `__cc<N>_C` and its name stops being a type name — so the
        // class-name annotation would be an `unknown type` at check
        // and an `__tvdefault__C` factory seed. `any` is the honest
        // slot type (it matches the `const __cc<N>_C: any` value the
        // ES5 lane itself produces).
        Expr::New { class_name, .. } if ctx.local_classes.contains(class_name) => {
            return Some(kw::any());
        }
        // `new Promise(executor)` is a `Promise<any>`: the bare class
        // name is not a type the field checker resolves (`unknown type
        // \`Promise\` for field`), and the executor's resolve value has
        // no annotation to read — `var p = new Promise(function (r) {
        // release = r; })` is how every "suspend the body until the
        // test says so" case is written.
        Expr::New { class_name, .. } if class_name == "Promise" => {
            return Some("Promise<any>".into());
        }
        // `new C()` where `C` is a VALUE — a local closure (`const C =
        // function () { … }`, a lifted local or a parameter) or a
        // top-level function / binding — constructs through the value
        // channel (`route_non_class_new`), and the name is no type:
        // annotating the field `C` was an `unknown type` at check.
        Expr::New { class_name, .. } if new_target_is_value(ast, class_name, ctx) => {
            return Some(kw::any());
        }
        Expr::New { class_name, .. } => return Some(class_name.clone()),
        Expr::Ident(n) if n == "undefined" => return Some(kw::any()),
        // `x as T` says what the local IS; nothing else here could
        // read through the cast, so `const a = (Promise as any).all`
        // fell to the `number` fallback and the first `a.call(…)`
        // failed check ("no member `.call` on type Number") — the
        // shape every `Promise.<static>.call(Promise, …)` test writes.
        Expr::As { ty_ann, .. } => return Some(ty_ann.clone()),
        // `null` is the same case as `undefined` one line up: JS's
        // untyped slot is `any`, and `number` made the difference
        // observable — a local holding `null` did not compile at all
        // ("field is Number, value is Null").
        Expr::Null => return Some(kw::any()),
        // A bigint literal is its own type, like the regex literal
        // below; nothing else answered for it.
        Expr::BigInt { .. } => return Some(kw::BIGINT.into()),
        Expr::Call { callee, args } => return call_result_ann(ast, *callee, args, ctx),
        Expr::Array(elems) => return array_ann(ast, elems, ctx),
        // `+` is the third place the two halves had to meet. The
        // shared sniff propagates string-ness through it, but again
        // over its own arms only — so one operand this file alone can
        // read took the whole concatenation down. A template literal
        // is the everyday case: the parser lowers each substitution
        // through a synthesized `String(..)` wrapper, so
        // `const t = `a${1}b`` had an unreadable operand and fell to
        // the `number` fallback. Only the two unambiguous shapes are
        // answered here; anything else declines and the shared arm
        // takes it, typevars included.
        Expr::BinOp {
            op: BinOp::Add,
            left,
            right,
        } => {
            let (l, r) = (field_ann(ast, *left, ctx)?, field_ann(ast, *right, ctx)?);
            return match (l.as_str(), r.as_str()) {
                (kw::STRING, _) | (_, kw::STRING) => Some(kw::string()),
                (kw::NUMBER, kw::NUMBER) => Some(kw::number()),
                _ => None,
            };
        }
        Expr::ObjectLit { fields } => return objlit_ann(ast, fields, ctx),
        // A regex literal is its own type, and nothing else answers
        // for it: `const r = /a(b)c/` in a generator took the `number`
        // fallback and every use of it after ("no member `.exec` on
        // type Number") went down with it.
        Expr::Regex { .. } => return Some("RegExp".into()),
        // A load off an `any` — either spelling. The shared sniff has
        // arms for both, and both answer by taking the base's
        // annotation APART: `Index` strips a `[]` suffix, `Member`
        // looks the name up in a receiver table keyed on `string` /
        // `T[]`. An `any` base has nothing to take apart, so both
        // DECLINE — and declining here is not "no assertion", it is
        // the `number` fallback, which the r454 note above says in as
        // many words for `Expr::Ident`.
        //
        // Both spellings are load-bearing and both are in injected
        // code: `desugar_using`'s `__torajs_using_dispose_async`
        // opens with `const st = env.stack` and then indexes it
        // (`const r = st[i]`), so the whole `using` / DisposableStack
        // family reads "no member `.length` on type Number" the
        // moment those helpers become generators.
        //
        // A base with a real annotation falls through to the shared
        // arms untouched — this one only speaks where they cannot,
        // which is also why it does NOT try to answer for a typed
        // receiver whose member type it would have to go and look up.
        Expr::Index { obj, .. } | Expr::Member { obj, .. } => {
            return kw::is_any(&field_ann(ast, *obj, ctx)?).then(kw::any);
        }
        _ => return None,
    };
    let mut param_anns: Vec<String> = Vec::with_capacity(params.len());
    for p in params {
        let ann = p.type_ann.clone()?;
        // A rest parameter is `__rest(E[])` in the flat annotation
        // (`check_type_to_ann`), not the array it is declared as:
        // `const f = function (...args: any[]) {}` in a machine body
        // typed the field `Function([Array(Any)])` against a closure of
        // `Function([Rest(Any)])` and the assignment failed check.
        param_anns.push(if p.is_rest { marker::rest(&ann) } else { ann });
    }
    // An ASYNC function value the state-machine pass did not move (no
    // await in it) is rewritten by `desugar_async` AFTER this pass —
    // its return becomes `Promise<T>`, T the declared type stripped of
    // its own `Promise<>` or `any` when none was written — so the
    // field is typed as that later value, not as the body's own
    // return (`const h = async function () { return m; }` inside an
    // async function's machine: "field is Function([], Number), value
    // is Function([], Promise(Any))").
    let ret = if ast.async_fn_value_exprs.contains(&init) {
        let declared = return_type.clone().unwrap_or_else(kw::any);
        let inner = array::generic_args(&declared, "Promise")
            .map(str::to_string)
            .unwrap_or(declared);
        format!("Promise<{inner}>")
    } else {
        match return_type {
            Some(rt) => rt.clone(),
            None if !super::body_has_value_return(body) => kw::void(),
            // Seeded, not bare: an arrow in a generator body routinely
            // reads the generator's params and the locals lifted before
            // it (`const f = (n: number) => n + base`), and the bare
            // sniff has no entry for either — it bailed, and the field
            // fell back to `number` while the closure itself came out
            // `Function([Number], Number)`.
            // `any` when the seeded sniff cannot read the body either —
            // the honest answer for a return nothing here can see, and the
            // one an explicit annotation proves works. Declining instead
            // handed the field back to the `number` fallback, which is a
            // claim about the return, not an absence of one: `const add =
            // (n: number) => (m: number) => n + m` (the sniff has no arm
            // for an arrow in return position) came out `number` and every
            // later `add(3)` said "not callable: type Number".
            None => {
                super::infer_return_ann_seeded(&ast.exprs, body, params, &ctx.binds, ctx.fn_sigs)
                    .unwrap_or_else(kw::any)
            }
        }
    };
    Some(crate::ast::type_ann::fnsig::fn_type_ann(
        "__cls",
        &param_anns.join("|"),
        &ret,
    ))
}
