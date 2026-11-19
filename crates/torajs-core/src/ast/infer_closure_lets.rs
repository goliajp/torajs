//! Let-declaration annotation collectors feeding
//! `infer_anonymous_closure_params`'s receiver table (split from
//! infer_closure_params.rs when the mapset forEach seed arm pushed
//! the file past the 500-line limit): `collect_let_anns` gathers
//! explicit `let x: T` annotations, `collect_let_init_anns` infers
//! them from literal / `new Map<K, V>()` init shapes.

pub(super) mod hints;

use super::infer_closure_params::Collisions;
use super::type_ann::{array, kw};
use super::{Ast, Expr, ExprId, PropKey, Stmt};

/// The annotation a literal / declared-return call / `new Map<K, V>()`
/// initializer gives an unannotated binding.
pub(super) fn let_init_ann(
    ast: &Ast,
    eid: ExprId,
    declared_rets: &std::collections::HashMap<String, String>,
) -> Option<String> {
    match ast.get_expr(eid) {
        Expr::Number(_) => Some(kw::number()),
        Expr::String(_) => Some(kw::string()),
        Expr::Bool(_) => Some(kw::boolean()),
        // every element has to name the same type: the first alone
        // reads a tuple such as `["hour", 1n]` as `string[]`
        Expr::Array(els) if !els.is_empty() => {
            let first = let_init_ann(ast, els[0], declared_rets)?;
            els[1..]
                .iter()
                .all(|e| let_init_ann(ast, *e, declared_rets).as_deref() == Some(first.as_str()))
                .then(|| array::suffix_array(first))
        }
        // a call to a function that declares what it returns,
        // including the factory a `new C()` has become by now, so
        // `const c = new C()` binds `C` and a method call on one
        // of its fields has a receiver type; only a declared return
        // counts: a sniffed one is a guess, and this table is read
        // as if it were an annotation
        Expr::Call { callee, .. } => match ast.get_expr(*callee) {
            Expr::Ident(fname) => declared_rets.get(fname).cloned(),
            _ => None,
        },
        // `new Map<string, number>()` / `new Set<number>()`: the
        // explicit instantiation spelling carried on the New node
        // is the binding's ann (`Map<string|number>`, the same
        // flat form parse_type_ann produces)
        Expr::New {
            class_name,
            type_args,
            ..
        } if matches!(class_name.as_str(), "Map" | "Set") && !type_args.is_empty() => {
            Some(array::generic(class_name, type_args))
        }
        _ => None,
    }
}

/// Walk `body` collecting `let name = <init>` shapes where the init is a
/// literal whose type can be inferred (number / string / boolean / array
/// of any of those). Populates `out` with `name → "T[]" / "T"` strings,
/// matching the format used by `infer_anonymous_closure_params`'s
/// `infer_lit_ann` helper. Used so unannotated top-level lets still feed
/// the closure-param inference pass.
pub(super) fn collect_let_init_anns<'a>(
    ast: &Ast,
    body: &'a [Stmt],
    declared_rets: &std::collections::HashMap<String, String>,
    out: &mut std::collections::HashMap<String, String>,
    coll: &mut Collisions<'a>,
) {
    for s in body {
        let one = std::slice::from_ref;
        match s {
            Stmt::LetDecl {
                name,
                type_ann: None,
                init,
                ..
            } => {
                if let Some(ann) = let_init_ann(ast, *init, declared_rets) {
                    coll.annotated(out.insert(name.clone(), ann.clone()), &ann);
                }
            }
            Stmt::Block(stmts) | Stmt::Multi(stmts) => {
                collect_let_init_anns(ast, stmts, declared_rets, out, coll)
            }
            Stmt::If {
                then_branch,
                else_branch,
                ..
            } => {
                collect_let_init_anns(ast, one(then_branch.as_ref()), declared_rets, out, coll);
                if let Some(eb) = else_branch {
                    collect_let_init_anns(ast, one(eb.as_ref()), declared_rets, out, coll);
                }
            }
            Stmt::While { body, .. } | Stmt::DoWhile { body, .. } | Stmt::Labeled { body, .. } => {
                collect_let_init_anns(ast, one(body.as_ref()), declared_rets, out, coll);
            }
            Stmt::For { init, body, .. } => {
                if let Some(i) = init {
                    collect_let_init_anns(ast, one(i.as_ref()), declared_rets, out, coll);
                }
                collect_let_init_anns(ast, one(body.as_ref()), declared_rets, out, coll);
            }
            _ => {}
        }
    }
}

