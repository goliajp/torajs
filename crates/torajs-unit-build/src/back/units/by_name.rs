//! Where a placed unit's references by name land: on slots, never on
//! a program function by its spelling. Only the address of an external
//! function is a symbol, its C name's.

use std::collections::{HashMap, HashSet};

use torajs_core::ssa::{FuncId, Module};

use super::reach::{Owners, declared};

/// A reference of a placed unit the link does not honour: an internal
/// error, where [`super::stop`] is a unit that does not fit the program.
#[derive(Debug, PartialEq, Eq)]
pub struct PlaceError(String);

impl PlaceError {
    pub(super) fn unbound(name: &str) -> Self {
        Self(format!(
            "a linked unit references the `__vd_` declaration `{name}`, \
             which no call of the program binds to a body"
        ))
    }
}

impl std::fmt::Display for PlaceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a reference of a unit by name lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Lands<'a> {
    /// The slot it calls or takes the address of.
    Slot(usize),
    /// The slot of a declaration of an external function, a runtime one
    /// for example, which has no code in the slot. A call names the slot,
    /// as the program's own calls do until those of external functions
    /// are rewritten; the address is the symbol of `c_name`.
    External { slot: usize, c_name: &'a str },
    /// A `__vd_` declaration no call of the program binds to a body.
    Unbound,
}

/// Where a reference of a unit by each name lands: the program's
/// `__vd_` declarations at the bodies they are bound to, and each
/// name's owner among the units, when placed. A declaration of a unit's
/// function that no unit fills has no code anywhere: neither its name
/// nor a `__vd_` declaration bound to it is here.
pub(super) type ByName<'a> = HashMap<&'a str, Lands<'a>>;

pub(super) fn by_name<'a>(
    module: &'a Module,
    owners: &Owners<'a>,
    slots: &[Vec<Option<usize>>],
) -> ByName<'a> {
    let (unfilled, external) = unowned(module, owners);
    let vd = (module.funcs.iter().enumerate())
        .filter(|(_, f)| f.origin.is_vd_decl())
        .map(|(i, f)| (f.name.as_str(), i));
    let placed = (owners.iter()).filter_map(|(name, &(k, u))| Some((*name, slots[k][u]?)));
    lookup(vd, &module.vd_binds, &unfilled, &external, placed)
}

/// The program's declarations no unit owns, by slot: those of a unit's
/// functions, which nothing fills, and those of external functions,
/// every declaration outside `Module::unit_code`, with their C names.
pub(super) fn unowned<'a>(
    module: &'a Module,
    owners: &Owners,
) -> (HashSet<usize>, HashMap<usize, &'a str>) {
    let unfilled = (declared(module).into_iter())
        .filter(|(name, _)| !owners.contains_key(name))
        .map(|(_, slot)| slot)
        .collect();
    let external = (module.funcs.iter().enumerate())
        .filter(|(i, f)| f.is_declaration() && !module.unit_code.contains(&FuncId(*i as u32)))
        .map(|(i, f)| (i, f.name.as_str()))
        .collect();
    (unfilled, external)
}

/// [`ByName`] of the `__vd_` declarations (`vd`) at the bodies `binds`
/// binds them to, and of the placed owners (`placed`), by name and
/// slot. `unfilled` and `external` are what [`unowned`] returns.
pub(super) fn lookup<'a>(
    vd: impl Iterator<Item = (&'a str, usize)>,
    binds: &[(FuncId, FuncId)],
    unfilled: &HashSet<usize>,
    external: &HashMap<usize, &'a str>,
    placed: impl Iterator<Item = (&'a str, usize)>,
) -> ByName<'a> {
    let binds: HashMap<_, _> = binds
        .iter()
        .map(|(d, b)| (d.0 as usize, b.0 as usize))
        .collect();
    let mut by_name: ByName = vd
        .filter_map(|(name, decl)| match binds.get(&decl) {
            Some(body) if unfilled.contains(body) => None,
            Some(&slot) => Some((
                name,
                match external.get(&slot) {
                    Some(&c_name) => Lands::External { slot, c_name },
                    None => Lands::Slot(slot),
                },
            )),
            None => Some((name, Lands::Unbound)),
        })
        .collect();
    by_name.extend(placed.map(|(name, slot)| (name, Lands::Slot(slot))));
    by_name
}
