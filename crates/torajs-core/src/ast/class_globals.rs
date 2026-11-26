//! P4.prototype-chain Phase A — class-globals synthesis pass.
//!
//! Chunk 343 — extracted from ast.rs. The pass + its doc block (160
//! LOC body + 28 LOC docstring) lift cleanly into a single sibling.
//! ast.rs re-exports the entry so the external caller
//! (`crates/torajs-cli/src/repl.rs`) keeps its existing
//! `torajs_core::ast::synthesize_class_globals` path.

use super::unit_marks::UnitSource;
use super::{Ast, Expr, Stmt};
use crate::ast::type_ann::kw;
use emit::{collect_class_metadata, prologue_stmts};
use std::collections::HashSet;

#[path = "class_globals_emit.rs"]
mod emit;

pub(super) use emit::ClassMetadata;

/// r505 (A12) — the synthesized fn that holds every class's prologue
/// (the `__proto_<C>` / `__class_<C>` mints, the chain links, the
/// registers, the reifies). One fn for the whole program, called once
/// at the top of main.
///
/// Why a fn and not the top of main: the prologue's calls all
/// PRODUCE values (`dynobj_alloc`, the boxes, `str_alloc` for the
/// name), so no single call site can be assumed away by the linker
/// without a garbage register flowing into the next kernel; but the
/// `bl` to a void fn can (`cmd_build_elide_class` offers it under the
/// registry-reader guard next to the register sites), and a fn
/// nothing calls any more is what the user-fn dead-strip removes
/// whole — dynobj / anyvalue / str_alloc worlds and all. The cells
/// the fn mints are owned by the by-tag registry from the moment it
/// returns (its class-cell locals are marked moved, not dropped);
/// main releases them at exit through `class_cell_raw` /
/// `proto_cell_raw`, guarded on 0 so an elided prologue releases
/// nothing. Every other read of a cell already goes through the
/// registry (`class_get` / `proto_get` — the guard's readers), in
/// main now too.
///
/// The name is deliberately NOT `__torajs_`-shaped: user dead-strip keeps
/// every `___torajs_*` user fn rooted as a runtime-facing definition.
pub const CLASS_PROLOGUE_FN: &str = "__cprologue";

