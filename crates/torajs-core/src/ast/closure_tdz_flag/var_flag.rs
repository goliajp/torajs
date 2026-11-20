//! A typed `var` something reaches before its declaration has run.
//! §10.2.11 step 27 / §16.1.7 step 16 bind the name to undefined when
//! the scope is entered, and the hoist keeps such a `var` in a typed
//! slot — a `let` of its list by then, with a width that may have no
//! bit pattern for undefined. The declarations it keeps are named by
//! the hoist's own rule (`var_hoist::kept_inits`).
//!
//! What reaches the binding early is settled per declaration
//! (`early`): the list's statements ahead of it, and the closures,
//! class bodies and named functions those can call into. A read there
//! the list itself makes is settled at compile time later
//! (`tdz_reads::var_early`); the rest depends on whether anything
//! writes the binding early as well.
//!
//! Nothing writes it early: a function, closure or class body that
//! reads it reads undefined until the declaration runs. Each such read
//! becomes `flag ? x : u`, off a flag set right after the declaration,
//! `u` the width's undefined: `__undef_slot__number` /
//! `__undef_slot__string`, which keep the read typed, or `undefined`
//! (a pointer-shaped read stays typed as its nullable form). Every
//! other read keeps the plain slot.
//!
//! Something writes it early: then even a read the list makes directly
//! sees that write, so none is settled at compile time. A `number`
//! declaration moves to the head of its list initialized with the F64
//! sentinel, which every body reads as possibly undefined and on which
//! `x++` answers NaN, and stays an assignment where it stood. A
//! `string` moves there as its sentinel too, but another body would
//! read that as a string, so it answers through the flag like the
//! rest: a `boolean` moves there as `false`, an annotated pointer-shaped
//! one as its width's sentinel, and an unannotated one keeps its own
//! initializer, held only for the slot's type
//! ([`Ast::type_only_inits`]): the assignment left where it stood runs
//! it. These answer through the flag at every early read, and each early
//! write or update sets it, so the head value is never read. An update
//! the flag says comes first stores NaN, the update of undefined.
//!
//! Either way, a declaration without an initializer stores nothing where
//! it stands, so it sets no flag there: every read, write and update of
//! the binding goes through the flag instead.
//!
//! A namespace object built ahead of the declaration (an import cycle)
//! has a field over it that is a cell reading the slot on every access,
//! never settled here. The declaration is taken as one written early: a
//! `number` slot holds the sentinel from the head, which the cell reads
//! as undefined, and every other width takes its flag under the spelling
//! the cell finds it by (`ns_var_flag`), off which the cell reads
//! undefined until the declaration or an early write has run.

mod early;
mod rewrite;

use super::super::desugar_generators_tdz_flag::Site;
use super::super::ns_tdz_flag::ns_var_flag;
use super::super::source_dunder_idents::is_program_binding;
use super::super::var_hoist::kept_inits;
use super::super::{Ast, Expr, ExprId, Stmt, UNDEF_SLOT_MARKER, keeps_type_early};
use super::flat_paths;
use super::reach::first_runnable;
use super::{at, at_mut};
use crate::ast::type_ann::kw;
use early::{early_sites, every_site};
use rewrite::incr_through;
pub(in crate::ast) use rewrite::{incr_from_sentinel, read_through, set_flag, set_on_write};

#[derive(Clone, Copy, PartialEq)]
enum Width {
    Num,
    Bool,
    Str,
    Ptr,
}

impl Width {
    fn of(ann: Option<&str>) -> Width {
        match ann {
            Some(kw::NUMBER) => Width::Num,
            Some(kw::BOOLEAN) => Width::Bool,
            Some(kw::STRING) => Width::Str,
            _ => Width::Ptr,
        }
    }

    /// How a read of this width spells undefined.
    fn undefined(self) -> String {
        match self {
            Width::Num => format!("{UNDEF_SLOT_MARKER}number"),
            Width::Str => format!("{UNDEF_SLOT_MARKER}string"),
            Width::Bool | Width::Ptr => "undefined".to_string(),
        }
    }
}

/// Whether the list itself declares a `var`: the hoist keeps only such
/// a declaration in a typed slot, so a list without one has nothing to
/// flag and its scope's bound names need not be gathered.
pub(super) fn declares_var(stmts: &[Stmt]) -> bool {
    stmts
        .iter()
        .any(|s| matches!(s, Stmt::LetDecl { is_var: true, .. }))
}

