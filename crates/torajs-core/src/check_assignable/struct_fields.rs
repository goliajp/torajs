//! The struct arm of the deep assignability layer: field by field,
//! with the cycle guard recursive layouts need.

use super::is_assignable_to_deep;
use crate::ast::PropKey;
use crate::check::{Type, resolve_class_ref};

type Fields = [(PropKey, Type)];

/// The fields of `to_fields` against the leading fields of
/// `from_fields`, name by name and each type deep; `anywhere` finds
/// each by its name wherever `from_fields` has it.
pub(super) fn struct_fields_fit(
    (to_fields, from_fields, anywhere): (&Fields, &Fields, bool),
    (class_structs, aliases, generic_aliases): super::inners::Tables<'_>,
    seen: &mut std::collections::HashSet<(String, String)>,
) -> bool {
    // V3-06 cycle guard: structurally-recursive layouts (`Tree`
    // contains `Array<Tree>`) would otherwise infinite-loop here.
    // We approximate identity by field-name signature — good
    // enough since the code path only fires inside a single
    // alias-resolve chain.
    let fingerprint = |fs: &[(PropKey, Type)]| -> String {
        fs.iter()
            .map(|(n, _)| n.to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    let key = (fingerprint(to_fields), fingerprint(from_fields));
    if !seen.insert(key.clone()) {
        return true;
    }
    let result = to_fields.iter().enumerate().all(|(i, (n, t))| {
        let from = match anywhere {
            true => from_fields.iter().find(|(k, _)| k == n),
            false => Some(&from_fields[i]).filter(|(k, _)| k == n),
        };
        from.is_some_and(|(_, fn_ty)| {
            super::class_crossing::note_any_field(t, fn_ty);
            let resolve = |t: &Type| resolve_class_ref(t, class_structs, aliases, generic_aliases);
            let pair = (to_fields, from_fields);
            super::class_crossing::note_struct_field(pair, n, (t, fn_ty), &resolve);
            super::class_crossing::within_slot(t, || {
                is_assignable_to_deep(t, fn_ty, class_structs, aliases, generic_aliases, seen)
                    || crate::check_type_of_call_callback_subtype::member_matches(t, fn_ty)
            })
        })
    });
    seen.remove(&key);
    result
}

/// Whether the leading fields of `from` are `to`'s, name by name.
pub(super) fn names_lead(to: &[(PropKey, Type)], from: &[(PropKey, Type)]) -> bool {
    from.len() >= to.len() && to.iter().zip(from).all(|((t, _), (f, _))| t == f)
}