/// P4.prototype-chain Phase A — expose every user-declared class as
/// a first-class value. Runs AFTER `desugar_classes` (which has
/// flattened `ClassDecl` into `TypeDecl` + `__new_<C>` factory /
/// `__cm_<C>__<M>` method / `__sm_<C>__<M>` static FnDecls). For
/// each class C:
///
///   1. Prepends a top-level `let __class_<C>: any = { name: "<C>" };`
///      LetDecl. The ObjectLit lowers to a dynobj-backed Any so the
///      class object behaves like a normal Object at the type / runtime
///      layer. Singleton — multiple `A === A` reads return the same
///      heap pointer.
///   2. Rewrites every `Expr::Ident("<C>")` in value position to
///      `Expr::Ident("__class_<C>")` so user-source `const x = A` and
///      `A.name` etc. resolve to the synthesized global. Static-member
///      calls (`A.staticMethod()`) were already rewritten by
///      `desugar_classes` to bare `__sm_A__staticMethod` Ident calls,
///      so they don't appear as `Member { Ident("A"), ... }` here.
///
/// Constructor call shapes (`new A()` / `A()` for [[Construct]] /
/// [[Call]]) stay on their existing paths — `new A()` is `Expr::New`
/// (separate variant, not Ident) and `A()` as bare call is still
/// rejected as un-callable Any. Real callable constructor object is a
/// follow-up.
///
/// Phase B added the `prototype` field (singleton `__proto_<C>`
/// dynobj); Phase C wired the prototype chain across `extends`;
/// chunk 812 added `length` (ES §15.7.13 expected argument count —
/// formal params before the first default / rest, 0 for a
/// synthesized derived default ctor).
pub fn synthesize_class_globals(ast: &mut Ast) {
    let meta = collect_class_metadata(ast);
    if meta.class_names.is_empty() {
        return;
    }

    let mut prepended = prologue_stmts(ast, &meta);

    // Rewrite Ident("<C>") → Ident("__class_<C>") for each known
    // class name — shadow-aware (`class_globals_shadow`): a local
    // binding of the same spelling (param / let / var / catch) owns
    // its references, and the flat arena scan this used to be
    // silently handed those to the class object (the
    // param-shadow-class bug). Synthesized __proto_<C> / __class_<C>
    // idents are not in class_set (their names carry the prefix), so
    // the walk leaves them untouched.
    // §14.2.3 / §16.1.7 — a class DECLARATION is not a constant
    // declaration, so the scope around it holds a MUTABLE binding
    // under the source's spelling. That is a different binding from
    // the immutable one §15.7.14 step 3 puts inside the class scope,
    // and `__class_<C>` is the second: it is the cell every method
    // body reads through the registry, and it must keep answering the
    // class after `C = 1` outside. So the outer one gets a slot of
    // its own, and the rewrite below stops claiming `C` outside the
    // class's own bodies.
    let outer_bound = outer_bound_classes(ast, &meta);
    super::class_globals_shadow::rewrite_class_value_refs(ast, &meta.class_set, &outer_bound);

    let split = (ast.units.unit.clone()).filter(|u| u.source == UnitSource::ErrorHierarchy);
    let mut combined = match split {
        // a unit of the hierarchy: one init per class, the program that
        // links it calls those it needs
        Some(unit) => {
            super::class_globals_unit::class_inits(ast, &unit, &meta.class_names, prepended)
        }
        None => {
            let inits = super::class_globals_unit::linked_inits(ast, &mut prepended);
            // r505 — the prologue becomes `function __cprologue(): void {…}`
            // plus one call at the very top of main, so static field inits +
            // main body all run after it (see `CLASS_PROLOGUE_FN`).
            let callee = ast.add_expr(Expr::Ident(CLASS_PROLOGUE_FN.to_string()));
            let call = ast.add_expr(Expr::Call {
                callee,
                args: Vec::new(),
            });
            let prologue = prologue_fn(CLASS_PROLOGUE_FN.to_string(), prepended);
            [vec![prologue], inits, vec![Stmt::Expr(call)]].concat()
        }
    };
    // The outer bindings, after the prologue that fills the cells
    // they read from. Mutable on purpose: that mutability IS the
    // difference between the two bindings, and it is also what the
    // module-global promote admits, so a top-level fn body can see
    // this the same way it sees any other module let.
    for cname in &meta.class_names {
        // A class renamed by the nested-class hoist already got its
        // outer binding left behind in the container it was written
        // in, which is the scope §14.2.3 names — two blocks' classes
        // would otherwise fight over one program-level spelling.
        if !outer_bound.contains(cname) || cname.starts_with("__hc") {
            continue;
        }
        let init = ast.add_expr(Expr::Ident(format!("__class_{cname}")));
        combined.push(Stmt::LetDecl {
            mutable: true,
            name: cname.clone(),
            type_ann: Some(kw::any()),
            init,
            is_var: false,
        });
    }
    combined.extend(std::mem::take(&mut ast.stmts));
    ast.stmts = combined;
}

/// `function <name>(): void { <body> }`: a class prologue.
pub(super) fn prologue_fn(name: String, body: Vec<Stmt>) -> Stmt {
    Stmt::FnDecl {
        name,
        type_params: Vec::new(),
        params: Vec::new(),
        return_type: Some(kw::void()),
        body,
        is_generator: false,
        span: crate::lexer::Span { start: 0, end: 0 },
    }
}

/// Whether the function `name` holds class prologue statements: the
/// program's `__cprologue`, or one class's init of the injected
/// hierarchy (`unit_marks::stub::is_class_init`). Its class cells pass
/// to the by-tag registry when it returns.
pub fn is_class_prologue(ast: &Ast, name: &str) -> bool {
    name == CLASS_PROLOGUE_FN || super::unit_marks::stub::is_class_init(&ast.units, name)
}

