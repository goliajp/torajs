//! What the composite initializers answer — the call, array-literal
//! and object-literal arms of [`super::desugar_generators_field_ann`].
//!
//! Each of these reads its sub-expressions back through `field_ann`,
//! so the parent's arms and the shared sniff's reach the operands too;
//! the parent keeps the leaf shapes and the dispatch over them.

use super::desugar_generators_field_ann::field_ann;
use super::desugar_generators_field_ann_builtin::{
    global_ctor_ann, object_static_ann, promise_static_ann,
};
use super::desugar_generators_walkers::LiftCtx;
use super::{Ast, Expr};
use crate::ast::PropKey;
use crate::ast::type_ann::{array, fnsig, kw, marker, nullish::spell_nullish};
use crate::check::Nullish;

/// What a call answers, for the three call shapes the shared sniff
/// declines: a class's generator method, a local holding a closure,
/// and a `Promise` static. None for every other call, which leaves
/// the fallback exactly where it was.
///
/// The parser hoists `class C { *m() {} }` into a top-level
/// `function* __cm_gen_C__m(__genrecv, ..)` plus an ordinary
/// forwarder method (`parse_class_decl_generator`), so by the time
/// this pass runs `fn_sigs` already carries that hoisted name and the
/// `__Gen%*` class this pass is about to mint for it. The receiver's
/// class was the missing half, and knife 3's `new C()` arm now
/// supplies it: `const b = new Box(); const it = b.each()` had `it`
/// take the `number` fallback, and the checker — which types the call
/// correctly — rejected the store outright ("field is Number, value
/// is ClassRef(`__Gen%__cm_gen_Box__each`)").
///
/// Answered here rather than in the shared sniff for the same reason
/// `New` is: the shared sniff has no notion of the hoisted spelling,
/// and teaching it one reaches all of its callers.
pub(super) fn call_result_ann(
    ast: &Ast,
    callee: super::ExprId,
    args: &[super::ExprId],
    ctx: &LiftCtx,
) -> Option<String> {
    match ast.get_expr(callee) {
        Expr::Member { obj, name } => {
            // `Promise.resolve(x)` — the shared sniff wants the
            // receiver's annotation and `Promise` is a namespace, not
            // a value it can type, so the whole call declined and
            // `const p = Promise.resolve([1, 2, 3])` took the `number`
            // fallback ("field is Number, value is
            // Promise(Array(Number))"). Handled here rather than in
            // the sniff for the same reason `New` is.
            if let Expr::Ident(ns) = ast.get_expr(*obj)
                && !ctx.binds.contains_key(ns)
                && !ctx.params.iter().any(|p| p.name == *ns)
            {
                if ns == "Promise" {
                    return promise_static_ann(ast, name, args, ctx);
                }
                if ns == "Object" {
                    return object_static_ann(name);
                }
            }
            let recv = field_ann(ast, *obj, ctx)?;
            // A method on a regex receiver. Nothing else answers for
            // one: the shared sniff's method table is keyed on
            // `string` / `T[]` receivers, so `const m = r.exec(s)` in
            // a generator fell back to `number` even once `r` itself
            // read as a RegExp.
            if recv == "RegExp" {
                return match name.as_str() {
                    "exec" => Some(spell_nullish(
                        Nullish::Null,
                        &array::suffix_array(kw::string()),
                    )),
                    "test" => Some(kw::boolean()),
                    _ => None,
                };
            }
            let hoisted = format!("{}{recv}__{name}", super::GEN_METHOD_PREFIX);
            ctx.fn_sigs.get(&hoisted).cloned()
        }
        // Calling a local that holds a closure. The shared sniff reads
        // `fn_sigs`, which is keyed on top-level function names, so a
        // local was not in it and `const add3 = add(3)` fell to
        // `number` — then `add3(4)` said "not callable: type Number".
        // The local's own field annotation is fn-shaped and says what
        // the call answers.
        Expr::Ident(n) => {
            let local = ctx
                .binds
                .get(n)
                .or_else(|| ctx.params.iter().find(|p| p.name == *n)?.type_ann.as_ref());
            match local {
                Some(ann) => fn_ann_return(ann).map(str::to_string),
                // Not a local — one of the global constructors whose
                // answer the spec fixes. `fn_sigs` is keyed on
                // top-level USER functions, so these were absent from
                // it and the call declined: a template literal is the
                // one that bites, since the parser lowers each
                // substitution through a synthesized `String(..)`
                // wrapper, and one unreadable operand takes the whole
                // concatenation down — `const t = ` + "`a${1}b`" + `
                // took the `number` fallback.
                None => global_ctor_ann(n),
            }
        }
        _ => None,
    }
}

