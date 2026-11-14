//! 393-03 — nested `function*` declarations (inside a block or a
//! fn body) lift to the top level BEFORE the generator desugar
//! claims its decls: the claim walk (`collect_generator_fn_decls`)
//! reads top-level FnDecls only, so an unlifted nested generator
//! kept its `yield` and died loud at check ("yield is only valid
//! inside a `function*` generator body").
//!
//! Why not the general `desugar_nested_fns` pass, earlier: its
//! pipeline position AFTER `desugar_capturing_nested_fns` is
//! load-bearing — running it before the capturing lane would lift
//! (and so break) every capturing nested fn. Generators never reach
//! that stage at all (the desugar in the parse-time pipeline
//! consumes them), so a generator-only lift here competes with no
//! one. A nested generator that CAPTURES an enclosing local never
//! reaches this lift: `hoist_gen_fn_exprs_decls` (rotation 634)
//! has already turned it into a marked generator expression, and
//! the expression hoist gave it the wrapper route.

use std::collections::{HashMap, HashSet};

use super::nested_fns_idents::{rewrite_idents_in_body, rewrite_idents_in_stmt};
use super::stmt_nested_lists::for_each_nested_vec_mut;
use super::{Ast, Expr, Stmt};

/// Lift every nested `is_generator` FnDecl to the top level under a
/// mangled name (`__nestedgen_<parent>_<name>_<uid>`), rewriting the
/// parent's references and the lifted body's own (self-recursion).
/// The original site becomes an empty Block. Block-scoped semantics
/// are the plain ES2015 ones — no Annex B branch carve-outs apply
/// to generator declarations.
///
/// Two claim surfaces, same logic: the top-level stmt spine (nested
/// blocks / fn bodies), and every `Expr::ArrowFn` body in the expr
/// arena — arrow bodies hang off ExprIds the stmt spine never sees,
/// so a `function* g() {}` inside `() => { ... }` kept its `yield`
/// and died loud at check exactly like the pre-393-03 nested form.
/// A flat arena scan covers every nesting depth (each arrow owns an
/// arena slot), the `hoist_gen_fn_exprs` walk shape.
pub(super) fn lift_nested_generators(ast: &mut Ast) {
    let mut counter = 0u32;
    // Cloned up front — the collect closure below runs while `ast`
    // is also needed mutably by the rewrite calls right after it.
    let ast_async_gens = ast.async_generator_fns.clone();
    let mut top = std::mem::take(&mut ast.stmts);
    let mut all_lifted: Vec<Stmt> = Vec::new();
    // The mangled names of lifted ASYNC generators. `async_generator_fns`
    // is keyed by NAME, and a dozen sites read it to tell an async
    // generator from a plain one — the factory must not be
    // Promise-wrapped, its `.constructor` answers a different kind,
    // and the fn-value lanes leave it alone. Lifting without carrying
    // the entry left the mangled decl looking like a SYNC generator to
    // every one of them, which is the SIGSEGV the previous attempt
    // recorded. Same carry `check_monomorph_closures` makes when it
    // clones a generic body.
    let mut lifted_async: Vec<String> = Vec::new();
    for stmt in top.iter_mut() {
        let parent = match stmt {
            Stmt::FnDecl { name, .. } => name.clone(),
            _ => "__top".to_string(),
        };
        let mut renames: HashMap<String, String> = HashMap::new();
        let mut lifted: Vec<Stmt> = Vec::new();
        claim_generators_in(
            stmt,
            &parent,
            &mut counter,
            &ast_async_gens,
            &mut renames,
            &mut lifted,
            &mut lifted_async,
        );
        carry_name_tables(ast, &renames, &lifted);
        if !renames.is_empty() {
            // The stmt rewriter has no FnDecl arm (the general
            // nested-fns pass hands FnDecl BODIES to the body
            // rewriter separately) — mirror that split here.
            match &mut *stmt {
                Stmt::FnDecl { body, .. } => rewrite_idents_in_body(ast, body, &renames, true),
                other => rewrite_idents_in_stmt(ast, other, &renames, true),
            }
            remap_parser_gen_anns(stmt, &renames);
            for lf in lifted.iter_mut() {
                if let Stmt::FnDecl { body, .. } = lf {
                    rewrite_idents_in_body(ast, body, &renames, true);
                    remap_parser_gen_anns(lf, &renames);
                }
            }
        }
        all_lifted.extend(lifted);
    }
    // Arena surface — arrow bodies. Each body is taken out whole
    // (no aliasing against the rewrite calls that need `ast`),
    // wrapped in a Block so the claim walk offers the body's OWN
    // list too (it is not a top-level list), then put back. A
    // generator that captures an arrow local never reaches here:
    // `hoist_gen_fn_exprs_decls` converted it.
    for i in 0..ast.exprs.len() {
        let body_taken = match &mut ast.exprs[i] {
            Expr::ArrowFn { body, .. } => std::mem::take(body),
            _ => continue,
        };
        let mut renames: HashMap<String, String> = HashMap::new();
        let mut lifted: Vec<Stmt> = Vec::new();
        let mut block = Stmt::Block(body_taken);
        claim_generators_in(
            &mut block,
            "__arrow",
            &mut counter,
            &ast_async_gens,
            &mut renames,
            &mut lifted,
            &mut lifted_async,
        );
        carry_name_tables(ast, &renames, &lifted);
        if !renames.is_empty() {
            rewrite_idents_in_stmt(ast, &mut block, &renames, true);
            remap_parser_gen_anns(&mut block, &renames);
            for lf in lifted.iter_mut() {
                if let Stmt::FnDecl { body, .. } = lf {
                    rewrite_idents_in_body(ast, body, &renames, true);
                    remap_parser_gen_anns(lf, &renames);
                }
            }
        }
        let Stmt::Block(body_back) = block else {
            unreachable!();
        };
        let Expr::ArrowFn { body, .. } = &mut ast.exprs[i] else {
            unreachable!();
        };
        *body = body_back;
        all_lifted.extend(lifted);
    }
    top.extend(all_lifted);
    ast.stmts = top;
    for m in lifted_async {
        ast.async_generator_fns.insert(m);
    }
}