/// The class names the program writes in value position.
///
/// A class whose name is never assigned cannot tell its two bindings
/// apart: the outer slot would hold the class object for the life of
/// the program, exactly what the reference rewrite already answers.
/// So it does not get one.
///
/// That is not economy, it is correctness of a second kind. The slot
/// lives in main's frame, and minting one per class unconditionally
/// pushed a 65k-line generated test past the frame-addressing cap —
/// measured: `staging/sm/String/string-upper-lower-mapping` went from
/// pass to a compile reject, on a file with no `class` in it at all
/// (the harness brings them).
///
/// Over-inclusion is harmless and deliberate: no scope is tracked
/// here, so a write to a shadowing local of the same spelling still
/// mints the slot. An unwritten slot is inert.
fn class_names_written(ast: &Ast, class_set: &HashSet<String>) -> HashSet<String> {
    let mut out = HashSet::new();
    for e in &ast.exprs {
        let target = match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => *target,
            _ => continue,
        };
        if let Expr::Ident(n) = &ast.exprs[target.0 as usize]
            && class_set.contains(n)
        {
            out.insert(n.clone());
        }
    }
    out
}

/// Which classes get the outer mutable binding §14.2.3 gives a class
/// DECLARATION.
///
/// Only a class whose name the program writes gets one (see
/// [`class_names_written`]), and three kinds are held out beyond that,
/// each for its own reason (a fourth, the class renamed by the
/// nested-class hoist, IS bound — its binding just lives in the
/// container it was written in rather than here):
///
/// - a class EXPRESSION (`__ClassExpr%<id>`) never had an outer
///   binding to begin with — §15.7.14 gives it only the one inside
///   the class scope, which rotation 585 already models;
/// - the injected Error family and the other builtin globals are
///   global-object properties, and a write to one of those is the
///   global-property lane, not this one;
/// - a generator factory class is synthesized, so no source scope
///   ever wrote its name.
fn outer_bound_classes(ast: &Ast, meta: &ClassMetadata) -> HashSet<String> {
    let synthesized: HashSet<&String> = ast.generator_factory_classes.values().collect();
    let written = class_names_written(ast, &meta.class_set);
    meta.class_names
        .iter()
        .filter(|c| written.contains(*c))
        .filter(|c| !c.starts_with(crate::ast::desugar_names::CLASS_EXPR))
        .filter(|c| !ast.injected_error_classes.contains(*c))
        .filter(|c| !crate::globals_table::is_known_builtin_global(c))
        .filter(|c| !synthesized.contains(*c))
        .cloned()
        .collect()
}

/// The name a class shows the user — §8.4 NamedEvaluation for a class
/// EXPRESSION, whose parse-time binding name is a `__ClassExpr%<id>`
/// synth. A binding position registers the user's spelling
/// (`const A = class {}` → "A"); with none registered the ES name is
/// the empty string, never the synth. Anything else answers its own
/// declared name.
///
/// The synth used to fall through here, so `(class {}).name` answered
/// "__ClassExpr_4", `console.log(class {})` printed
/// `[class __ClassExpr_0]` and an instance printed
/// `__ClassExpr_0 { x: 1 }` — the implementation's spelling on three
/// faces the user reads.
pub fn class_display_name<'a>(ast: &'a Ast, cname: &'a str) -> &'a str {
    if let Some(display) = ast.class_expr_display_names.get(cname) {
        return display.as_str();
    }
    if cname.starts_with(crate::ast::desugar_names::CLASS_EXPR) {
        return "";
    }
    cname
}

/// §15.7.14 step 3 for a named class EXPRESSION — see
/// [`super::class_globals_shadow::rewrite_class_expr_self_names`] for
/// why this runs before `desugar_classes` rather than with the rest
/// of the class-reference rewriting.
pub fn rewrite_class_expr_self_names(ast: &mut Ast) {
    super::class_globals_shadow::rewrite_class_expr_self_names(ast);
}
