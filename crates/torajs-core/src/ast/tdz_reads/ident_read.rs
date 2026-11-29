//! Which identifier occurrences READ the binding they name.
//!
//! An `Expr::Ident` sits in some slot of its parent, and the slot, not
//! the node, decides what evaluating it does:
//!
//!   - an operand slot (a callee, an argument, an operator's operand,
//!     a member access's object, an ordinary object literal's field
//!     value, `typeof`'s operand, an initializer) evaluates the
//!     identifier: it resolves the name and takes GetValue of that
//!     reference (§13.1.3, §6.2.5.5). Only these are reads.
//!   - an assignment or update target is where a value is stored
//!     (PutValue); the lowering finds that storage by the name.
//!   - a field of a module namespace object literal (the resolver's
//!     `{ export: local, … }`, recorded in `Ast::ns_binding_fields`)
//!     pairs an export name with the binding behind it. Building the
//!     object reads nothing (§10.4.6.8 reads the binding on [[Get]]),
//!     and the lowering builds a cell over the binding's slot, found by
//!     the name.
//!
//! Names that are not `Expr::Ident` at all (labels, member names,
//! property keys, class member names, import / export specifiers, the
//! class name of `new C`, closure capture lists, loop and catch
//! variables) are strings in the tree and never reach a mark.

use std::collections::HashSet;

use super::super::{Ast, Expr, ExprId};

/// The slot an identifier occurrence fills in its parent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Slot {
    Operand,
    Store,
    NamespaceExport,
}

/// The occurrences among `marks` that are identifier reads, in arena
/// order. The store slots are only gathered when some occurrence is
/// not already settled as a namespace field, so a module program whose
/// only marks are namespace fields does not walk its expressions.
pub(super) fn identifier_reads(ast: &Ast, marks: &HashSet<ExprId>) -> Vec<ExprId> {
    let mut stores: Option<HashSet<ExprId>> = None;
    let mut out: Vec<ExprId> = (marks.iter().copied())
        .filter(|&eid| slot(ast, eid, &mut stores) == Slot::Operand)
        .collect();
    out.sort_unstable_by_key(|e| e.0);
    out
}

fn slot(ast: &Ast, eid: ExprId, stores: &mut Option<HashSet<ExprId>>) -> Slot {
    if ast.ns_binding_fields.contains(&eid) {
        return Slot::NamespaceExport;
    }
    if stores
        .get_or_insert_with(|| store_slots(ast))
        .contains(&eid)
    {
        Slot::Store
    } else {
        Slot::Operand
    }
}

fn store_slots(ast: &Ast) -> HashSet<ExprId> {
    (ast.exprs.iter())
        .filter_map(|e| match e {
            Expr::Assign { target, .. } | Expr::PostIncr { target, .. } => Some(*target),
            _ => None,
        })
        .collect()
}
