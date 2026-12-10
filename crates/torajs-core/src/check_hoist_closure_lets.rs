//! Forward references between closure bindings in one statement list —
//! two arrows that call each other:
//!
//! ```text
//! const isEven = (n) => n === 0 ? true  : isOdd(n - 1);
//! const isOdd  = (n) => n === 0 ? false : isEven(n - 1);
//! ```
//!
//! `isEven`'s capture list names `isOdd`, which is not declared until
//! the next statement, so resolving captures against the scope as it
//! stands answers "unknown identifier". ES hoists `let` / `const` to the
//! top of their block (in TDZ until the declaration runs), and both
//! bodies only execute after both declarations have, so nothing here is
//! actually being read early.
//!
//! [`crate::check_stmt_let_decl`] handles the SELF-reference case one
//! statement at a time and declares into the scope proper. This pass
//! covers what a single statement cannot see — a peer declared LATER —
//! and deliberately keeps its answers in a side table rather than in
//! `scopes`, so the real declare each binding eventually performs stays
//! an ordinary first declaration and a genuine redeclaration still
//! reports as one.
//!
//! The captured binding need not be a closure itself:
//!
//! ```text
//! const g = () => o.v;
//! const o = { v: 3 };
//! ```
//!
//! is the same shape with the same answer — both declarations run
//! before anything calls `g`. Such a binding takes its type from its
//! annotation, or from its initializer when it has none.
//!
//! Narrow either way: only bindings some closure in the same list
//! actually captures, and for the ordinary ones only when that closure
//! was declared EARLIER (a later one finds the binding in scope on its
//! own, and hoisting it would answer a question nobody asked).

mod collect;

use std::collections::{HashMap, HashSet};

use crate::ast::{Ast, ExprId, Stmt};
use crate::check::{Checker, LocalInfo, Type};
use crate::check_stmt_let_decl::cast_slot::checked_keeps_box;
use collect::collect;

/// A binding hoisted ahead of its declaration.
#[derive(Clone)]
pub(crate) struct Hoisted {
    pub(crate) ty: Type,
    /// The scope its declaration lands in, while the checker is in the
    /// function whose list declares it. A capture of the name resolves
    /// here ahead of any binding an outer scope or the globals hold:
    /// that one is shadowed from the list's entry on (§14.2.2,
    /// §14.7.4.2). `None` for the module's own list and for a list of
    /// an enclosing function, which only answers what nothing else does
    /// (a function body reaches outer bindings through its captures).
    pub(crate) depth: Option<usize>,
}

/// Which statement list [`enter_frame`] is entering.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Frame {
    /// A block, `for` head, `try` or `switch` body: same function, a
    /// scope pushed for it.
    Block,
    /// A function or closure body, checked against a fresh scope stack.
    Body,
    /// The module's top-level list.
    Module,
}

/// Fill the checker's hoist table from `stmts` and answer the previous
/// contents — the caller restores them when the list is done, so a name
/// hoisted for one block cannot answer a capture in an unrelated one.
/// `stmts` is a block, a `for` head, a `try` or a `switch` body.
pub(crate) fn enter(checker: &mut Checker, ast: &Ast, stmts: &[Stmt]) -> HashMap<String, Hoisted> {
    enter_frame(checker, ast, stmts, Frame::Block)
}

/// [`enter`] for a function or closure body.
pub(crate) fn enter_body(
    checker: &mut Checker,
    ast: &Ast,
    stmts: &[Stmt],
) -> HashMap<String, Hoisted> {
    enter_frame(checker, ast, stmts, Frame::Body)
}

/// [`enter`] for the module's top-level list.
pub(crate) fn enter_module(
    checker: &mut Checker,
    ast: &Ast,
    stmts: &[Stmt],
) -> HashMap<String, Hoisted> {
    enter_frame(checker, ast, stmts, Frame::Module)
}