/// An array literal's element type, read through `field_ann` so the
/// elements get this file's arms as well as the shared sniff's.
///
/// The widening rule is the shared sniff's array arm verbatim: the
/// first element anchors, and a literal whose remaining elements do
/// not all agree with it — including any element that cannot be read
/// at all — widens to `any[]` rather than being stamped with the
/// anchor's type. An empty literal declines, as it does there.
pub(super) fn array_ann(ast: &Ast, elems: &[super::ExprId], ctx: &LiftCtx) -> Option<String> {
    // `[]` — nothing to sniff, and declining here reached the
    // `number` fallback, which rejected the very store that
    // initializes the field ("field is Number, value is Array(Any)"
    // — the dstr-assign src temp of `[x = yield] = []`). The empty
    // array's honest answer is `any[]`.
    if elems.is_empty() {
        return Some(kw::any_array());
    }
    let first = field_ann(ast, *elems.first()?, ctx)?;
    let uniform = elems
        .iter()
        .skip(1)
        .all(|e| field_ann(ast, *e, ctx).as_deref() == Some(first.as_str()));
    Some(array::suffix_array(if uniform { first } else { kw::any() }))
}

/// An object literal's `__inlobj(` annotation, read through
/// `field_ann` for the same reason `array_ann` is.
///
/// The shared sniff has this arm too, and it declines the moment one
/// field is a shape only this file knows — an arrow being the one that
/// matters, since `Expr::Closure` is what its own arm reads and this
/// pass runs before `lift_arrow_fns` mints those. So
/// `const t = { n: 1, f: (x: number) => x * 2 }` in a generator took
/// the `number` fallback, and `t.f(t.n)` after it reported "no member
/// `.f` on type Number".
///
/// Fields keep the same field-position retag the shared arm applies: a
/// fn-valued field slot is a mutable position that can hold a
/// capturing closure, so `__fn(` becomes `__cls(`.
pub(super) fn objlit_ann(
    ast: &Ast,
    fields: &[(PropKey, super::ExprId)],
    ctx: &LiftCtx,
) -> Option<String> {
    // `any`, as the checker types it: a computed key or a `__proto__: v`
    // field makes the literal a dynobj (a struct annotation had the
    // factory's drop walk read `{ [k]: 1, a: 'a' }` as a struct and
    // SIGSEGV), and an accessor reading its own `arguments` types as the
    // argv face's rest tail, which no annotation spelled here matches.
    if super::arguments_object_objlit_argv::fields::holds_arguments_accessor(ast, fields)
        || fields.iter().any(|(n, eid)| {
            ast.objlit_computed_keys.contains_key(eid)
                || (n.as_str() == Some("__proto__")
                    && !ast.objlit_shorthand_proto_exprs.contains(eid))
        })
    {
        return Some(kw::any());
    }
    // A spread member is a sentinel one step over (`__spread__` /
    // `__spread_omit__:a,b` where the name goes, the source as its
    // value): what it contributes is the SOURCE's keys, a runtime fact
    // this pass cannot unfold. The shared sniff already answers `any`
    // for it; this arm composed the sentinel through instead, so a
    // destructuring object REST lifted to a field (`for await (const
    // { a, ...r } of xs)` in an async machine, blade 4 of RFC 20260915)
    // was declared `__inlobj(__spread_omit__:a:any)` — a type nothing
    // can resolve ("unknown type … for field `r`"), which is why the
    // pattern-head loops stayed on the synchronous lowering.
    if fields.iter().any(|(n, _)| {
        n.as_str()
            .is_some_and(|k| k == "__spread__" || k.starts_with("__spread_omit__:"))
    }) {
        return Some(kw::any());
    }
    let parts: Vec<String> = fields
        .iter()
        .map(|(n, eid)| {
            field_ann(ast, *eid, ctx).map(|t| {
                format!(
                    "{}:{}",
                    crate::ast::type_ann::literal::spell_member(n),
                    super::lift_arrow_fns::retag_field_fn_ann(&t)
                )
            })
        })
        .collect::<Option<Vec<_>>>()?;
    Some(marker::inlobj(&parts))
}

/// The `R` of a `__cls(P|..)->(R)` / `__fn(P|..)->(R)` annotation.
///
/// Depth-aware, because a parameter can itself be fn-shaped —
/// `__cls(__fn(number)->(number))->any` closes its own paren before the
/// one that matters.
fn fn_ann_return(ann: &str) -> Option<&str> {
    let rest = fnsig::call_params(ann)?;
    let mut depth = 1usize;
    for (i, c) in rest.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => {
                depth -= 1;
                if depth == 0 {
                    return crate::ast::type_ann::fnsig::ret_of_tail(&rest[i + 1..]);
                }
            }
            _ => {}
        }
    }
    None
}
