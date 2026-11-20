//! `var` hoisting pass — chunk 355, extracted from ast.rs.
//!
//! Pub entry `desugar_var_hoist` runs the P2.1 var-hoist pass per
//! ES spec §14.3.2.1 VariableStatement. Two walker helpers here
//! (`hoist_vars_in_block`, `collect_and_rewrite_var`) and the
//! nested-statement descent in the sibling `var_hoist_recurse`
//! implement the fn-body descent.

use super::var_hoist_recurse::hoist_recurse_stmt;
use super::{Expr, ExprId, Stmt};
use crate::ast::type_ann::kw;
use std::collections::HashSet;

mod destr_params;
mod keeps_type;
mod kept;
mod script_global_var;
pub use keeps_type::{keeps_type, keeps_type_early};
pub(crate) use kept::{count_var_names, fn_bound_names, kept_inits, script_bound_names};
pub use script_global_var::ScriptGlobalVar;

/// The initializers whose `var` keeps a typed slot, and those a
/// declaration holds only to type its slot (`Ast::type_only_inits`),
/// each of which has to be among them.
pub(super) struct Kept<'a> {
    typed: HashSet<ExprId>,
    type_only: &'a HashSet<ExprId>,
}

/// P2.1 — `var` hoisting pass per ES spec §14.3.2.1
/// VariableStatement. Walks every fn body + the top-level script
/// (taken as the implicit `main` body for hoisting purposes), finds
/// every `Stmt::LetDecl { is_var: true, .. }` (including deep inside
/// `if` / `while` / `for` / `block` / `switch` / `try` bodies), and:
///
///   1. Emits a synthetic `let <name>: <type_ann> = Uninit` at the top
///      of the enclosing fn-body / script. Pre-init reads return
///      undefined per spec (P1.3's Expr::Uninit → Type::Undefined
///      substrate makes this work).
///   2. Replaces the original site:
///      - If the original had an init: convert to `<name> = <init>`
///        assignment (Stmt::Expr wrapping Expr::Assign).
///      - If no init (`var x;`): remove the stmt entirely.
///   3. Same name declared multiple times in the same fn scope:
///      ONE hoisted decl + N assignments. Later decls' type anns
///      override earlier ones (last-write-wins matches JS shape).
///
/// `let` / `const` (is_var=false) are block-scoped per spec and not
/// touched by this pass.
pub fn desugar_var_hoist(ast: &mut super::Ast) {
    // Take stmts out so we can pass &mut ast.exprs and a separate
    // &mut Vec<Stmt> to the recursive helpers without aliasing.
    let mut top = std::mem::take(&mut ast.stmts);
    // Under the script goal every top-level `var` is also an own
    // property of the global object (§16.1.7), so the names are
    // recorded before the hoist rewrites the sites away. The GOAL, not strictness: a strict Script still
    // instantiates its `var`s on the global object.
    if ast.sloppy_script_goal {
        let mut counts: std::collections::HashMap<String, Vec<ExprId>> =
            std::collections::HashMap::new();
        count_var_names(&top, &mut counts);
        // Before the hoist rewrites sites (and before the eval-site
        // markers below add self-assignments): which names does the
        // program write at all? `ast.stmts` is taken, so the walk is
        // over `top`; no seed functions — the top-level list already
        // holds every lifted body.
        let assigned =
            crate::ssa_lower_closure_captures::collect_assigned_names_scoped(ast, top.iter(), &[]);
        // `function f() {} var f;` — the `var` re-declares the function's
        // binding (§16.1.7 step 8: a var name that is also a function
        // name is the function's), so the name is the FUNCTION's and
        // takes no data global: giving it one put a `GlobalRef("f")`
        // next to the function symbol `f` and the program died of
        // SIGBUS. `script_global_fns` makes the function's own
        // property on the object.
        let fn_names = super::script_global_fns::toplevel_fn_decl_names(&top);
        // A name tr minted (`__dstr_<n>` for a destructuring head, a
        // for-of temp) is no program binding: it neither reaches the
        // object nor takes the global home the object needs.
        // A `var f = v;` over `function f() {}` no longer reaches here:
        // `nested_fns_top` (rotation 640) gave that declaration a
        // mangled name and a head `var` of its own, so `f` is an
        // ordinary written `var` by now. What is left under a function
        // name is the init-less re-declaration, which rides the
        // parameter route below.
        for (name, sites) in counts {
            if super::is_synthesized_dunder(ast, &name) {
                continue;
            }
            if fn_names.contains(&name) {
                continue;
            }
            // A name every site of which came out of eval / Script text
            // takes that text's flavour and binds at its site; a name
            // the program wrote anywhere is a written `var`.
            let flavor = super::var_hoist_eval_sites::eval_flavor(&sites, &ast.eval_var_sites)
                .unwrap_or(ScriptGlobalVar::Declared);
            if !assigned.contains(&name)
                && sites
                    .iter()
                    .all(|e| matches!(ast.exprs[e.0 as usize], Expr::Uninit))
            {
                ast.script_global_writerless.insert(name.clone());
            }
            ast.script_global_var_names.entry(name).or_insert(flavor);
        }
        super::var_hoist_eval_sites::mark_eval_var_sites(&mut top, ast);
    }
    // Top-level script: hoist over `top` itself. The function names
    // ride as the pre-existing bindings a parameter list does: a
    // `var f;` over `function f() {}` mints no prelude slot (it
    // shadowed the function — `typeof f` answered `undefined` and
    // `f()` was "not a function", rotation 637).
    let bound = script_bound_names(ast, &top);
    let kept = hoist_vars_in_block(&mut top, &mut ast.exprs, &bound, &ast.type_only_inits);
    ast.var_typed_inits.extend(kept);
    // Each top-level FnDecl: hoist over its body. The parameter names
    // ride along — §10.2.11 step 28 gives a `var` that re-declares a
    // parameter the parameter's own binding (initialized from it),
    // so `function f(a = 0) { var a; }` declares nothing new.
    // A destructuring parameter's names ride along too (`destr_params`).
    for stmt in top.iter_mut() {
        if let Stmt::FnDecl { body, params, .. } = stmt {
            let names = fn_bound_names(ast, params, body);
            let kept = hoist_vars_in_block(body, &mut ast.exprs, &names, &ast.type_only_inits);
            ast.var_typed_inits.extend(kept);
            destr_params::make_written_mutable(ast, body);
        }
    }
    ast.stmts = top;
    // The walkers above mint straight into the arena; give each minted
    // node the span `Ast::add_expr` would have, so every later node's
    // span lands at its own id.
    let sentinel = crate::lexer::Span { start: 0, end: 0 };
    ast.expr_spans.resize(ast.exprs.len(), sentinel);
}

