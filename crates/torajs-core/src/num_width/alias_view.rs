//! `TORAJS_ALIAS_CLASS_REPORT=1`: a read-only view of the walk's alias
//! classes over the keys `alias_keys` recorded, for the report the mono
//! pass prints (`check_monomorph::alias_report`).
//!
//! The width analysis joins a plain value copy only when one end holds
//! container evidence, so that scalar copy chains keep their widths
//! apart. Two objects one copy relates are one object whatever the
//! evidence, so the view copies the union-find, joins every copy edge
//! and every nested edge, and closes over congruence again. The
//! analysis's own classes are untouched.
//!
//! Only the literal `1` opens the switch; with it closed nothing here
//! runs and the walk notes nothing beyond the keys.

use std::cell::RefCell;
use std::sync::atomic::{AtomicU8, Ordering};

use super::container::{canon_key, collect_subkeys};
use super::slot_keys::SlotKeyData;
use super::{Analysis, SlotKeyId};
use crate::ast::ExprId;
use crate::ssa::id_hash::{HashMap, HashSet};

const SWITCH: &str = "TORAJS_ALIAS_CLASS_REPORT";

/// The switch, read once per process: 0 not yet read, 1 closed, 2 open.
static ON: AtomicU8 = AtomicU8::new(0);

pub(crate) fn on() -> bool {
    match ON.load(Ordering::Relaxed) {
        0 => {
            let b = std::env::var(SWITCH).ok().as_deref() == Some("1");
            ON.store(if b { 2 } else { 1 }, Ordering::Relaxed);
            b
        }
        v => v == 2,
    }
}

/// What the report reads off the view, spelled for printing.
#[derive(Default)]
pub(crate) struct AliasView {
    /// cared expression → (its key, its class's representative)
    pub(crate) class_of: HashMap<ExprId, (String, String)>,
    /// the function each key was taken in
    pub(crate) fns: HashMap<ExprId, String>,
    /// classes a value the checker types `any` enters
    pub(crate) unknown: HashSet<String>,
    /// classes an argument handed to a callee the walk does not follow
    /// enters: the first such call, and what the callee is
    pub(crate) escaped: HashMap<String, (ExprId, String)>,
}

thread_local! {
    /// the view of the last width analysis, until the mono pass prints it
    static LAST: RefCell<Option<AliasView>> = const { RefCell::new(None) };
}

/// The view of the last analysis, taken.
pub(crate) fn take() -> Option<AliasView> {
    LAST.with(|l| l.borrow_mut().take())
}

/// Build the view after the analysis has joined its classes, when the
/// report is on for this program.
pub(super) fn build(a: &mut Analysis) {
    if !a.alias.report {
        if on() {
            LAST.with(|l| l.borrow_mut().take());
        }
        return;
    }
    let mut uf = a.uf.clone();
    let copies: Vec<(SlotKeyId, SlotKeyId)> = (a.guarded_unions.iter())
        .chain(&a.nested_unions)
        .copied()
        .collect();
    let mut keys: HashSet<SlotKeyId> = HashSet::default();
    for &(x, y) in &copies {
        uf.union(&a.keys, x, y);
        collect_subkeys(&a.keys, x, &mut keys);
        collect_subkeys(&a.keys, y, &mut keys);
    }
    let noted = (a.alias.keys.values().copied())
        .chain(a.alias.unknown.iter().copied())
        .chain(a.alias.escapes.iter().map(|(k, _, _)| *k));
    for k in noted.chain(uf.keys().collect::<Vec<_>>()) {
        collect_subkeys(&a.keys, k, &mut keys);
    }
    // the congruence closure `container::canonicalize` runs, over the copy
    loop {
        let mut changed = false;
        let snapshot: Vec<SlotKeyId> = keys.iter().copied().collect();
        for k in snapshot {
            let inner = match a.keys.data(k) {
                SlotKeyData::Elem(x) => SlotKeyData::Elem(uf.find(x)),
                SlotKeyData::Field(x, n) => SlotKeyData::Field(uf.find(x), n),
                _ => continue,
            };
            let canon = a.keys.mk(inner);
            keys.insert(canon);
            if uf.find(k) != uf.find(canon) {
                uf.union(&a.keys, k, canon);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    // spelled without blanks, one token of a report line
    let spell = |k: SlotKeyId| a.keys.debug(k).replace(' ', "");
    let mut class = |k: SlotKeyId| spell(canon_key(&mut uf, &a.keys, k));
    let mut view = AliasView::default();
    for (eid, k) in &a.alias.keys {
        view.class_of.insert(*eid, (spell(*k), class(*k)));
    }
    view.unknown = a.alias.unknown.iter().map(|k| class(*k)).collect();
    for (k, call, kind) in &a.alias.escapes {
        let c = class(*k);
        view.escaped.entry(c).or_insert((*call, kind.clone()));
    }
    view.fns = std::mem::take(&mut a.alias.fns);
    LAST.with(|l| *l.borrow_mut() = Some(view));
}
