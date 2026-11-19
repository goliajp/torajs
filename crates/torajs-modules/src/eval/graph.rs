//! The module graph a [`Machine`](super::Machine) runs over.

use super::EvalError;

/// The most modules a [`Graph`] may hold.
pub const MAX_UNITS: usize = (u32::MAX - 1) as usize;

/// The most edges a [`Graph`] may hold.
///
/// An edge's registration as an async parent is stored with one bit of
/// tag next to a sequence number, so edge numbers keep the top bit free.
pub const MAX_EDGES: usize = (u32::MAX >> 1) as usize;

/// One module of a [`Graph`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Unit {
    /// Index into the graph's edges of this module's first requested
    /// module.
    pub first_edge: u32,
    /// How many edges, from `first_edge` on, belong to this module, in
    /// source order of its imports ([[RequestedModules]]).
    pub edge_count: u32,
    /// Whether the module itself contains top-level await ([[HasTLA]]).
    pub has_tla: bool,
}

/// One requested module: an edge from the importing [`Unit`] to the
/// module the request resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Edge {
    /// Index of the imported module.
    pub target: u32,
    /// Whether the request is in the defer phase (`import defer`).
    ///
    /// Linking follows deferred edges; evaluation does not enter their
    /// target. The asynchronous transitive dependencies that the
    /// import-defer proposal evaluates eagerly in place of a deferred
    /// module are expected as ordinary edges from the same importer.
    pub deferred: bool,
}

/// A module graph whose indices have been checked.
///
/// Modules are numbered by their position in the unit slice. The edges
/// of different modules must not overlap, and the edge ranges of modules
/// with at least one edge must appear in increasing order.
///
/// Between calls on the same [`Machine`](super::Machine) state, a graph
/// may only grow at the end: new modules after the existing ones and new
/// edges after the existing edges. The state stores facts keyed by
/// module and edge index (a module's [[HasTLA]] decides its
/// [[AsyncEvaluationOrder]], and each edge's async parent registration
/// is kept at that edge's index), so changing an existing module or edge
/// leaves the state describing a different graph.
#[derive(Debug, Clone, Copy)]
pub struct Graph<'a> {
    units: &'a [Unit],
    edges: &'a [Edge],
}

impl<'a> Graph<'a> {
    /// Checks the indices of `units` and `edges` and wraps them.
    ///
    /// # Errors
    ///
    /// [`EvalError::GraphTooLarge`] past [`MAX_UNITS`] or [`MAX_EDGES`],
    /// [`EvalError::EdgeRange`] when a unit's edges overlap another's,
    /// are out of order or end past the edge slice, and
    /// [`EvalError::UnitOutOfRange`] when an edge names a missing module.
    pub fn new(units: &'a [Unit], edges: &'a [Edge]) -> Result<Self, EvalError> {
        if units.len() > MAX_UNITS || edges.len() > MAX_EDGES {
            return Err(EvalError::GraphTooLarge);
        }
        let mut floor = 0u32;
        for u in units {
            if u.edge_count == 0 {
                continue;
            }
            let end = u
                .first_edge
                .checked_add(u.edge_count)
                .ok_or(EvalError::EdgeRange)?;
            if u.first_edge < floor || end as usize > edges.len() {
                return Err(EvalError::EdgeRange);
            }
            floor = end;
        }
        let n = units.len();
        if edges.iter().any(|e| e.target as usize >= n) {
            return Err(EvalError::UnitOutOfRange);
        }
        Ok(Self { units, edges })
    }

    /// The modules.
    pub fn units(&self) -> &'a [Unit] {
        self.units
    }

    /// The edges.
    pub fn edges(&self) -> &'a [Edge] {
        self.edges
    }

    /// The number of modules.
    pub fn len(&self) -> usize {
        self.units.len()
    }

    /// Whether the graph has no modules.
    pub fn is_empty(&self) -> bool {
        self.units.is_empty()
    }

    pub(crate) fn unit(&self, i: u32) -> Unit {
        self.units[i as usize]
    }

    pub(crate) fn edge(&self, i: u32) -> Edge {
        self.edges[i as usize]
    }

    /// Edge indices of `unit`'s requests, in source order.
    pub(crate) fn edge_range(&self, unit: u32) -> core::ops::Range<u32> {
        let u = self.unit(unit);
        if u.edge_count == 0 {
            return 0..0;
        }
        u.first_edge..u.first_edge + u.edge_count
    }
}