/// Walk `body` for annotated `let` / `const` declarations, filling two
/// tables from the same visit:
///
/// - `out` — binding name → annotation, the receiver table the HOF arms
///   read (`const a: number[] = …; a.map(x => …)`).
/// - `closure_hints` — for a binding whose init IS a closure, the
///   LIFTED closure's name → that same annotation. `const g: (n: number)
///   => number = (n) => n` contextually types the arrow's params from
///   its target type, the way TS does; without it the unannotated param
///   keeps its `any` default while the call site dispatches through the
///   annotation's signature, and the two ABIs disagree.
///
/// One walk, two outputs, on purpose: a second copy of this control-flow
/// recursion is a copy that drifts.
pub(super) fn collect_let_anns<'a>(
    ast: &Ast,
    body: &'a [Stmt],
    out: &mut std::collections::HashMap<String, String>,
    closure_hints: &mut std::collections::HashMap<String, String>,
    coll: &mut Collisions<'a>,
) {
    for s in body {
        match s {
            Stmt::LetDecl {
                name,
                type_ann: None,
                ..
            } => coll.unannotated(name),
            Stmt::LetDecl {
                name,
                type_ann: Some(ann),
                init,
                ..
            } => {
                coll.annotated(out.insert(name.clone(), ann.clone()), ann);
                // Both post-lift shapes, as at the call-arg positions:
                // `Expr::Closure` when the arrow captured something,
                // a bare ident at the lifted FnDecl when it did not.
                if let Some(fn_name) = lifted_closure_name(ast, *init) {
                    closure_hints.insert(fn_name, ann.clone());
                }
                seed_container_field_hints(ast, ann, *init, closure_hints);
            }
            // a nested fn's lets are its own; every other compound form
            // is walked, the async Try `desugar_async` wraps a body in
            // included
            Stmt::FnDecl { .. } => coll.nested_fn(s),
            _ => {
                coll.heads(s);
                crate::ast::stmt_nested_lists::for_each_nested_list(s, &mut |list| {
                    collect_let_anns(ast, list, out, closure_hints, coll)
                })
            }
        }
    }
}

/// The lifted closure an initializer names, in either post-lift shape:
/// `Expr::Closure` when the arrow captured something, a bare ident at
/// the lifted FnDecl when it did not.
///
/// A comma expression's value is its last operand, and so is the type
/// the context gives it (`fs.push((yield 0, () => i))`).
pub(super) fn lifted_closure_name(ast: &Ast, init: ExprId) -> Option<String> {
    match ast.get_expr(init) {
        Expr::Closure { fn_name, .. } => Some(fn_name.clone()),
        Expr::Ident(n) if n.starts_with("__closure_") => Some(n.clone()),
        Expr::Sequence { right, .. } => lifted_closure_name(ast, *right),
        _ => None,
    }
}

