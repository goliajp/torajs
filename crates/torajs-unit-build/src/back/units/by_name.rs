//! Where a placed unit's references by name land: on slots, never on
//! a program function by its spelling.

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
pub(super) enum Lands {
    /// The slot it calls or takes the address of.
    Slot(usize),
    /// A `__vd_` declaration no call of the program binds to a body.
    Unbound,
}

/// The slots a reference of a unit by name may land on: the program's
/// `__vd_` declarations at the bodies they are bound to, and each
/// name's owner among the units, when placed. A declaration no unit
/// fills has no code: neither its name nor a `__vd_` declaration bound
/// to it is here.
pub(super) type ByName<'a> = HashMap<&'a str, Lands>;

pub(super) fn by_name<'a>(
    module: &'a Module,
    owners: &Owners<'a>,
    slots: &[Vec<Option<usize>>],
) -> ByName<'a> {
    let unfilled = (declared(module).into_iter())
        .filter(|(name, _)| !owners.contains_key(name))
        .map(|(_, slot)| slot)
        .collect();
    let vd = (module.funcs.iter().enumerate())
        .filter(|(_, f)| f.origin.is_vd_decl())
        .map(|(i, f)| (f.name.as_str(), i));
    let placed = (owners.iter()).filter_map(|(name, &(k, u))| Some((*name, slots[k][u]?)));
    lookup(vd, &module.vd_binds, &unfilled, placed)
}

/// [`ByName`] of the `__vd_` declarations (`vd`) at the bodies `binds`
/// binds them to, but for a body in the slots no unit fills
/// (`unfilled`), and of the placed owners (`placed`), by name and slot.
pub(super) fn lookup<'a>(
    vd: impl Iterator<Item = (&'a str, usize)>,
    binds: &[(FuncId, FuncId)],
    unfilled: &HashSet<usize>,
    placed: impl Iterator<Item = (&'a str, usize)>,
) -> ByName<'a> {
    let binds: HashMap<_, _> = binds
        .iter()
        .map(|(d, b)| (d.0 as usize, b.0 as usize))
        .collect();
    let mut by_name: ByName = vd
        .filter_map(|(name, decl)| match binds.get(&decl) {
            Some(body) if unfilled.contains(body) => None,
            Some(&body) => Some((name, Lands::Slot(body))),
            None => Some((name, Lands::Unbound)),
        })
        .collect();
    by_name.extend(placed.map(|(name, slot)| (name, Lands::Slot(slot))));
    by_name
}