/// `bound` — the names the scope binds before its `var`s.
pub(super) fn flag_vars(
    ast: &mut Ast,
    stmts: &mut Vec<Stmt>,
    bound: &[String],
    counter: &mut usize,
) {
    if !declares_var(stmts) {
        return;
    }
    let mut paths: Vec<Vec<usize>> = Vec::new();
    flat_paths(stmts, &mut Vec::new(), &mut paths);
    let kept = kept_inits(stmts, bound, |ann, init| keeps_type_early(ast, ann, init));
    let mut inserts: Vec<(usize, Stmt)> = Vec::new();
    for j in 0..paths.len() {
        let (name, ann, init) = match at(stmts, &paths[j]) {
            Stmt::LetDecl {
                name,
                type_ann,
                init,
                is_var: true,
                ..
            } if paths[j].len() == 1 && kept.contains(init) && is_program_binding(ast, name) => {
                (name.clone(), type_ann.clone(), *init)
            }
            _ => continue,
        };
        let width = Width::of(ann.as_deref());
        let stores = !matches!(ast.get_expr(init), Expr::Uninit);
        let early = early_sites(ast, stmts, &paths, j, &name, init);
        let on_ns = (early.all_reads().iter()).any(|e| ast.ns_binding_fields.contains(e));
        let (reads, writes) = if !early.written() && !on_ns {
            let reads = early.deferred_reads();
            if reads.is_empty() {
                continue;
            }
            (reads, Vec::new())
        } else {
            match width {
                // every body takes an F64 slot holding the sentinel as
                // one that may be undefined, so no read needs the flag
                Width::Num => {
                    let head = ast.add_expr(Expr::Ident(width.undefined()));
                    move_to_head(ast, stmts, &paths[j], head, &mut inserts);
                    for w in early.all_writes() {
                        if let Site::Incr { node, .. } = w {
                            incr_from_sentinel(ast, node, &name);
                        }
                    }
                    continue;
                }
                Width::Str => {
                    let head = ast.add_expr(Expr::Ident(width.undefined()));
                    move_to_head(ast, stmts, &paths[j], head, &mut inserts);
                }
                Width::Bool => {
                    let head = ast.add_expr(Expr::Bool(false));
                    move_to_head(ast, stmts, &paths[j], head, &mut inserts);
                }
                Width::Ptr => {
                    let head = match ann.as_deref() {
                        Some(t) => ast.add_expr(Expr::Ident(format!("{UNDEF_SLOT_MARKER}{t}"))),
                        None => {
                            ast.type_only_inits.insert(init);
                            init
                        }
                    };
                    move_to_head(ast, stmts, &paths[j], head, &mut inserts);
                }
            }
            (early.all_reads(), early.all_writes())
        };
        let (reads, writes) = if stores {
            (reads, writes)
        } else {
            let every = every_site(ast, stmts, &name);
            (every.all_reads(), every.all_writes())
        };
        *counter += 1;
        let flag = if on_ns {
            ns_var_flag(ast, &name)
        } else {
            format!("__tdzv{}_{name}", *counter)
        };
        let undefined = width.undefined();
        let reads = reads
            .into_iter()
            .filter(|e| !on_ns || !ast.ns_binding_fields.contains(e));
        for eid in reads.collect::<Vec<_>>() {
            read_through(ast, eid, &flag, &name, &undefined);
        }
        for w in writes {
            match w {
                Site::Write { assign, .. } => set_on_write(ast, assign, &flag, &name),
                Site::Incr { node, .. } => incr_through(ast, node, &flag, &name),
                Site::Read(_) => unreachable!("var_flag: a read is not a write"),
            }
        }
        if stores {
            let set = set_flag(ast, &flag);
            inserts.push((paths[j][0] + 1, Stmt::Expr(set)));
        }
        let init = ast.add_expr(Expr::Bool(false));
        let decl = Stmt::LetDecl {
            mutable: true,
            name: flag,
            type_ann: Some(kw::boolean()),
            init,
            is_var: false,
        };
        inserts.push((paths[first_runnable(stmts, &paths)][0], decl));
    }
    // back to front, so each position still names the statement it did
    inserts.sort_by_key(|(i, _)| std::cmp::Reverse(*i));
    for (i, s) in inserts {
        stmts.insert(i, s);
    }
}

/// The declaration at `path` moves to the head of its list initialized
/// with `head`, and what stood there becomes the assignment of its own
/// initializer (nothing, for a declaration without one).
fn move_to_head(
    ast: &mut Ast,
    stmts: &mut [Stmt],
    path: &[usize],
    head: ExprId,
    inserts: &mut Vec<(usize, Stmt)>,
) {
    let Stmt::LetDecl {
        mutable,
        name,
        type_ann,
        init,
        is_var,
    } = std::mem::replace(at_mut(stmts, path), Stmt::Multi(Vec::new()))
    else {
        unreachable!("var_flag: a kept declaration is a LetDecl");
    };
    if !matches!(ast.get_expr(init), Expr::Uninit) {
        let target = ast.add_expr(Expr::Ident(name.clone()));
        let assign = ast.add_expr(Expr::Assign {
            target,
            value: init,
        });
        *at_mut(stmts, path) = Stmt::Expr(assign);
    }
    let at = super::super::sloppy_this_prologue::directive_prologue_len(stmts, &ast.exprs);
    let decl = Stmt::LetDecl {
        mutable,
        name,
        type_ann,
        init: head,
        is_var,
    };
    inserts.push((at, decl));
}
