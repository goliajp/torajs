//! Whether a guard's narrow still holds at the end of a branch, and
//! what the narrowed binding is after the `if`.

use super::Narrow;
use crate::ast::{Ast, Stmt};
use crate::check::{Checker, Type};
use crate::check_assigns_to::{binding_hit, writes};

/// Does the narrowed binding hold no nullish value the narrow ruled
/// out at this point of the walk?
pub(super) fn holds(checker: &Checker, narrow: &Narrow) -> bool {
    narrow.as_ref().is_some_and(|(n, narrowed, _, _)| {
        checker.lookup(n).is_some_and(|i| match (&i.ty, narrowed) {
            (Type::Nullable(_, live), Type::Nullable(_, to)) => to.covers(*live),
            (Type::Nullable(..), _) => false,
            _ => true,
        })
    })
}

/// The binding a guard narrowed, after the `if` (point 4 of the module
/// doc). `ends` is whether the then- and else-branch diverge, whether
/// each ends holding the narrow, and whether it held on the way in.
pub(super) fn narrow_after_if(
    checker: &mut Checker,
    ast: &Ast,
    narrow: &Narrow,
    entry: Option<Type>,
    branches: [Option<&Stmt>; 2],
    [then_div, else_div, then_holds, else_holds, narrowed_before]: [bool; 5],
) {
    let Some((name, inner, _, declared)) = narrow else {
        return;
    };
    let falls_through = !(then_div && else_div);
    if falls_through && (then_div || then_holds) && (else_div || else_holds) {
        checker.apply_narrow(name, inner.clone());
        // the guard's narrow, not an assignment's: a later loop or
        // branch boundary does not flush it
        checker.narrows.assign.remove(name);
        // both branches fall through non-null: a narrow only an exit
        // used to mint, and a later write may retire this one
        if !then_div && !else_div && !narrowed_before && checker.guard_declared(name).is_none() {
            checker.set_flow_declared(name, declared.clone());
        }
    } else if (!then_div && !then_holds) || (branches[1].is_some() && !else_div && !else_holds) {
        // a branch that falls through left the binding possibly null:
        // back to what it held entering the `if`, or to its declared
        // type once a branch wrote it
        let hit = binding_hit(ast, name);
        let wrote = (branches.iter().flatten()).any(|s| writes(ast, &[], s, &hit));
        checker.apply_narrow(name, entry.filter(|_| !wrote).unwrap_or(declared.clone()));
    }
}