/// The name-keyed tables a lifted generator still needs under its
/// mangled name: the source spelling `.name` answers (the mint is not
/// a name any source can spell) and the destructuring-param prefix the
/// generator prep moves into the state machine (without it the pattern
/// stays in the body and reads a param the prep already consumed).
/// The prefix is read from the declaration's own row: the source name
/// may be another generator's too.
fn carry_name_tables(ast: &mut Ast, renames: &HashMap<String, String>, lifted: &[Stmt]) {
    for lf in lifted {
        let Stmt::FnDecl {
            name: new, span, ..
        } = lf
        else {
            continue;
        };
        let Some((old, _)) = renames.iter().find(|(_, m)| *m == new) else {
            continue;
        };
        ast.nested_fn_names.insert(new.clone(), old.clone());
        let key = (old.clone(), span.start, span.end);
        if let Some(&n) = ast.gen_param_destr_prefix_at.get(&key) {
            ast.gen_param_destr_prefix.insert(new.clone(), n);
        }
    }
}

/// The shared claim walk — every nested `function*` decl under
/// `stmt` swaps for an empty Block and lands in `lifted` under its
/// mangled top-level name.
fn claim_generators_in(
    stmt: &mut Stmt,
    parent: &str,
    counter: &mut u32,
    async_gens: &HashSet<String>,
    renames: &mut HashMap<String, String>,
    lifted: &mut Vec<Stmt>,
    lifted_async: &mut Vec<String>,
) {
    for_each_nested_vec_mut(stmt, &mut |list| {
        for slot in list.iter_mut() {
            let Stmt::FnDecl {
                name,
                is_generator: true,
                ..
            } = slot
            else {
                continue;
            };
            if name.starts_with("__nestedgen_") {
                continue;
            }
            // A nested ASYNC generator lifts like any other now; what
            // used to stop it is that its channel is keyed by the
            // ORIGINAL name in `async_generator_fns`, so the mangled
            // decl read as a SYNC generator everywhere downstream.
            // The mangled name is recorded and the caller registers it.
            let is_async = async_gens.contains(name.as_str());
            let mangled = format!("__nestedgen_{parent}_{name}_{counter}");
            *counter += 1;
            if is_async {
                lifted_async.push(mangled.clone());
            }
            renames.insert(name.clone(), mangled.clone());
            let taken = std::mem::replace(slot, Stmt::Block(Vec::new()));
            let Stmt::FnDecl {
                type_params,
                params,
                return_type,
                body,
                span,
                ..
            } = taken
            else {
                unreachable!();
            };
            lifted.push(Stmt::FnDecl {
                name: mangled,
                type_params,
                params,
                return_type,
                body,
                is_generator: true,
                span,
            });
        }
    });
}

/// The parser's for-of fast path bakes `__Gen%<name>` /
/// `__step_<name>` annotations at PARSE time, spelling the original
/// generator name — remap them alongside the ident references, or
/// the hoisted iterator binding points at a class the (post-lift)
/// desugar never mints ("unknown type `__Gen%inner`").
fn remap_parser_gen_anns(s: &mut Stmt, renames: &HashMap<String, String>) {
    for_each_nested_vec_mut(s, &mut |list| {
        for st in list.iter_mut() {
            let Stmt::LetDecl {
                type_ann: Some(ann),
                ..
            } = st
            else {
                continue;
            };
            for (old, new) in renames {
                if *ann == crate::ast::desugar_names::gen_class(&old) {
                    *ann = crate::ast::desugar_names::gen_class(&new);
                } else if *ann == format!("__step_{old}") {
                    *ann = format!("__step_{new}");
                }
            }
        }
    });
}
