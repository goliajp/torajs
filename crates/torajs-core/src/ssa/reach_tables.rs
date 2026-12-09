//! Which vtables the program can read, for the reach walk
//! ([`super::reach`]).
//!
//! A vtable is read only through an instance's vtable word, and that
//! word holds the table's address only if some body stamped it there:
//! the allocation of a class instance or of an interface-carrying
//! literal, or a checked cast's table of rows, each a `GlobalRef` of
//! the table's symbol (the runtime's cast copies a word out of that
//! table, or out of another instance). The runtime names no program
//! table but the `.then` twin table. So a class whose table no
//! reached body names has no instance, its slots are not roots, and
//! the table goes with the bodies (rapid type analysis, with the
//! stamp as the instantiation). A table dropped wrongly fails loud:
//! the `GlobalRef` that names it is an undefined symbol at link time.

use super::id_hash::HashMap;
use super::{GlobalTarget, InstKind, Module, VtableGlobal};

/// The class a global reference's dispatch table belongs to.
pub(super) fn class_of(target: &GlobalTarget) -> Option<&str> {
    match target {
        GlobalTarget::Vtable(class) => Some(class),
        GlobalTarget::Data(name) => legacy_class(name),
        _ => None,
    }
}

/// A data reference with this spelling used to address a dispatch row as well.
pub(super) fn legacy_class(name: &str) -> Option<&str> {
    name.strip_prefix("__vtable_")
}

/// Whether the runtime reads `vt` by a name of its own, so its slots
/// are roots whatever the bodies name.
pub(super) fn read_by_runtime(vt: &VtableGlobal) -> bool {
    vt.uses_legacy_twin_symbol()
}

/// The slots of every table only a body's `GlobalRef` can reach, by
/// the symbol that reference names.
pub(super) fn by_class(module: &Module) -> HashMap<&str, Vec<usize>> {
    (module.vtable_globals.iter())
        .filter(|vt| !read_by_runtime(vt))
        .map(|vt| {
            let slots = vt.fn_ids.iter().flatten().map(|f| f.0 as usize);
            (vt.class_name.as_str(), slots.collect())
        })
        .collect()
}

/// Drop every table no body of `module` names (nor the runtime): the
/// reach walk rooted none of its slots, so they may be gone.
pub(super) fn drop_unnamed(module: &mut Module) {
    let mut named: HashMap<&str, ()> = HashMap::default();
    let bodies = module.funcs.iter().filter(|f| !f.is_declaration());
    for inst in bodies.flat_map(|f| &f.blocks).flat_map(|b| &b.insts) {
        if let InstKind::GlobalRef(target) = &inst.kind
            && let Some(class) = class_of(target)
        {
            named.insert(class, ());
        }
    }
    (module.vtable_globals)
        .retain(|vt| read_by_runtime(vt) || named.contains_key(vt.class_name.as_str()));
}
