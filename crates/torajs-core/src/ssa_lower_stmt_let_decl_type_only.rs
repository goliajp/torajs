//! A declaration whose initializer only types its slot
//! ([`crate::ast::Ast::type_only_inits`]): an assignment elsewhere runs
//! that initializer, so the declaration binds the name and runs nothing.
//!
//! Until the assignment stores, the binding holds undefined. Every read
//! that can come first answers through a flag of its own, so the value
//! the slot starts with is never read; it is the width's undefined cell
//! where there is one, which every drop station passes over.

use crate::ast::ExprId;
use crate::ssa::Operand;
use crate::ssa_lower::LowerCtx;

pub(crate) fn declare(
    ctx: &mut LowerCtx,
    name: &str,
    type_ann: Option<&String>,
    init: ExprId,
    mutable: bool,
) {
    // a top-level binding a function reaches is its data global already
    if ctx.is_main_fn && ctx.scope_stack.len() == 1 && ctx.globals.contains_key(name) {
        return;
    }
    // unannotated, the slot takes the type the checker gave the
    // initializer, spelled as an annotation would be
    let inferred;
    let ann = match type_ann {
        Some(a) => a,
        None => {
            let checked = ctx
                .expr_types
                .get(&init)
                .unwrap_or_else(|| panic!("type-only initializer of `{name}` was never checked"));
            inferred = crate::check::type_to_ann(checked);
            &inferred
        }
    };
    let (ty, _) =
        crate::ssa_lower_stmt_let_decl_general::initial_let_ty(ctx, name, Some(ann), init, mutable);
    let undefined = ctx
        .str_undef_sentinel_for(ty)
        .unwrap_or(Operand::ConstPtrNull);
    let depth = ctx.scope_stack.len() - 1;
    crate::ssa_lower_stmt_let_decl_general::bind_let_slot(
        ctx, name, ty, undefined, false, false, depth,
    );
}