fn enter_frame(
    checker: &mut Checker,
    ast: &Ast,
    stmts: &[Stmt],
    frame: Frame,
) -> HashMap<String, Hoisted> {
    let mut decls: Vec<(&str, &str, &Option<String>)> = Vec::new();
    let mut plain: Vec<(&str, &Option<String>, crate::ast::ExprId)> = Vec::new();
    let mut captured: HashSet<&str> = HashSet::new();
    collect(ast, stmts, &mut decls, &mut plain, &mut captured);
    let saved = std::mem::take(&mut checker.hoisted_closure_lets);
    if saved.is_empty() && decls.is_empty() && plain.is_empty() {
        return saved;
    }
    checker.hoisted_closure_lets = saved.clone();
    if frame == Frame::Body {
        // the outer scope depths name a stack this body does not see
        for h in checker.hoisted_closure_lets.values_mut() {
            h.depth = None;
        }
    }
    let depth = (frame != Frame::Module).then(|| checker.scopes.len() - 1);
    for (name, type_ann, init) in plain {
        // An annotation is the binding's own answer; without one the
        // init's type is it. Typing that expression early can fail
        // when it references the list's OWN earlier declarations
        // (`let iterable = {...}; let iterator = f(iterable)` — at
        // hoist time nothing in the list is in scope yet), so a
        // failure hoists `Any` instead of giving up: the capture
        // resolves, and a genuinely-bad init still errors when the
        // declaration statement itself re-types it. `type_of` only
        // caches into `expr_types`, which the ordinary pass over
        // this statement overwrites with the same answer.
        let ty = plain_ty(checker, ast, type_ann, init);
        checker
            .hoisted_closure_lets
            .insert(name.to_string(), Hoisted { ty, depth });
    }
    for (name, fn_name, type_ann) in decls {
        if !captured.contains(name) {
            continue;
        }
        // Same gate as the self-reference pre-declare: an `any`-annotated
        // binding does not take a closure slot, so admitting it here
        // would only move an honest type error to lower time.
        if let Some(ann) = type_ann
            && !matches!(
                crate::check_type_ann::resolve_type_ann_full(
                    ann,
                    &checker.aliases,
                    &[],
                    &checker.generic_alias_decls,
                ),
                Some(Type::Function(..))
            )
        {
            continue;
        }
        // a signature that does not resolve still shadows: the capture
        // names this binding either way, and the declaration reports it
        let ty = crate::check_type_of_fn::closure_sig(ast, fn_name, checker)
            .map_or(Type::Any, |sig| sig.value_ty);
        checker
            .hoisted_closure_lets
            .insert(name.to_string(), Hoisted { ty, depth });
    }
    saved
}

/// The type an ordinary captured binding hoists with, `any` when its
/// initializer does not type yet, or asserts an `any` value to a layout
/// (`check_stmt_let_decl::cast_slot::cast_keeps_box`).
fn plain_ty(checker: &mut Checker, ast: &Ast, type_ann: &Option<String>, init: ExprId) -> Type {
    let ty = match type_ann {
        Some(ann) => annotated_ty(checker, ast, ann, init),
        None => {
            // Speculative: the list's own earlier declarations are
            // not in scope yet, so a closure walked here must be
            // walked again by the statement itself
            // (`closure_walk_memo` stays empty for it).
            checker.speculative_depth += 1;
            let t = checker.type_of(ast, init).ok();
            checker.speculative_depth -= 1;
            t.filter(|t| !checked_keeps_box(checker, ast, t, init))
        }
    };
    ty.unwrap_or(Type::Any)
}

/// The type a binding annotated `ann` hoists with: the annotation, or
/// `any` when it holds the `any` value `init` answers or asserts, as its
/// own declaration will (`check_stmt_let_decl::any_layout_slot::holds_any`).
fn annotated_ty(checker: &mut Checker, ast: &Ast, ann: &str, init: ExprId) -> Option<Type> {
    let ty = crate::check_type_ann::resolve_type_ann_full(
        ann,
        &checker.aliases,
        &[],
        &checker.generic_alias_decls,
    )?;
    // speculative for the reason the unannotated arm gives
    checker.speculative_depth += 1;
    let typed = checker.type_of(ast, init).is_ok();
    checker.speculative_depth -= 1;
    let widened = checker.cross_type_widened.contains(&init);
    let held = typed
        && (checked_keeps_box(checker, ast, &ty, init)
            || crate::check_stmt_let_decl::any_layout_slot::holds_any(
                (&ty, &ty),
                (Some(ann), init),
                (ast, &checker.expr_types),
                (widened, false),
            ));
    Some(if held { Type::Any } else { ty })
}

/// The type of the hoisted binding a capture of `name` resolves to
/// ahead of the scopes and the globals: one this function's list
/// declares in a scope deeper than any binding an ordinary lookup finds.
pub(crate) fn shadowing(checker: &Checker, name: &str) -> Option<Type> {
    shadowed(checker, name).then(|| checker.hoisted_closure_lets[name].ty.clone())
}

fn shadowed(checker: &Checker, name: &str) -> bool {
    let Some(depth) = checker.hoisted_closure_lets.get(name).and_then(|h| h.depth) else {
        return false;
    };
    !matches!(checker.lookup_with_depth(name), Some((_, found)) if found >= depth)
}

/// The scope binding a closure's capture of `name` refers to: none
/// while a later declaration of the enclosing list shadows it.
pub(crate) fn capture_lookup(checker: &Checker, name: &str) -> Option<LocalInfo> {
    (!shadowed(checker, name)).then(|| checker.lookup(name))?
}

/// [`capture_lookup`]'s binding, to write back what the body did to it.
pub(crate) fn capture_binding_mut<'c>(
    checker: &'c mut Checker,
    name: &str,
) -> Option<&'c mut LocalInfo> {
    if shadowed(checker, name) {
        return None;
    }
    checker
        .scopes
        .iter_mut()
        .rev()
        .find_map(|s| s.get_mut(name))
}
