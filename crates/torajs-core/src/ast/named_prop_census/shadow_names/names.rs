//! What one pass of the shadow census collects, by the kind of the
//! value each write stores.

use std::collections::{HashMap, HashSet};

use super::super::accessor_names::Reach;
use super::super::write_hit::{Hit, Kind};
use crate::check::Type;

/// The names a pass reaches. `unknown` holds every name written a
/// value that is no number, which may shadow any slot but a number
/// slot; `any`, `string` and `boolean` split it by what the value was.
#[derive(Default)]
pub(super) struct Names {
    pub(super) unknown: HashSet<String>,
    pub(super) number: HashSet<String>,
    pub(super) any: HashSet<String>,
    pub(super) string: HashSet<String>,
    pub(super) boolean: HashSet<String>,
    pub(super) all_unknown: bool,
    pub(super) all_number: bool,
    /// The names a delete reaches, and whether one reaches every name.
    pub(super) deleted: HashSet<String>,
    pub(super) all_deleted: bool,
    /// (class, name): written a value of any kind by a typed store into
    /// an instance of the class (`super::classed`).
    pub(super) classed: HashSet<(String, String)>,
    /// Each store counted, when the census keeps them.
    pub(super) sites: Vec<super::StoreSite>,
}

impl Names {
    pub(super) fn take(&mut self, hit: &Hit) {
        match hit {
            Hit::None => {}
            Hit::Name(n, k) => self.name(n, *k),
            Hit::Field(c, n) => {
                self.classed.insert((c.clone(), n.clone()));
            }
            Hit::Names(ns) => {
                for (n, k) in ns {
                    self.name(n, *k);
                }
            }
            Hit::All(Kind::Number) => self.all_number = true,
            Hit::All(_) => self.all_unknown = true,
        }
    }

    /// Count each field of a class the checker noted an `any` value
    /// behind as written a value of any kind by a store keyed by the
    /// class (`structs` holds the class structs), and each field an
    /// object type's receivers read by name
    /// (`class_crossing::struct_shape`) as written a value of any kind:
    /// the cell such a receiver holds may lack it, or hold it as
    /// another kind.
    pub(super) fn take_any_fields(&mut self, structs: &HashMap<String, Type>) {
        let stores = crate::check_assignable::class_crossing::any_field_stores(structs);
        self.classed.extend(stores);
        self.any
            .extend(crate::check_assignable::class_crossing::struct_any_names());
    }

    /// The names a store of the pass reached, whatever the value: by
    /// name, or by a typed store into an instance of a class. Taken
    /// before [`Names::take_any_fields`] joins names no store wrote.
    pub(super) fn stored(&self) -> HashSet<String> {
        let by_name = [&self.any, &self.number, &self.string, &self.boolean];
        let classed = self.classed.iter().map(|(_, n)| n);
        by_name
            .into_iter()
            .flatten()
            .chain(classed)
            .cloned()
            .collect()
    }

    /// Note what the delete that `hit` names reaches.
    pub(super) fn delete(&mut self, hit: &Hit) {
        match hit {
            Hit::None => {}
            Hit::Name(n, _) | Hit::Field(_, n) => {
                self.deleted.insert(n.to_string());
            }
            Hit::Names(ns) => (self.deleted).extend(ns.iter().map(|(n, _)| n.clone())),
            Hit::All(_) => self.all_deleted = true,
        }
    }

    /// Whether some write reached `n` with a value of another kind than
    /// a number, by its name or through a class.
    #[inline]
    pub(super) fn reaches(&self, n: &str) -> bool {
        self.unknown.contains(n) || self.classed.iter().any(|(_, k)| k == n)
    }

    /// The names some write reached with a value of another kind than a
    /// number, by their name or through a class (a name may repeat).
    #[inline]
    pub(super) fn unknown_names(&self) -> impl Iterator<Item = &String> {
        (self.unknown.iter()).chain(self.classed.iter().map(|(_, n)| n))
    }

    fn name(&mut self, n: &str, k: Kind) {
        let by_kind = match k {
            Kind::Number => &mut self.number,
            Kind::String => &mut self.string,
            Kind::Boolean => &mut self.boolean,
            Kind::Unknown => &mut self.any,
        };
        by_kind.insert(n.to_string());
        if k != Kind::Number {
            self.unknown.insert(n.to_string());
        }
    }

    pub(super) fn reach(all: bool, names: HashSet<String>) -> Reach {
        match (all, names.is_empty()) {
            (true, _) => Reach::All,
            (false, true) => Reach::None,
            (false, false) => Reach::Names(names),
        }
    }
}
