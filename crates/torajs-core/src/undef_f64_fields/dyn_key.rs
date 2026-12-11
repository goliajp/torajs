//! Field names a computed-key write of null / undefined (or a value of
//! unknown type) can land on. The runtime store puts NULL or the Str
//! sentinel into whichever `string` slot the key names, and the key is
//! known only then: a write through a struct or class receiver can
//! reach every `string` field of that type, and one through an `any`
//! receiver every `string` field a read names, or only the numeric
//! ones when the key is a number (a typed array's element write is
//! one, and it reaches no struct). A literal key names its field
//! outright (the struct receivers' literal keys lower as member writes
//! and are collected there).
//!
//! Both halves stay out of line: most programs have no such write, and
//! the walk that finds one should not carry their code.

use crate::ast::{Expr, ExprId, PropKey};
use crate::check::Type;
use crate::ssa_lower::LowerCtx;
use std::collections::HashSet;

/// Whether some write went through an `any` receiver under a key known
/// only at run time, and whether such a key was a number.
#[derive(Clone, Copy, Default)]
pub(super) struct ViaAny {
    pub(super) any_key: bool,
    pub(super) numeric_key: bool,
}

/// One computed-key write `obj[index] = <nullish>`: the fields its
/// receiver's type lets it reach, or a note that it went through `any`.
#[cold]
#[inline(never)]
pub(super) fn nullish_write(
    ctx: &LowerCtx<'_>,
    obj: ExprId,
    index: ExprId,
    via: &mut ViaAny,
    out: &mut HashSet<PropKey>,
) {
    let key = crate::ast::literal_prop_key(ctx.ast, index);
    match (ctx.expr_types.get(&obj), key) {
        (Some(Type::Any), Some(k)) => {
            out.insert(k);
        }
        (Some(Type::Any), None) if ctx.expr_types.get(&index) == Some(&Type::Number) => {
            via.numeric_key = true
        }
        (Some(Type::Any), None) => via.any_key = true,
        (Some(Type::Struct(fields)), None) => {
            let strs = fields.iter().filter(|(_, t)| *t == Type::String);
            out.extend(strs.map(|(n, _)| n.clone()));
        }
        (Some(Type::ClassRef(c)), None) => {
            if let Some(crate::ssa::Type::Obj(sid)) = ctx.aliases.get(c) {
                let layout = &ctx.struct_layouts[sid.0 as usize];
                let strs = layout.iter().filter(|(_, t)| *t == crate::ssa::Type::Str);
                out.extend(strs.map(|(n, _)| n.clone()));
            }
        }
        _ => {}
    }
}

/// The `string` fields some read names, for the writes that went
/// through `any`. Called once the whole arena has been walked, when
/// both flags are final.
#[cold]
#[inline(never)]
pub(super) fn fields_read(ctx: &LowerCtx<'_>, via: ViaAny, out: &mut HashSet<PropKey>) {
    for id in 0..ctx.ast.exprs.len() {
        let eid = ExprId(id as u32);
        // the shape first: few nodes are a read, and the type is a table lookup
        let is_str = || matches!(ctx.expr_types.get(&eid), Some(Type::String));
        match ctx.ast.get_expr(eid) {
            Expr::Member { name, .. } if via.any_key && is_str() => {
                out.insert(PropKey::from(name));
            }
            Expr::Index { obj, index } => {
                let numeric = matches!(ctx.ast.get_expr(*index), Expr::Number(_));
                if (via.any_key || numeric) && is_str() {
                    let read =
                        crate::ssa_lower_nullable_guard::literal_field_read(ctx, *obj, *index);
                    out.extend(read);
                }
            }
            _ => {}
        }
    }
}
