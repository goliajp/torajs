//! The bodies a slot call may reach, by name.

use crate::ast::ExprId;
use crate::ssa_lower::LowerCtx;

/// The names of the bodies the slot may resolve to for this receiver.
/// With a `ClassRef` receiver only the declarers at or below its class
/// count, and, when it declares none, the one it inherits the method
/// from; otherwise every owner does.
pub(crate) fn slot_names(
    ctx: &LowerCtx<'_>,
    recv: ExprId,
    method_name: &str,
    suffix: &str,
    owners: &[String],
) -> Vec<String> {
    let static_class = match ctx.expr_types.get(&recv) {
        Some(crate::check::Type::ClassRef(key)) => {
            Some(key.split('<').next().unwrap_or(key.as_str()).to_string())
        }
        _ => None,
    };
    let inherited = static_class
        .as_deref()
        .filter(|c| !owners.iter().any(|o| o == c))
        .and_then(|c| inherited_from(ctx, c, owners));
    (owners.iter())
        .filter(|o| {
            static_class.as_deref().is_none_or(|base| {
                crate::ast::method_owner_is_in_chain(&ctx.ast.class_parents, base, o)
                    || inherited == Some(o.as_str())
            })
        })
        .flat_map(|o| {
            [
                format!("__cm_{o}__{method_name}{suffix}"),
                format!("__cm_{o}__{method_name}"),
            ]
        })
        .collect()
}

/// The nearest strict ancestor of `class` among `owners`: the body an
/// instance of `class` runs when `class` does not declare the method.
fn inherited_from<'a>(ctx: &LowerCtx<'_>, class: &str, owners: &'a [String]) -> Option<&'a str> {
    let mut cur = ctx.ast.class_parents.get(class).cloned().flatten();
    while let Some(c) = cur {
        if let Some(o) = owners.iter().find(|o| **o == c) {
            return Some(o.as_str());
        }
        cur = ctx.ast.class_parents.get(&c).cloned().flatten();
    }
    None
}
