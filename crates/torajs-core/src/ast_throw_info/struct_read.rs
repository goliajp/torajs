//! A field read the lowering takes by name raises: it reads the field
//! through the any lane and casts what the cell holds into the field's
//! type, and a value of another kind is a TypeError at the read. A fn
//! whose only raise is such a read must keep its callers' check, or
//! they take the ret sentinel as its answer (`typeof q.b` printed
//! `null`).
//!
//! Which reads go by name is the lowering's own answer
//! (`ssa_lower::proofs::crossed::Cross::crossed_recv`), asked over the
//! layouts pass 0.5 resolved: a noted object type, a spread literal
//! the run-time walk builds, a class some other layout crosses into.

use crate::ast::{Ast, ExprId, PropKey};
use crate::check::Type;
use crate::check_assignable::class_crossing::Crossed;
use crate::ssa_lower::proofs::crossed::Cross;

/// Whether the read of the field `name` (any field, for `None`: a
/// spread copying the receiver's fields) through the receiver `recv`
/// may be such a read.
pub(crate) fn struct_read_raises(cross: &Cross<'_>, recv: ExprId, name: Option<&str>) -> bool {
    if cross.ast.no_crossing() {
        return false;
    }
    cross.crossed_recv(recv, name) || unresolved_iface(cross, recv, name)
}

/// An interface or alias receiver whose layout pass 0.5 did not
/// resolve, or whose witness rows read its fields, is not one this
/// pass can tell apart: it may read by name when any noted sequence
/// notes `name`.
fn unresolved_iface(cross: &Cross<'_>, recv: ExprId, name: Option<&str>) -> bool {
    let mut ty = cross.expr_types.get(&recv);
    while let Some(Type::Nullable(t, _)) = ty {
        ty = Some(t);
    }
    let Some(Type::ClassRef(i)) = ty else {
        return false;
    };
    let ast: &Ast = cross.ast;
    let resolved = cross.layout_of(i).is_some() && !ast.iface_slots.witnesses.contains_key(i);
    if ast.class_parents.contains_key(i) || resolved {
        return false;
    }
    let notes = |f: &PropKey| name.is_none_or(|n| *f == *n);
    (ast.struct_crossings.iter()).any(|(k, c)| {
        k.iter().any(notes)
            && match c {
                Crossed::All => true,
                Crossed::Fields(f) => f.iter().any(notes),
            }
    })
}

/// Whether a literal key (`o[0]`, `o["a-b"]`) reads the field it names
/// by name: the lowering reads it as that member
/// (`ssa_lower_index::lower`'s literal-key gate).
pub(crate) fn literal_read_raises(cross: &Cross<'_>, recv: ExprId, index: ExprId) -> bool {
    if cross.ast.no_crossing() {
        return false;
    }
    let key = crate::ast::literal_prop_key(cross.ast, index);
    let field = key.as_ref().and_then(|k| k.as_str());
    field.is_some_and(|f| struct_read_raises(cross, recv, Some(f)))
}

#[cfg(test)]
mod tests;
