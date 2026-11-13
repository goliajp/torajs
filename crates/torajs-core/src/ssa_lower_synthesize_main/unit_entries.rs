//! The functions code outside a unit compiled on its own calls
//! directly (`Module::unit_entries`): the unit's init, each function it
//! exports, and the constructor, methods (generators included), static
//! members and accessors of each class it exports and of each ancestor
//! of one, twins included. Under the opaque mode a whole program names
//! the same functions of every unit module (`UnitMarks::is_entry`),
//! with no init: its top level is the program's.

use crate::ast::Ast;
use crate::ast::unit_marks::is_ctor;
use crate::ssa::{FuncId, Module};

/// The entries of the unit `ast` is compiled as, `init` first, or of
/// the unit modules under the opaque mode; none otherwise. In a unit,
/// an exported function that lowered to no body under its source name,
/// or an exported class with no constructor, stops the build: the
/// program would call nothing.
pub(crate) fn collect(ast: &Ast, module: &Module, init: FuncId) -> Vec<FuncId> {
    if !ast.units.opaque {
        return Vec::new();
    }
    let unit = ast.units.unit.is_some();
    let mut out = if unit { vec![init] } else { Vec::new() };
    for (i, f) in module.funcs.iter().enumerate() {
        if ast.units.is_entry(f.name.as_str()) && !f.is_declaration() {
            out.push(FuncId(i as u32));
        }
    }
    if !unit {
        return out;
    }
    let lowered = |pred: &dyn Fn(&str) -> bool| out.iter().any(|f| pred(module.func_name(*f)));
    for n in &ast.units.faces {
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