/// The same contextual typing, carried into an object or array
/// literal: `const o: { f: (a: number) => number } = { f: (a) => … }`
/// and `const fs: ((n: number) => number)[] = [(n) => …]`. Nested
/// literals recurse, so a field whose type is another object type
/// carries its own fields' types inward too.
///
/// Only the direct binding was carrying its annotation inward, so an
/// arrow written straight into a field or an element kept the default
/// its params get with no context — which is `string`. The call site
/// still dispatched through the declared signature, so the two sides
/// disagreed about what a parameter even is: `o.f(3)` read the number
/// as a Str pointer and `typeof a` answered "string" inside a field
/// declared `(a: number) => number`.
///
/// Field annotations come from a named `TypeDecl` or an inline object
/// type; an array annotation is its element type with the `[]` taken
/// off. Anything that does not resolve to a fn type is skipped, and a
/// param the author annotated still wins downstream — the applier is
/// the same one the direct-binding hint goes through.
pub(super) fn seed_container_field_hints(
    ast: &Ast,
    ann: &str,
    init: ExprId,
    closure_hints: &mut std::collections::HashMap<String, String>,
) {
    match ast.get_expr(init) {
        Expr::ObjectLit { fields } => {
            let Some(field_anns) = resolve_object_field_anns(ast, ann) else {
                return;
            };
            for (fname, fexpr) in fields {
                let Some(fann) = field_anns.get(fname) else {
                    continue;
                };
                match lifted_closure_name(ast, *fexpr) {
                    Some(fn_name) => {
                        closure_hints.insert(fn_name, fann.clone());
                    }
                    None => seed_container_field_hints(ast, fann, *fexpr, closure_hints),
                }
            }
        }
        Expr::Array(elems) => {
            let Some(elem_ann) = array_elem_ann(ann) else {
                return;
            };
            for e in elems {
                match lifted_closure_name(ast, *e) {
                    Some(fn_name) => {
                        closure_hints.insert(fn_name, elem_ann.to_string());
                    }
                    None => seed_container_field_hints(ast, elem_ann, *e, closure_hints),
                }
            }
        }
        _ => {}
    }
}

/// The element annotation of an array annotation, in either spelling:
/// `T[]` or `Array<T>`. Both are the same type, so an arrow stored into
/// one takes its element type exactly as it does from the other; the
/// `Array<F>` spelling used to give it no context at all, and the
/// arrow's unannotated params stayed `any` while the slot it was
/// stored into called them with the declared element types.
pub(super) fn array_elem_ann(ann: &str) -> Option<&str> {
    let ann = ann.trim();
    let elem = match array::suffix_array_elem(ann) {
        Some(e) => e.trim(),
        None => {
            let inner = array::generic_args(ann, "Array")?;
            // `Array<A> | Array<B>` also opens and closes like one; the
            // `>` of a fn-type's `->` is not a bracket
            let bytes = inner.as_bytes();
            let mut depth = 0i32;
            for (i, &b) in bytes.iter().enumerate() {
                match b {
                    b'<' => depth += 1,
                    b'>' if i == 0 || bytes[i - 1] != b'-' => depth -= 1,
                    _ => {}
                }
                if depth < 0 {
                    return None;
                }
            }
            inner.trim()
        }
    };
    // `((n: number) => number)[]` — the element type keeps the parens
    // the array suffix needed
    Some(
        elem.strip_prefix('(')
            .and_then(|t| t.strip_suffix(')'))
            .unwrap_or(elem),
    )
}

/// The declared annotation of field `fname` on an object typed `ann`.
/// The one lookup behind both the container walk above and the
/// receiver resolution in [`super::infer_closure_params`], so a field
/// type reads the same whether the arrow is written into it or handed
/// to a method on it.
pub(super) fn field_ann_of(ast: &Ast, ann: &str, fname: &str) -> Option<String> {
    resolve_object_field_anns(ast, ann)?
        .get(&PropKey::from(fname))
        .cloned()
}

/// Field name → annotation for an object type named by `ann`, whether
/// it is a `TypeDecl` name or an inline object type.
pub(super) fn resolve_object_field_anns(
    ast: &Ast,
    ann: &str,
) -> Option<std::collections::HashMap<PropKey, String>> {
    let ann = ann.trim();
    if let Some(fields) = crate::ast_collect_fn_closure_init::parse_inlobj_field_anns(ann) {
        return Some(
            fields
                .into_iter()
                .map(|(k, v)| (PropKey::from(k), v))
                .collect(),
        );
    }
    ast.stmts.iter().find_map(|s| match s {
        Stmt::TypeDecl { name, fields, .. } if name == ann => {
            Some(fields.iter().cloned().collect())
        }
        _ => None,
    })
}
