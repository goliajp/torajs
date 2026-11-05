//! The members whose typed reads the checker types `any`, and the reads
//! that asked.
//!
//! An any-lane write can leave a member holding a value of another type
//! (`ast::ShadowedNames`); the census needs the checker's types, so a
//! run is seeded with what the run before found, and runs again while
//! the set grows. Only a member read consults the set, so a run whose
//! reads would all answer the same under the grown set types every
//! expression the same: recording which reads asked lets the fixpoint
//! skip that run.

use std::collections::{HashMap, HashSet};

use crate::ast::named_prop_census::shadow_names::classed::HeldMemo;
use crate::ast::named_prop_census::shadow_names::{ShadowedNames, SlotKind};

const KINDS: [SlotKind; 5] = [
    SlotKind::Number,
    SlotKind::String,
    SlotKind::Boolean,
    SlotKind::Other,
    SlotKind::Accessor,
];

#[derive(Default)]
pub(crate) struct ShadowedReads {
    /// The names this run retypes.
    pub(crate) names: ShadowedNames,
    /// The members a read asked about, by the kind of their slot
    /// (`KINDS` order, which is the enum's).
    asked: [HashSet<String>; 5],
    /// The reads through a class type the set left typed as declared:
    /// (class, member, slot).
    narrowed: HashSet<(String, String, SlotKind)>,
    held: HeldMemo,
}

impl ShadowedReads {
    pub(crate) fn seeded(names: ShadowedNames) -> Self {
        ShadowedReads {
            names,
            ..Default::default()
        }
    }

    /// Whether the read of the member `name`, whose slot is a `slot`
    /// one, types `any`, noting that it asked.
    pub(crate) fn retypes(&mut self, name: &str, slot: SlotKind) -> bool {
        // a member the compiler mints never mistypes, whatever grows
        if name.starts_with("__") {
            return false;
        }
        let asked = &mut self.asked[slot as usize];
        if !asked.contains(name) {
            asked.insert(name.to_string());
        }
        self.names.may_mistype(name, slot)
    }

    /// [`ShadowedReads::retypes`] for a read through a value of the
    /// class type `class` (`shadow_names::classed::key`).
    pub(crate) fn retypes_in(
        &mut self,
        (name, slot): (&str, SlotKind),
        class: &str,
        parents: &HashMap<String, Option<String>>,
    ) -> bool {
        // a name no store keyed by a class reaches reads as through any type
        if !self.names.classed.has_name(name) {
            return self.retypes(name, slot);
        }
        let hit = (self.names).may_mistype_in((name, slot), class, (parents, &self.held));
        if !hit {
            (self.narrowed).insert((class.to_string(), name.to_string(), slot));
        }
        hit
    }

    /// Whether a run seeded with `more` too would answer some read of
    /// this run otherwise: under the grown set, or under what the checker
    /// has noted since about what stands behind a class type.
    pub(crate) fn would_retype(
        &self,
        more: &ShadowedNames,
        parents: &HashMap<String, Option<String>>,
    ) -> bool {
        let narrowed = |names: &ShadowedNames| {
            (self.narrowed.iter())
                .any(|(c, n, slot)| names.may_mistype_in((n, *slot), c, (parents, &self.held)))
        };
        if more.is_subset(&self.names) {
            return narrowed(&self.names);
        }
        let mut grown = self.names.clone();
        grown.extend(more.clone());
        if narrowed(&grown) {
            return true;
        }
        let flips = |n: &String, slot: SlotKind| {
            grown.may_mistype(n, slot) && !self.names.may_mistype(n, slot)
        };
        (KINDS.iter().zip(&self.asked)).any(|(k, names)| names.iter().any(|n| flips(n, *k)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(unknown: &[&str], number: &[&str]) -> ShadowedNames {
        ShadowedNames {
            unknown: unknown.iter().map(|s| s.to_string()).collect(),
            number: number.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        }
    }

    #[test]
    fn a_run_whose_reads_answer_alike_needs_no_successor() {
        let mut r = ShadowedReads::seeded(names(&["a"], &[]));
        assert!(r.retypes("a", SlotKind::Number));
        assert!(!r.retypes("b", SlotKind::Number));
        assert!(!r.retypes("s", SlotKind::String));
        // a number written into a number member changes no read
        let p = HashMap::new();
        assert!(!r.would_retype(&names(&[], &["b"]), &p));
        // nor does a name no read asked about
        assert!(!r.would_retype(&names(&["z"], &["z"]), &p));
        // a number written into a string member does
        assert!(r.would_retype(&names(&[], &["s"]), &p));
        assert!(r.would_retype(&names(&["b"], &[]), &p));
        // a string written into a string member changes no read; a
        // boolean does
        let more = |string: &[&str], boolean: &[&str]| ShadowedNames {
            string: string.iter().map(|s| s.to_string()).collect(),
            boolean: boolean.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        assert!(!r.would_retype(&more(&["s"], &[]), &p));
        assert!(r.would_retype(&more(&[], &["s"]), &p));
    }

    #[test]
    fn an_accessor_read_retypes_on_a_delete_only() {
        let deleted = |ds: &[&str]| ShadowedNames {
            deleted: ds.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let mut seed = names(&["u"], &["n"]);
        seed.extend(deleted(&["d"]));
        let mut r = ShadowedReads::seeded(seed);
        let p = HashMap::new();
        assert!(r.retypes("d", SlotKind::Accessor));
        // the getter answers a read whatever value a [[Set]] wrote
        assert!(!r.retypes("n", SlotKind::Accessor));
        assert!(!r.retypes("u", SlotKind::Accessor));
        assert!(!r.would_retype(&names(&["n", "u"], &["n"]), &p));
        assert!(r.would_retype(&deleted(&["n"]), &p));
        let all = ShadowedNames {
            deleted_all: true,
            ..Default::default()
        };
        assert!(r.would_retype(&all, &p));
    }
}
