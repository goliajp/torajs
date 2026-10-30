//! The user-fn closure-hint arm of [`super::infer_closure_params`]
//! and its call-site typevar resolution.
//!
//! A generic callee's param fn-type spelling may mention its type
//! params (`g<T>(cb: (...args: T[]) => T, x: T)`); projecting a raw
//! `T` onto a lifted closure trips `build_fn_type` with "unknown
//! return type `T`" — the typevar is out of scope there. These two
//! helpers let the hint arm substitute call-site-pinned typevars
//! first and skip any spelling that still mentions an unresolved
//! one.

use std::collections::{HashMap, HashSet};

use super::infer_closure_lets::resolve_object_field_anns;
use super::infer_closure_params::Anns;
use super::infer_closure_params::infer_lit_ann;
use super::infer_closure_params_helpers::seed_container_arg_hints;
use super::scalar_alias_spell::type_words;
use super::{Ast, Expr, ExprId, Stmt};
use crate::num_width::{fn_type_canon, split_fn_type};
use crate::ssa_lower_generics_monomorph::substitute_in_ann;

/// A param whose annotation is exactly one bare typevar name and
/// whose arg is a literal shape pins that typevar to the literal's
/// annotation (`x: T` + `21` → `T` → "number"), and so does a bare
/// name whose binding the site sees with an annotation (`x: T` + `s`,
/// `s: string`): TS infers a type argument from the arguments that are
/// not contextually typed before it types the arrows among them.
/// A name's type at the call is its declared type narrowed by the
/// control flow that reaches the call (`s: string | undefined` under
/// `if (s !== undefined)` is `string`; `t: string | number` after
/// `t = 4` is `number`), which this pass does not see, so a name pins
/// only when no narrowing can change its declared type
/// ([`unnarrowable`]). Every bare position of a typevar is one of its
/// inference candidates: the typevar is pinned only when each of them
/// gives the same spelling; one that gives none (a call, a name that
/// may be narrowed) leaves it to the checker. A type argument the
/// call writes out (`g<number>(..)`) pins its parameter before any of
/// that, unless it names a type parameter some declaration binds
/// (`hof<U>(..)` inside `outer<U>`): that is the caller's own
/// parameter, out of scope in the lifted closure the hint lands on.
/// The same holds one level into an object literal argument, field by
/// field. Anything fancier (deeper generic positions, closure-param
/// back-inference) is left unresolved — the caller
/// projects no spelling that still mentions an unresolved typevar.
pub(super) fn resolve_call_site_typevars(
    ast: &Ast,
    call: ExprId,
    type_params: &[String],
    pos_anns: &[Option<String>],
    args: &[ExprId],
    anns: Option<Anns<'_>>,
) -> Vec<(String, String)> {
    let bound = bound_type_params(ast);
    let mut subst: Vec<(String, String)> = match ast.call_type_args.get(&call) {
        Some(written) => type_params
            .iter()
            .zip(written)
            .filter(|(_, a)| !type_words(a).any(|w| bound.contains(w)))
            .map(|(tp, a)| (tp.clone(), a.clone()))
            .collect(),
        None => Vec::new(),
    };
    // the positions spelled as one bare type parameter: an argument's
    // own, or a field of an object literal argument (`o: { v: T; .. }`
    // + `{ v: 5, .. }`)
    let mut bare: Vec<(&str, ExprId)> = Vec::new();
    for (pann, arg) in pos_anns.iter().zip(args) {
        let Some(pann) = pann.as_deref().map(str::trim) else {
            continue;
        };
        if type_params.iter().any(|tp| tp == pann) {
            bare.push((pann, *arg));
        } else if let Expr::ObjectLit { fields } = ast.get_expr(*arg)
            && let Some(field_anns) = resolve_object_field_anns(ast, pann)
        {
            for (key, value) in fields {
                if let Some(fann) = field_anns.get(key)
                    && let Some(tp) = type_params.iter().find(|tp| *tp == fann.trim())
                {
                    bare.push((tp, *value));
                }
            }
        }
    }
    let mut pins: Vec<(&str, Option<String>)> = Vec::new();
    for (tp, arg) in bare {
        if subst.iter().any(|(from, _)| from == tp) {
            continue;
        }
        let named = || match (ast.get_expr(arg), anns) {
            (Expr::Ident(n), Some(anns)) => anns.get(n).filter(|a| unnarrowable(a)).cloned(),
            _ => None,
        };
        let ann = infer_lit_ann(ast, arg).or_else(named);
        match pins.iter_mut().find(|(t, _)| *t == tp) {
            Some((_, pin)) if *pin != ann => *pin = None,
            Some(_) => {}
            None => pins.push((tp, ann)),
        }
    }
    let pinned = pins
        .into_iter()
        .filter_map(|(tp, ann)| Some((tp.to_string(), ann?)));
    subst.extend(pinned);
    subst
}

