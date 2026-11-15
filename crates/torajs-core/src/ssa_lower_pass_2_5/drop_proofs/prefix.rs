//! How the layouts of a module lead into each other: the prefix paths
//! a cell took, and the layouts that extend another by field name.

use crate::ssa::{Module, StructId};

use super::super::cell_slot_flow::is_prefix;

/// `sid` and every sid a prefix path leads to from it (`down`: the
/// layouts its cells are read as) or from which one leads to it.
pub(in crate::ssa_lower_pass_2_5) fn reach(
    widens: &[(StructId, StructId)],
    sid: u32,
    down: bool,
) -> Vec<u32> {
    let mut seen = vec![sid];
    let mut i = 0;
    while i < seen.len() {
        let at = seen[i];
        for (wide, narrow) in widens {
            let (from, to) = if down { (wide, narrow) } else { (narrow, wide) };
            if from.0 == at && !seen.contains(&to.0) {
                seen.push(to.0);
            }
        }
        i += 1;
    }
    seen
}

/// Some other layout extends `sid`'s by field name, or repeats it.
pub(super) fn extended(module: &Module, sid: u32) -> bool {
    let layouts = &module.struct_layouts;
    let base = &layouts[sid as usize];
    (layouts.iter().enumerate()).any(|(i, l)| i != sid as usize && is_prefix(base, l))
}
