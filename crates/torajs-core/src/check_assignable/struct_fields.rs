//! The struct arm of the deep assignability layer: field by field,
//! with the cycle guard recursive layouts need.

use super::is_assignable_to_deep;
use crate::ast::PropKey;
use crate::check::{GenericAliasMap, Type};

/// The fields of `to_fields` against the leading fields of
/// `from_fields`, name by name and each type deep.
pub(super) fn struct_fields_fit(
    to_fields: &[(PropKey, Type)],
    from_fields: &[(PropKey, Type)],
    class_structs: &std::collections::HashMap<String, Type>,
    aliases: &std::collections::HashMap<String, Type>,
    generic_aliases: &GenericAliasMap,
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
        let (fn_name, fn_ty) = &from_fields[i];
        fn_name == n
            && is_assignable_to_deep(t, fn_ty, class_structs, aliases, generic_aliases, seen)
    });
    seen.remove(&key);
    result
}
