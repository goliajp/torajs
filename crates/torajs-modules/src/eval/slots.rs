//! The registration words in `marks`: one per edge, and one per module
//! that GatherAsynchronousTransitiveDependencies found for a deferred
//! edge (see [`Graph::marks_len`]).
//!
//! A nonzero registration word is `(sequence << 1) | via_root`: the
//! importer was appended to the [[AsyncParentModules]] of the requested
//! module, or of its cycle root when `via_root` is set, as the
//! `sequence`-th registration overall.

use super::{Graph, UnitState};

/// Every registration word with the importer it belongs to and the
/// module it names, in edge order.
pub(super) struct Slots<'a> {
    graph: Graph<'a>,
    marks: &'a [u32],
    // next edge, the unit that may own it, and the next module slot of a
    // deferred edge together with that edge's rank
    edge: u32,
    unit: usize,
    item: u32,
    rank: u32,
}

impl<'a> Slots<'a> {
    pub(super) fn new(graph: Graph<'a>, marks: &'a [u32]) -> Self {
        Self {
            graph,
            marks,
            edge: 0,
            unit: 0,
            item: 0,
            rank: 0,
        }
    }

    // edge ranges of units with edges are increasing, so the owner of
    // each edge is found by walking forward
    fn owner(&mut self) -> Option<u32> {
        let units = self.graph.units();
        while let Some(u) = units.get(self.unit) {
            if u.edge_count != 0 && u.first_edge + u.edge_count > self.edge {
                return (u.first_edge <= self.edge).then_some(self.unit as u32);
            }
            self.unit += 1;
        }
        None
    }
}

impl Iterator for Slots<'_> {
    /// (importer, index into `marks`, requested module)
    type Item = (u32, usize, u32);

    fn next(&mut self) -> Option<Self::Item> {
        loop {
            let edge = *self.graph.edges().get(self.edge as usize)?;
            let owner = self.owner();
            if !edge.deferred {
                let slot = self.edge as usize;
                self.edge += 1;
                match owner {
                    Some(src) => return Some((src, slot, edge.target)),
                    None => continue,
                }
            }
            let tla = self.graph.tla_units();
            let base = self.graph.region(self.rank);
            let k = self.item;
            if let Some(src) = owner
                && k < tla
                && self.marks[base + k as usize] != 0
            {
                self.item += 1;
                let target = self.marks[base + k as usize] - 1;
                return Some((src, base + (tla + k) as usize, target));
            }
            self.item = 0;
            self.rank += 1;
            self.edge += 1;
        }
    }
}

/// The module a registration word made `target`'s importer an async
/// parent of.
pub(super) fn registered_target<E>(states: &[UnitState<E>], target: u32, mark: u32) -> u32 {
    if mark & 1 == 1 {
        states[target as usize].scc_root(target)
    } else {
        target
    }
}
