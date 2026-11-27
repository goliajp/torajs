//! The canonical ANNOTATION an un-annotated top-level initializer
//! registers under — `__fn(` / `__cls(` for a closure and the names
//! that alias one, `__inlobj(` for an object literal, the class name
//! for a `new C(…)`. Split out of `shape.rs`: that file's
//! subject is which primitive SLOT TYPE an initializer has, and these
//! answer a different question — what STRING both the checker's
//! pass_2 and the lowerer's K.3b resolve, so the two slots cannot
//! drift. Growing the two families in one file had taken it to 34
//! lines under the limit.

use crate::ast::type_ann::{kw, marker};
use crate::ast::{Ast, Expr, ExprId, PropKey, Stmt};
use crate::check_type_of_object_lit::same_property;

mod choice;
mod field;

pub use choice::{cell_choice_fn_canon, choice_of_unlike_cells};
use field::field_ann;

/// The canonical `__fn(P|..)->(R)` spelling for a lifted closure's
/// FnDecl, read off its param /
/// return anns. By the time the checker / lowerer consult this,
/// `preinfer_closure_sigs` has backfilled missing param anns with
/// `any` and inferred the return ann (or left `None` for a body
/// without value returns, which spells `void` — same mapping that
/// pass uses when publishing sigs). `None` when the decl is absent or
/// a param ann is still missing (a non-`__closure_*` decl this pass
/// never touched).
pub fn lifted_closure_fn_canon(ast: &Ast, fn_name: &str) -> Option<String> {
    ast.stmts.iter().find_map(|s| match s {
        Stmt::FnDecl {
            name,
            params,
            return_type,
            ..
        } if name == fn_name => {
            let mut anns: Vec<String> = Vec::with_capacity(params.len());
            // a promoted receiver stays out, as `closure_value_ty` keeps
            // it out of a local's type: the call lane adds the slot back
            let recv = ast.fnexpr_recv_fns.contains(fn_name);
            let skip = |p: &&crate::ast::Param| p.name == "__env" || (recv && p.name == "__this");
            for p in params.iter().filter(|p| !skip(p)) {
                // a rest parameter's own ann is the array spelling
                // (`number[]`) and the flag beside it makes it a rest:
                // spelled alone, `(...xs: number[]) => number` reads as
                // one array parameter. `__rest(` is how a rest reaches
                // a type ann everywhere else (`parser::type_ann_fn`).
                let a = p.type_ann.clone()?;
                anns.push(if p.is_rest { marker::rest(&a) } else { a });
            }
            let ret = match return_type {
                Some(rt) => rt.clone(),
                None => kw::void(),
            };
            Some(crate::ast::type_ann::fnsig::fn_type_ann(
                "__fn",
                &anns.join("|"),
                &ret,
            ))
        }
        _ => None,
    })
}

/// The same canonical spelling for a binding that
/// ALIASES a lifted-closure binding (`const c = k`). The alias
/// carries the identical value, so it must register under the
/// identical string: both the checker's pass_2 and the lowerer's
/// K.3b resolve what this answers, exactly as they do for the
/// closure init itself, and the two slots cannot drift.
///
/// Without it the alias registered as nothing, so a named-fn body
/// reading it answered "unknown identifier" — an ordinary
/// `const c = k; function give() { return c }` was a hard reject,
/// while the `any`-annotated spelling of the same program worked.
///
/// Follows a CHAIN of aliases (`const c = b; const b = a`),
/// making the same argument at every hop: the name must be declared
/// exactly once at top level, as a `let` / `const`. A second
/// declaration means the name at the alias site is not necessarily
/// the one found here; `var` is excluded for the reason every
/// sibling arm excludes it — its hoisted home is not this slot. A
/// name reached twice is a cycle and answers nothing.
///
/// An init that picks one of several cells (`c ? a : b`), itself or at
/// the end of the chain, answers the spelling they all share
/// ([`cell_choice_fn_canon`]).
pub fn closure_alias_fn_canon(ast: &Ast, init: ExprId) -> Option<String> {
    alias_canon(ast, init, &mut Vec::new())
}