/// Whether a binding declared as `ann` has that type wherever it is
/// read: a primitive, or an array, `Map` or `Set` of them. A union or
/// nullable type narrows under a test or an assignment, and an object
/// or class type under `instanceof` or a type guard (to a subclass,
/// say), so none of those is the type the binding has at a given read.
/// A type parameter of an enclosing generic body is no word of this
/// list either: the lifted closure a pin lands on sees none of them.
fn unnarrowable(ann: &str) -> bool {
    let mut words = type_words(ann).peekable();
    words.peek().is_some()
        && words.all(|w| {
            matches!(
                w,
                "number"
                    | "i64"
                    | "f64"
                    | "string"
                    | "boolean"
                    | "bigint"
                    | "symbol"
                    | "Array"
                    | "ReadonlyArray"
                    | "Map"
                    | "Set"
            )
        })
}

/// Every type parameter name a declaration in the program binds.
fn bound_type_params(ast: &Ast) -> HashSet<&str> {
    let mut out = HashSet::new();
    for s in &ast.stmts {
        match s {
            Stmt::FnDecl { type_params, .. } | Stmt::TypeDecl { type_params, .. } => {
                out.extend(type_params.iter().map(String::as_str));
            }
            Stmt::ClassDecl {
                type_params,
                methods,
                static_methods,
                ..
            } => {
                out.extend(type_params.iter().map(String::as_str));
                for m in methods.iter().chain(static_methods.iter()) {
                    out.extend(m.type_params.iter().map(String::as_str));
                }
            }
            _ => {}
        }
    }
    out
}

/// True when `ann` contains any of `words` as a whole word (word
/// boundary = non-alphanumeric, non-`_` — the same rule
/// `substitute_in_ann` scans with).
pub(super) fn mentions_any_word(ann: &str, words: &[String]) -> bool {
    let bytes = ann.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i];
        if !(c.is_ascii_alphabetic() || c == b'_') {
            i += 1;
            continue;
        }
        let start = i;
        while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
            i += 1;
        }
        let word = &ann[start..i];
        if words.iter().any(|w| w == word) {
            return true;
        }
    }
    false
}

/// Where the user-fn hint arm writes: full (params + return) seeds,
/// and parameter-only seeds.
pub(super) struct UserFnHintSinks<'a> {
    pub(super) updates: &'a mut HashMap<String, (Vec<String>, String)>,
    pub(super) param_only: &'a mut HashMap<String, Vec<String>>,
}

