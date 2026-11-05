//! A field of the step object a `next()` call answers.

use crate::ssa::{InstKind, Operand, Type};
use crate::ssa_lower::LowerCtx;

/// The step's field `name` (at `off` in the step class's layout, of
/// type `ty`): a load, or (`by_name`) the instance's own field, owned.
pub(super) fn step_field(
    ctx: &mut LowerCtx<'_>,
    step: crate::ssa::ValueId,
    (off, ty): (u64, Type),
    name: &str,
    by_name: bool,
) -> Operand {
    use crate::ssa_lower_member_obj_field::exotic_read::foreign::read_by_name;
    if by_name && let Some(v) = read_by_name(ctx, Operand::Value(step), ty, name) {
        return v;
    }
    let load = InstKind::Load(ty, Operand::Value(step), off);
    Operand::Value(ctx.f.append_inst(ctx.cur_block, load, ty, None))
}
