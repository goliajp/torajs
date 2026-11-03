//! One property, three layout slots: an accessor spells `x` as
//! `__getter_x` / `__setter_x` beside the data slot `x`.
//!
//! Property definitions run in source order (§13.2.5.5), each through
//! [[DefineOwnProperty]] (§10.1.6.3): a data member — `x: v`, or a key
//! a spread copies with CreateDataProperty (§7.3.25) — turns an
//! accessor property into a data property, dropping both halves; an
//! accessor half turns a data property into an accessor and keeps the
//! other half. The property keeps its place in key order either way.

use torajs_wtf8::Wtf8;

use super::accessor_slot;
use crate::ast::PropKey;

/// Whether defining the member `new` replaces the earlier member `old`
/// spelled under another slot name of the same property.
pub(crate) fn replaces(new: &Wtf8, old: &Wtf8) -> bool {
    if new == old {
        return false;
    }
    match accessor_slot(new) {
        None => accessor_slot(old).is_some_and(|(_, p)| p == new),
        Some((_, p)) => old == p,
    }
}

/// Clear the way for the member `name` in `fields`: the first member it
/// replaces takes its spelling in place, the others leave.
pub(crate) fn make_way<T>(fields: &mut Vec<(PropKey, T)>, name: &PropKey) {
    let at: Vec<usize> = (fields.iter().enumerate())
        .filter(|(_, (k, _))| replaces(name, k))
        .map(|(i, _)| i)
        .collect();
    for &i in at.iter().skip(1).rev() {
        fields.remove(i);
    }
    if let Some(&i) = at.first() {
        fields[i].0 = name.clone();
    }
}

/// Define the member `name` in `fields` with `v`: once it has cleared
/// its way it takes the slot spelled `name`, or a new one at the end.
pub(crate) fn define<T>(fields: &mut Vec<(PropKey, T)>, name: &PropKey, v: T) {
    make_way(fields, name);
    match fields.iter_mut().find(|(k, _)| k == name) {
        Some(f) => f.1 = v,
        None => fields.push((name.clone(), v)),
    }
}