/// User-fn callee arm — an `__fn(P|..)->(R)`-annotated param at a closure
/// arg position hints the lifted closure's own param/ret annotations:
/// an unannotated arrow handed to a user function takes the parameter
/// and return types that function declares for that slot.
///
/// Generic callee — the hint spellings may mention the
/// callee's type params (`g<T>(cb: (...args: T[]) => T, x: T)`);
/// projecting a raw `T` onto the lifted closure trips `build_fn_type`
/// with "unknown return type `T`" (the typevar is out of scope there).
/// Resolve typevars from the same call site first (a bare-typevar param
/// position holding a literal arg pins it: `x: T` + `21` → T=number).
/// A spelling still mentioning an unresolved typevar after substitution
/// is not projected, but the others still are: a parameter's contextual
/// type does not wait on a type parameter only the return mentions
/// (a contextually typed function expression in TS — `hof<T>(f: (n:
/// number) => T)` types `n` as `number` and infers `T` from the body),
/// nor on one another parameter mentions (`(x: T, i: number) => void`
/// still types `i` as `number`). An open position is left unseeded
/// (an empty spelling, which the apply walk skips); with any position
/// or the return open, only parameters are seeded.
pub(super) fn apply_user_fn_callee_hint(
    ast: &Ast,
    (call, anns): (ExprId, Option<Anns<'_>>),
    args: &[ExprId],
    closure_args: &[(usize, String)],
    pos_anns: &[Option<String>],
    tps: Option<&[String]>,
    sinks: UserFnHintSinks<'_>,
) {
    let subst = tps.map(|tps| resolve_call_site_typevars(ast, call, tps, pos_anns, args, anns));
    let subst = subst.as_deref();
    let mut sinks = sinks;
    // A container literal at an argument position carries that
    // position's declared type inward; the arrows inside it are not
    // themselves the argument. The declared type may mention the
    // callee's type parameters (`o: { v: T; cb: (x: T) => void }`), so
    // its spellings take the same substitution and open-position rule.
    for (arg_idx, arg) in args.iter().enumerate() {
        if let Some(Some(pann)) = pos_anns.get(arg_idx) {
            let mut hints = HashMap::new();
            seed_container_arg_hints(ast, &subst_ann(pann, subst), *arg, &mut hints);
            for (fn_name, (param_anns, ret_ann)) in hints {
                sinks.seed(fn_name, param_anns, ret_ann, tps);
            }
        }
    }
    for (arg_idx, fn_name) in closure_args {
        let Some(Some(pann)) = pos_anns.get(*arg_idx) else {
            continue;
        };
        let Some(canon) = fn_type_canon(pann) else {
            continue;
        };
        let Some((param_spellings, ret_spelling)) = split_fn_type(&canon) else {
            continue;
        };
        let param_anns = subst_anns(&param_spellings, subst);
        let ret_ann = subst_ann(ret_spelling, subst);
        sinks.seed(fn_name.clone(), param_anns, ret_ann, tps);
    }
}

impl UserFnHintSinks<'_> {
    /// Seed one lifted closure with the spellings its target gives it,
    /// leaving open what still mentions one of the callee's type
    /// parameters `tps`.
    fn seed(
        &mut self,
        fn_name: String,
        mut param_anns: Vec<String>,
        ret_ann: String,
        tps: Option<&[String]>,
    ) {
        if let Some(tps) = tps {
            let open = |a: &str| mentions_any_word(a, tps);
            if param_anns.iter().any(|a| open(a)) || open(&ret_ann) {
                param_anns
                    .iter_mut()
                    .filter(|a| open(a))
                    .for_each(String::clear);
                if param_anns.iter().any(|a| !a.is_empty()) {
                    self.param_only.insert(fn_name, param_anns);
                }
                return;
            }
        }
        self.updates.insert(fn_name, (param_anns, ret_ann));
    }
}

/// `ann` with the call site's typevar bindings substituted, when the
/// callee is generic.
fn subst_ann(ann: &str, subst: Option<&[(String, String)]>) -> String {
    subst.map_or_else(|| ann.to_string(), |s| substitute_in_ann(ann, s))
}

fn subst_anns(anns: &[&str], subst: Option<&[(String, String)]>) -> Vec<String> {
    anns.iter().map(|a| subst_ann(a, subst)).collect()
}
