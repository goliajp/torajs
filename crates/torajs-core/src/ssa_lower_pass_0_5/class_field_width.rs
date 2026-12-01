//! The width a class field's parsed type takes from its nominal key.

use crate::ast::{PropKey, type_ann::kw};
use crate::ssa::Type;

/// A class field's parsed type, widened by the field's own nominal key:
/// a `number` field the width analysis proved fractional reads as F64,
/// and an array or function-typed field takes its element / signature
/// widths from the same key.
#[allow(clippy::too_many_arguments)]
pub(super) fn widen_class_field(
    ty: Type,
    ck: &crate::num_width::SlotKey,
    fname: &PropKey,
    fty_ann: &str,
    num_f64_slots: &crate::num_width::WidthTable,
    arr_layouts: &mut crate::ssa::ArrLayouts,
    struct_layouts: &mut Vec<Vec<(PropKey, Type)>>,
    fn_sigs: &mut crate::ssa::FnSigs,
) -> Type {
    let fkey = crate::num_width::SlotKey::Field(Box::new(ck.clone()), fname.clone());
    match ty {
        Type::I64 if fty_ann == kw::NUMBER && num_f64_slots.field_is_f64(ck, fname.clone()) => {
            Type::F64
        }
        Type::Arr(_) => crate::ssa_lower_container_width::widen_arr_elem(
            ty,
            Some(fty_ann),
            &fkey,
            num_f64_slots,
            arr_layouts,
            struct_layouts,
            fn_sigs,
        ),
        // F5 mirror of `widen_struct_fields` — an
        // fn-typed field's sig widens by its own field
        // key: the objlit constructor glue joins the
        // literal's F5 `__ret`/`__p{i}` projections
        // onto this Class field, so the `__mth(` parse
        // width agrees with the resident method fn's
        // analyzed ABI (twin-sid split otherwise).
        Type::FnSig(_) | Type::Closure(_) => crate::ssa_lower_container_width::widen_fn_sig_by_key(
            ty,
            &fkey,
            num_f64_slots,
            arr_layouts,
            struct_layouts,
            fn_sigs,
        ),
        other => other,
    }
}
