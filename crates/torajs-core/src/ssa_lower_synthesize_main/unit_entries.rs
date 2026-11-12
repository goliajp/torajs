//! The functions code outside a unit compiled on its own calls
//! directly (`Module::unit_entries`): the unit's init, each function it
//! exports, and the constructor, methods (generators included), static
//! members and accessors of each class it exports and of each ancestor
//! of one, twins included.

use crate::ast::Ast;
use crate::ssa::{FuncId, Module};

/// The entries of the unit `ast` is compiled as, `init` first; none
/// outside a unit. An exported function that lowered to no body under
/// its source name, or an exported class with no constructor, stops the
/// build: the program would call nothing.
pub(crate) fn collect(ast: &Ast, module: &Module, init: FuncId) -> Vec<FuncId> {
    if ast.units.unit.is_none() {
        return Vec::new();
    }
    let faces = &ast.units.faces;
    // the exported classes and their ancestors: a subclass's instance
    // answers an inherited method with the ancestor's function
    let open = &ast.units.open;
    let mut out = vec![init];
    for (i, f) in module.funcs.iter().enumerate() {
        let name = f.name.as_str();
        let face = faces.contains(name) || open.iter().any(|c| is_member(name, c));
        if face && !f.is_declaration() {
            out.push(FuncId(i as u32));
        }
    }
    let lowered = |pred: &dyn Fn(&str) -> bool| out.iter().any(|f| pred(module.func_name(*f)));
    for n in faces {
        if ast.class_parents.contains_key(n) {
            let found = lowered(&|name| is_ctor(name, n));
            assert!(found, "the unit's exported class `{n}` has no constructor");
        } else {
            let found = lowered(&|name| name == n);
            assert!(found, "the unit's export `{n}` lowered to no function");
        }
    }
    out
}

/// What `name` spells after `prefix` and `class`, when it starts so.
fn after<'a>(name: &'a str, prefix: &str, class: &str) -> Option<&'a str> {
    name.strip_prefix(prefix)?.strip_prefix(class)
}

/// Whether `name` is the constructor of `class`, or a twin of it.
fn is_ctor(name: &str, class: &str) -> bool {
    ["__new_", "__ctorany_"]
        .iter()
        .any(|p| after(name, p, class).is_some_and(|r| r.is_empty() || r.starts_with('$')))
}

/// Whether `name` is a function the class `class` declares: a method,
/// generator method or accessor, a static member, the constructor, or a
/// twin of one.
fn is_member(name: &str, class: &str) -> bool {
    let member = ["__cm_", "__cm_gen_", "__sm_", "__cmany_", "__smany_"]
        .iter()
        .any(|p| after(name, p, class).is_some_and(|r| r.starts_with("__")));
    member || is_ctor(name, class)
}

#[cfg(test)]
mod tests {
    use super::{is_ctor, is_member};

    #[test]
    fn members_of_a_class_and_not_of_its_namesakes() {
        for name in [
            "__cm_EventEmitter__emit",
            "__cm_gen_EventEmitter__entries",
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
            "__cm_gen_EventEmitterX__entries",
            "__new_EventEmitterX",
            "__cm_Event__emit",
            "__cm_gen_Event__emit",
            "EventEmitter",
        ] {
            assert!(!is_member(name, "EventEmitter"), "{name}");
        }
    }

    #[test]
    fn a_generator_method_of_a_class_whose_name_starts_gen() {
        assert!(is_member("__cm_gen_X__m", "gen_X"));
        assert!(is_member("__cm_gen_X__m", "X"));
        assert!(!is_member("__cm_gen_X__m", "gen"));
    }

    #[test]
    fn constructors_and_their_twins_only() {
        assert!(is_ctor("__new_Readable", "Readable"));
        assert!(is_ctor("__new_Readable$$anywv", "Readable"));
        assert!(is_ctor("__ctorany_Readable", "Readable"));
        assert!(!is_ctor("__cm_Readable__read", "Readable"));
        assert!(!is_ctor("__new_ReadableState", "Readable"));
    }
}
