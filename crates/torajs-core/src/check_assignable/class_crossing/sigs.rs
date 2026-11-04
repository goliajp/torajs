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

use std::collections::HashMap;

use super::{Table, chain};

/// A method's parameter annotations past `this`, then its return
/// annotation; `None` where the program wrote none.
pub(super) type Sig = (Vec<Option<String>>, Option<String>);

/// The signature of the method body `params` / `ret`.
pub(super) fn of(params: &[crate::ast::Param], ret: &Option<String>) -> Sig {
    let ps = params.iter().skip_while(|p| p.name == "__this");
    (ps.map(|p| p.type_ann.clone()).collect(), ret.clone())
}

/// Note the class types open when some class among `sources` standing
/// where a `to` is expected declares a method `to`'s chain declares
/// with another signature.
pub(super) fn note(table: &Table, to: &str, sources: &[String]) {
    crate::check_assignable::class_open::note_methods(disagree(table, to, sources));
}

fn disagree(table: &Table, to: &str, sources: &[String]) -> bool {
    let sig = |c: &str, m: &str| {
        chain(&table.parents, c).find_map(|a| table.sigs.get(a).and_then(|s| s.get(m)))
    };
    let wanted: Vec<&String> = (chain(&table.parents, to))
        .filter_map(|c| table.methods.get(c))
        .flatten()
        .collect();
    let sources = sources.iter().filter(|f| table.parents.contains_key(*f));
    sources.into_iter().any(|f| {
        (wanted.iter()).any(|m| match (sig(to, m), sig(f, m)) {
            (Some(t), Some(f)) => !agree(t, f),
            _ => false,
        })
    })
}

/// A parameter either side leaves unannotated takes any value only when
/// both do; a return agrees only when both spell it alike.
fn agree((tps, tr): &Sig, (fps, fr): &Sig) -> bool {
    tr.is_some() && tr == fr && tps.iter().zip(fps).all(|(t, f)| t == f)
}

/// The signatures by class and method.
pub(super) type Sigs = HashMap<String, HashMap<String, Sig>>;
