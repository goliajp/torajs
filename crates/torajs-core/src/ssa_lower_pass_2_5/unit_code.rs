//! The bodies of a linked unit's functions kept out of the module-wide
//! scans (`Module::unit_code`).
//!
//! A program that links the `Error` unit as stubs holds a declaration
//! of each of its functions; one compiled whole in its place holds the
//! bodies. What the scans of this pass settle in the program's own
//! functions must not depend on which of the two it is, so while they
//! run each such body stands aside for a declaration of its name,
//! parameters and return type, as a stub's declaration has them, and
//! its call holds are all kept.

use crate::ssa::{Function, Module};

/// The bodies set aside, by function index.
pub(crate) struct Hidden(Vec<(usize, Function)>);

/// Put a declaration in place of each body of `module.unit_code`.
pub(crate) fn hide(module: &mut Module) -> Hidden {
    let mut out = Vec::new();
    for fid in module.unit_code.clone() {
        let i = fid.0 as usize;
        let f = &mut module.funcs[i];
        if f.is_declaration() {
            continue;
        }
        let mut decl = Function::new(f.name.clone(), f.ret);
        for (k, p) in f.params.iter().enumerate() {
            decl.add_param(f.value_type(*p), &format!("p{k}"));
        }
        out.push((i, std::mem::replace(f, decl)));
    }
    if !out.is_empty() {
        let hidden: Vec<usize> = out.iter().map(|(i, _)| *i).collect();
        module
            .call_holds
            .retain(|(f, _)| !hidden.contains(&(f.0 as usize)));
    }
    Hidden(out)
}

/// Give back the bodies [`hide`] set aside.
pub(crate) fn restore(module: &mut Module, hidden: Hidden) {
    for (i, f) in hidden.0 {
        module.funcs[i] = f;
    }
}
