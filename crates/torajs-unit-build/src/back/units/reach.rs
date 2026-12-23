//! Which functions of the units a program links are placed, and the
//! slot each lands on among the program's.
//!
//! A name has one owner: the first unit in link order that has a
//! function row of it. The owner's function fills the program's
//! declaration of the name and is what another unit reaches by the
//! name; a later unit's function of the same name is that unit's own,
//! placed when its own code reaches it, in a slot of its own.

use std::collections::HashMap;

use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::Module;
use torajs_link::link_config::LinkFn;
use torajs_link::symbol::{ProgramName, SsaName, program_symbol};
use torajs_unit::{FunctionRow, ProgramName as UnitName, RelocRow, RelocTargetRef, UnitView};

/// a function name → the first unit in link order that has a function
/// row of that name, and the row
pub(super) type Owners<'a> = HashMap<&'a str, (usize, usize)>;

pub(super) fn owners<'a>(views: &[UnitView<'a>]) -> Owners<'a> {
    let mut owners = Owners::new();
    for (k, view) in views.iter().enumerate() {
        for (u, row) in view.rows::<FunctionRow>().enumerate() {
            owners.entry(row.symbol).or_insert((k, u));
        }
    }
    owners
}

/// The program's declarations, by name, that a unit may fill.
pub(super) fn declared(module: &Module) -> HashMap<&str, usize> {
    module
        .unit_code
        .iter()
        .map(|id| (id.0 as usize, &module.funcs[id.0 as usize]))
        .filter(|(_, f)| f.is_declaration())
        .map(|(i, f)| (f.name.as_str(), i))
        .collect()
}

/// By unit and the unit's function index: whether the program places
/// it, as the owner of a name the program declares or as a function a
/// placed function's code reaches, in its own unit or by name.
pub(super) fn reached(
    views: &[UnitView],
    declared: &HashMap<&str, usize>,
    owners: &Owners,
) -> Vec<Vec<bool>> {
    let mut on: Vec<Vec<bool>> = (views.iter())
        .map(|v| vec![false; v.rows::<FunctionRow>().count()])
        .collect();
    let mut work = Vec::new();
    let mut mark = |(k, u): (usize, usize), work: &mut Vec<_>| {
        if !std::mem::replace(&mut on[k][u], true) {
            work.push((k, u));
        }
    };
    for name in declared.keys() {
        if let Some(&row) = owners.get(name) {
            mark(row, &mut work);
        }
    }
    while let Some((k, u)) = work.pop() {
        let view = &views[k];
        for r in view.rows_in::<RelocRow>(view.row::<FunctionRow>(u).relocs) {
            match r.target {
                RelocTargetRef::Func(j) | RelocTargetRef::BoxedEntry(j) => {
                    mark((k, j as usize), &mut work);
                }
                // a `VdDecl` names a function of the program
                RelocTargetRef::Program(UnitName::LinkedUnit(n) | UnitName::Named(n)) => {
                    if let Some(&row) = owners.get(n) {
                        mark(row, &mut work);
                    }
                }
                _ => {}
            }
        }
    }
    on
}

/// Where each function of each unit lands among the program's, by unit
/// and the unit's function index: the program's declaration of a name
/// it owns, or a new slot after the program's functions; `None` when
/// not placed.
pub(super) fn slots(
    views: &[UnitView],
    declared: &HashMap<&str, usize>,
    owners: &Owners,
    on: &[Vec<bool>],
    funcs: &mut Vec<LinkFn>,
) -> Vec<Vec<Option<usize>>> {
    let mut slot = |at: (usize, usize), row: FunctionRow| {
        let fills = (declared.get(row.symbol)).filter(|_| owners[row.symbol] == at);
        fills.copied().unwrap_or_else(|| {
            funcs.push(LinkFn {
                name: program_symbol(ProgramName::Fn {
                    name: SsaName::unit_function(row),
                    local: false,
                }),
                bytes: Vec::new(),
                relocs: Vec::new(),
                frame: FrameLayout::leaf_no_spill(),
                exported: false,
            });
            funcs.len() - 1
        })
    };
    (views.iter().zip(on).enumerate())
        .map(|(k, (view, on))| {
            (view.rows::<FunctionRow>().zip(on).enumerate())
                .map(|(u, (row, &on))| on.then(|| slot((k, u), row)))
                .collect()
        })
        .collect()
}
