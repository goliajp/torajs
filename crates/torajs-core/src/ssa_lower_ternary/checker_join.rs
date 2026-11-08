//! Joins the gate reads off the CHECKER types of the two arms, not
//! their SSA reprs: pairs `unify_ternary` / `check_type_of_ternary`
//! widened to an `any`-carried join. Both arms box, so every consumer
//! reads a tagged value whichever arm ran.

use crate::ast::ExprId;
use crate::check::Type as CkType;
use crate::ssa_lower::LowerCtx;

/// Does the join of these two arms travel as `any`, so both box?
pub(super) fn boxes_both(
    ctx: &LowerCtx<'_>,
    eid: ExprId,
    then_branch: ExprId,
    else_branch: ExprId,
) -> bool {
    let tk = ctx.expr_types.get(&then_branch);
    let ek = ctx.expr_types.get(&else_branch);
    let scalar_ck =
        |t: Option<&CkType>| matches!(t, Some(CkType::String | CkType::Number | CkType::Boolean));
    let fn_ck = |t: Option<&CkType>| matches!(t, Some(CkType::Function(..)));
    // rotation 400 (398-07) — two DIFFERENT concrete scalars the
    // checker joined to Any (`x === undefined ? "undef" : 1`),
    // mirroring the unify_ternary arm exactly — a same-checker-type
    // width split (I64 × I32 Number) never matches. Without the box
    // the Str branch's pointer bits read back through the other
    // branch's slot type (probe: printed the raw pointer as a number).
    let scalar_mixed = scalar_ck(tk) && scalar_ck(ek) && tk != ek;
    // a function against a scalar (`c ? 0 : f`), the checker's join
    // to Any for that pair: a named function boxes as its fn object
    let fn_scalar = (fn_ck(tk) && scalar_ck(ek)) || (scalar_ck(tk) && fn_ck(ek));
    let join_is_any = matches!(ctx.expr_types.get(&eid), Some(CkType::Any));
    // two functions of different signatures, the checker's union that
    // travels as Any: each arm boxes as its own fn object, so a call
    // of the join rides the any lane whichever arm ran
    let fn_fn = fn_ck(tk) && fn_ck(ek) && tk != ek && join_is_any;
    // a class instance against a scalar (`c ? "s" : new C()`), the
    // checker's union `string | C`, which travels as Any
    let class_ck = |t: Option<&CkType>| matches!(t, Some(CkType::ClassRef(_)));
    let class_scalar =
        ((class_ck(tk) && scalar_ck(ek)) || (scalar_ck(tk) && class_ck(ek))) && join_is_any;
    scalar_mixed || fn_scalar || fn_fn || class_scalar
}