/// Walks `body` recursively, collects every `is_var: true` LetDecl's
/// (name, type_ann), and rewrites the original site to either an
/// assignment (if the decl had an init) or a no-op. Returned hoisted
/// decls are inserted at the top of `body`. Answers the initializers
/// of the `var`s the escape hatch kept in a typed slot.
fn hoist_vars_in_block(
    body: &mut Vec<Stmt>,
    exprs: &mut Vec<Expr>,
    params: &[String],
    type_only: &HashSet<ExprId>,
) -> Vec<ExprId> {
    use std::collections::BTreeMap;
    let kept = Kept {
        typed: kept_inits(body, params, |ann, init| {
            keeps_type(ann, &exprs[init.0 as usize])
        }),
        type_only,
    };
    // A parameter name is already the fn's binding: the `var` site
    // becomes an assignment onto it (or nothing, for a bare `var a;`),
    // and no prelude slot is minted — a second declaration of the
    // name in the same scope is what the checker refuses.
    let mut hoisted: BTreeMap<String, Option<String>> =
        params.iter().map(|p| (p.clone(), None)).collect();
    collect_and_rewrite_var(body, &mut hoisted, exprs, &kept);
    let kept: Vec<ExprId> = kept.typed.into_iter().collect();
    for p in params {
        hoisted.remove(p);
    }
    if hoisted.is_empty() {
        return kept;
    }
    let mut prelude: Vec<Stmt> = Vec::with_capacity(hoisted.len());
    for (name, _user_ann) in hoisted {
        let init = ExprId(exprs.len() as u32);
        exprs.push(Expr::Uninit);
        // Hoisted vars are ALWAYS Type::Any-typed slots regardless
        // of user annotation. Two reasons:
        //   1. The pre-init read returns undefined per spec, which
        //      doesn't fit Type::Number / Array<Number> / etc. Any
        //      fits because Undefined is a valid Any-tag.
        //   2. var's runtime type can change across reassignments
        //      (`var x = 1; x = "hello"` is legal JS); Any covers
        //      both. The user's annotation is treated as a hint for
        //      the eventual value, not a slot constraint.
        // User-typed slots that need precise types should use `let`
        // (block-scoped) which keeps its annotation.
        prelude.push(Stmt::LetDecl {
            mutable: true,
            name,
            type_ann: Some(kw::any()),
            init,
            is_var: false, // already hoisted; downstream sees a regular let
        });
    }
    // after a "use strict" prologue, which has to stay the body's head
    let at = super::sloppy_this_prologue::directive_prologue_len(body, exprs);
    body.splice(at..at, prelude);
    kept
}