/// [`closure_alias_fn_canon`] past the names `seen` already followed.
fn alias_canon<'a>(ast: &'a Ast, init: ExprId, seen: &mut Vec<&'a str>) -> Option<String> {
    let Expr::Ident(src) = ast.get_expr(init) else {
        return choice::choice_canon(ast, init, seen);
    };
    let mut name: &str = src;
    loop {
        if seen.contains(&name) {
            return None;
        }
        seen.push(name);
        let (init, ann) = unique_toplevel_binding(ast, name)?;
        // The source's own ANNOTATION is the string it registered
        // under, and it is not always its closure's decl canon: a
        // variadic FACE over a non-variadic closure (`const t:
        // (...xs: number[]) => R = (a: number) => …`) registers
        // rest-tail while the lifted decl spells one fixed
        // parameter. The alias holds that binding's value through
        // that binding's face, so the face is what it answers —
        // otherwise the two slots disagree about arity and the
        // alias's call takes a static dispatch the value cannot
        // serve. A non-fn-like ann (a named type alias) is not a
        // spelling this resolves, and falls through to the init.
        if let Some(a) = ann.filter(|a| crate::ast::is_fn_like_ann(a)) {
            return Some(a.to_string());
        }
        match ast.get_expr(init) {
            Expr::Closure { fn_name, .. } => return lifted_closure_fn_canon(ast, fn_name),
            Expr::Ident(next) => name = next,
            _ => return choice::choice_canon(ast, init, seen),
        }
    }
}

/// The one top-level `let` / `const` declaring `name`, with its init
/// and annotation — `None` when there is no such declaration or more
/// than one. `var` is not a candidate (its hoisted home is not this
/// slot), and a `var` of the same name does not make the `const`
/// ambiguous either: a program with both is not one this resolves.
pub fn unique_toplevel_binding<'a>(ast: &'a Ast, name: &str) -> Option<(ExprId, Option<&'a str>)> {
    let mut found: Option<(ExprId, Option<&'a str>)> = None;
    for s in crate::ast::toplevel_stmts_flat(ast) {
        let Stmt::LetDecl {
            name: decl,
            init,
            type_ann,
            is_var: false,
            ..
        } = s
        else {
            continue;
        };
        if decl != name {
            continue;
        }
        if found.is_some() {
            return None;
        }
        found = Some((*init, type_ann.as_deref()));
    }
    found
}

/// The canonical `__inlobj(f:T|...)` spelling for an all-literal-field
/// ObjectLit init (`let s = { a: 1, b: "x" }`). Both the checker's
/// pass_2 registration and the lowerer's K.3b slot inference resolve
/// the SAME string through their existing annotation pipelines, so
/// the two slots cannot drift (and the interned layout unifies with
/// an equivalent written annotation). `None` — keeping the binding
/// main-local — for any field that isn't a Number/String/Bool
/// literal or a lifted arrow, a computed-key / symbol / spread /
/// dunder sentinel name, or an empty literal (`{}`
/// is the dynobj-family idiom, left to the degrade passes).
///
/// A method-valued field carries its lifted fn's `__fn(...)->T`
/// spelling — the one a written `{ f: (x: number) => number }`
/// annotation resolves through too, and the `|` between its params
/// sits inside parens where `split_top_pipe`'s depth counter already
/// leaves it alone. Without this arm, ONE closure field kept the
/// whole binding main-local, so a named fn reading any field of it
/// got "unknown identifier" — which is what made `const thenable =
/// { then(res) {…} }` unreachable from every function in the file.
/// Variadic sigs stay out for the same reason the sibling arms keep
/// them out: their boxed-dual routing is a fn-local table.
pub fn objlit_literal_inlobj_ann(ast: &Ast, init: ExprId) -> Option<String> {
    let Expr::ObjectLit { fields } = ast.get_expr(init) else {
        return None;
    };
    if fields.is_empty() {
        return None;
    }
    let mut parts: Vec<(PropKey, String)> = Vec::with_capacity(fields.len());
    for (key, val) in fields {
        let fname = key.as_str()?;
        // an accessor rides under its parser key (`__getter_v`), its
        // body lifted as a receiver-first method like any other
        let accessor = (fname.starts_with("__getter_") || fname.starts_with("__setter_"))
            && matches!(ast.get_expr(*val), Expr::Closure { fn_name, .. }
                if ast.fnexpr_recv_fns.contains(fn_name));
        if fname.starts_with("__") && !accessor {
            return None;
        }
        // the layout the checker gives the literal, member for member
        let ann = field_ann(ast, *val)?;
        same_property::define(&mut parts, key, ann);
    }
    let parts: Vec<String> = (parts.iter())
        .map(|(k, ann)| format!("{}:{ann}", crate::ast::type_ann::literal::spell_member(k)))
        .collect();
    Some(marker::inlobj(&parts))
}
