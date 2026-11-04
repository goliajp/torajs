//! The signatures of the methods each class declares, as the program
//! spells them.
//!
//! A call through a class type `N` runs the method of whatever class's
//! instance stands behind it, handing it the arguments `N`'s method
//! takes and reading back what `N`'s returns. When an instance of `P`
//! crosses into `N` and the two declare a method with parameters or a
//! return spelled differently, `P`'s method may meet an instance of a
//! class its own types do not name, which no admission ever noted; the
//! class types are then left open (`check_assignable::class_open`).
//! A read through a getter and a write through a setter run the same
//! way: the getter's return and the setter's parameter count as the
//! signature of the member they face.

use std::collections::HashMap;

use super::{Table, chain};

/// A method's parameter annotations past `this`, then its return
/// annotation; `None` where the program wrote none.
pub(super) type Sig = (Vec<Option<String>>, Option<String>);

/// How a member is reached: called, read through its getter, or
/// written through its setter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Face {
    Call,
    Get,
    Set,
}

/// The signature of the method body `params` / `ret`.
pub(super) fn of(params: &[crate::ast::Param], ret: &Option<String>) -> Sig {
    let ps = params.iter().skip_while(|p| p.name == "__this");
    (ps.map(|p| p.type_ann.clone()).collect(), ret.clone())
}

/// Note the class types open when some class among `sources` standing
/// where a `to` is expected declares a method or accessor `to`'s chain
/// declares with another signature, or does not declare it as one (an
/// arrow function field, a field where `to` has a getter).
pub(super) fn note(table: &Table, to: &str, sources: &[String]) {
    crate::check_assignable::class_open::note_methods(disagree(table, to, sources));
}

fn disagree(table: &Table, to: &str, sources: &[String]) -> bool {
    let sig = |c: &str, m: &(String, Face)| {
        chain(&table.parents, c).find_map(|a| table.sigs.get(a).and_then(|s| s.get(m)))
    };
    let wanted: Vec<&(String, Face)> = (chain(&table.parents, to))
        .filter_map(|c| table.sigs.get(c))
        .flat_map(|s| s.keys())
        .collect();
    let sources = sources.iter().filter(|f| table.parents.contains_key(*f));
    sources.into_iter().any(|f| {
        (wanted.iter()).any(|m| match (sig(to, m), sig(f, m)) {
            (Some(t), Some(f)) => !agree(m.1, t, f),
            (Some(_), None) => true,
            (None, _) => false,
        })
    })
}

/// A parameter either side leaves unannotated takes any value only when
/// both do; a return agrees only when both spell it alike, and a setter
/// spells none.
fn agree(face: Face, (tps, tr): &Sig, (fps, fr): &Sig) -> bool {
    (tr.is_some() || face == Face::Set) && tr == fr && tps.iter().zip(fps).all(|(t, f)| t == f)
}

/// The signatures by class, then by member name and face.
pub(super) type Sigs = HashMap<String, HashMap<(String, Face), Sig>>;