pub(super) fn collect_and_rewrite_var(
    stmts: &mut Vec<Stmt>,
    hoisted: &mut std::collections::BTreeMap<String, Option<String>>,
    exprs: &mut Vec<Expr>,
    kept: &Kept<'_>,
) {
    let mut new_stmts: Vec<Stmt> = Vec::with_capacity(stmts.len());
    let drained = std::mem::take(stmts);
    for s in drained {
        match s {
            Stmt::LetDecl {
                mutable,
                name,
                type_ann,
                init,
                is_var: true,
            } => {
                // Rotation 205 — a re-declared name converts to an
                // assignment onto the existing binding — ES's
                // one-shared-binding semantics.
                let redeclared = hoisted.contains_key(&name);
                // Which declarators keep a typed `let` is settled for
                // the whole scope up front (`kept_inits`): only a
                // single-declaration name, never in a NESTED list
                // (rotation 264 — `try { var x = [] } x` must see it),
                // and never a name the scope already binds.
                if kept.typed.contains(&init) {
                    new_stmts.push(Stmt::LetDecl {
                        mutable,
                        name,
                        type_ann,
                        init,
                        is_var: false,
                    });
                    continue;
                }
                // the assignment left where the declaration stood runs
                // this initializer; one more here would run it twice
                assert!(
                    !kept.type_only.contains(&init),
                    "var_hoist: `{name}` holds its initializer only for its slot's type, \
                     but the hoist no longer keeps its declaration"
                );
                if !redeclared {
                    hoisted.insert(name.clone(), None);
                }
                if !matches!(exprs[init.0 as usize], Expr::Uninit) {
                    let target_id = ExprId(exprs.len() as u32);
                    exprs.push(Expr::Ident(name));
                    let assign_id = ExprId(exprs.len() as u32);
                    exprs.push(Expr::Assign {
                        target: target_id,
                        value: init,
                    });
                    new_stmts.push(Stmt::Expr(assign_id));
                }
            }
            mut other => {
                hoist_recurse_stmt(&mut other, hoisted, exprs, kept);
                new_stmts.push(other);
            }
        }
    }
    *stmts = new_stmts;
}

#[cfg(test)]
mod tests {
    use super::super::Ast;
    use super::*;
    use crate::lexer::tokenize;
    use crate::parser::parse;

    fn hoisted_ast(src: &str) -> Ast {
        let tokens = tokenize(src).expect("lex");
        let mut ast = parse(src, &tokens).expect("parse");
        desugar_var_hoist(&mut ast);
        ast
    }

    fn count_letdecls(ast: &Ast, name: &str) -> usize {
        ast.stmts
            .iter()
            .filter(|s| matches!(s, Stmt::LetDecl { name: n, .. } if n == name))
            .count()
    }

    #[test]
    fn same_scope_var_redeclaration_dedups_to_one_let() {
        // rotation 205 — ES §14.3.2 one-shared-binding: the second
        // escape-hatch var converts to an assignment, not a second let
        let ast = hoisted_ast("var v = { a: 1 };\nvar v = { a: 2 };\n");
        assert_eq!(count_letdecls(&ast, "v"), 1);
    }

    #[test]
    fn mixed_hoist_then_escape_shape_dedups() {
        // first var hoists to the any-slot prelude; the second
        // (escape-shape) must assign onto it, not redeclare
        let ast = hoisted_ast("var w = 5;\nvar w = { a: 3 };\n");
        assert_eq!(count_letdecls(&ast, "w"), 1);
    }

    #[test]
    fn redeclaration_without_init_is_dropped() {
        let ast = hoisted_ast("var m = { x: 7 };\nvar m;\n");
        assert_eq!(count_letdecls(&ast, "m"), 1);
    }

    #[test]
    fn minted_nodes_keep_the_span_table_aligned() {
        let ast = hoisted_ast(
            "function f() {\n  var a = 1;\n  var a = 2;\n  return a;\n}\nvar b = f();\n",
        );
        assert_eq!(ast.expr_spans.len(), ast.exprs.len());
    }
}
