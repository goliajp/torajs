//! The functions code outside a unit compiled on its own calls
//! directly (`Module::unit_entries`): the unit's init, each function it
//! exports, and the constructor, methods, static members and accessors
//! of each class it exports, twins included.

use crate::ast::Ast;
use crate::ssa::{FuncId, Module};

/// The entries of the unit `ast` is compiled as, `init` first; none
/// outside a unit. An exported function that lowered to no body under
/// its source name stops the build: the program would call nothing.
pub(crate) fn collect(ast: &Ast, module: &Module, init: FuncId) -> Vec<FuncId> {
    if ast.units.unit.is_none() {
        return Vec::new();
    }
    let faces = &ast.units.faces;
    let classes: Vec<&str> = (faces.iter())
        .filter(|n| ast.class_parents.contains_key(*n))
        .map(String::as_str)
        .collect();
    let mut out = vec![init];
    for (i, f) in module.funcs.iter().enumerate() {
        let name = f.name.as_str();
        let face = faces.contains(name) || classes.iter().any(|c| is_member(name, c));
        if face && !f.is_declaration() {
            out.push(FuncId(i as u32));
        }
    }
    for n in faces.iter().filter(|n| !classes.contains(&n.as_str())) {
        let found = (out.iter()).any(|f| module.func_name(*f) == n.as_str());
        assert!(found, "the unit's export `{n}` lowered to no function");
    }
    out
}

/// Whether `name` is a function the class `class` declares: a method
/// or accessor, a static member, the constructor, or a twin of one.
fn is_member(name: &str, class: &str) -> bool {
    let after = |prefix: &str| {
        let rest = name.strip_prefix(prefix)?.strip_prefix(class)?;
        Some(rest)
    };
    let member = ["__cm_", "__sm_", "__cmany_", "__smany_"]
        .iter()
        .any(|p| after(p).is_some_and(|r| r.starts_with("__")));
    let ctor = ["__new_", "__ctorany_"]
        .iter()
        .any(|p| after(p).is_some_and(|r| r.is_empty() || r.starts_with('$')));
    member || ctor
}

#[cfg(test)]
mod tests {
    use super::is_member;

    #[test]
    fn members_of_a_class_and_not_of_its_namesakes() {
        for name in [
            "__cm_EventEmitter__emit",
            "__sm_EventEmitter__listenerCount",
            "__cmany_EventEmitter__on",
            "__new_EventEmitter",
            "__new_EventEmitter$$anyw",
            "__ctorany_EventEmitter",
        ] {
            assert!(is_member(name, "EventEmitter"), "{name}");
        }
        for name in [
            "__cm_EventEmitterX__emit",
            "__new_EventEmitterX",
            "__cm_Event__emit",
            "EventEmitter",
        ] {
            assert!(!is_member(name, "EventEmitter"), "{name}");
        }
    }
}
