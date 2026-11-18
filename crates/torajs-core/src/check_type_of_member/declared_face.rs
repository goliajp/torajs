//! A member read off a heap member the checker retyped `any`
//! (`super::mistyped_read`) still names a member of the type the field
//! was declared with: the retype admits the values an any-lane store
//! may leave there, not a name the declared type lacks. `o.f.y` on a
//! field `f: { x: number }` stays the miss it was before the retype.

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_of_member_terminal_miss::{MissFacts, answer};

/// The miss `name` is on the declared type of the retyped read `obj`,
/// if it is one.
pub(super) fn check(
    checker: &Checker,
    ast: &Ast,
    obj: &ExprId,
    name: &str,
    lenient_missing: bool,
) -> Result<(), String> {
    let Some(declared) = checker.shadowed_reads.retyped(*obj) else {
        return Ok(());
    };
    let known = match declared {
        Type::Struct(fields) => fields.iter().any(|(k, _)| {
            let k = k.lossy();
            k == name
                || [k.strip_prefix("__getter_"), k.strip_prefix("__setter_")].contains(&Some(name))
        }),
        Type::Array(_) | Type::Function(..) => false,
        _ => return Ok(()),
    };
    if known || super::member_is_modeled(declared, name) {
        return Ok(());
    }
    let facts = MissFacts {
        lenient_missing,
        spec_body: checker.checking_spec_body,
        declared_private: checker.declared_privates.contains(name),
    };
    answer(ast, obj, name, declared, &facts).map(|_| ())
}
