//! Which def of a cell every execution reaching a point passed last.

use super::{Point, PointEval};

impl PointEval<'_> {
    /// The one def among `sites` that every execution reaching `point`
    /// passed last, if it exists.
    pub(super) fn unique_last_def(&self, sites: &[Point], point: Point) -> Option<Point> {
        let last = self.lowest_dominating_def(sites, point)?;
        // Every other def must be unable to reach the read point
        // without re-passing `last`.
        for d in sites {
            if *d != last && self.def_reaches_avoiding(*d, point, last) {
                return None;
            }
        }
        Some(last)
    }

    /// The lowest def among `sites` that dominates `point`
    /// (program-point dominance: strictly-dominating block, or same
    /// block at a lower inst index).
    pub(super) fn lowest_dominating_def(&self, sites: &[Point], point: Point) -> Option<Point> {
        let dominating: Vec<Point> = sites
            .iter()
            .copied()
            .filter(|d| self.point_dominates(*d, point))
            .collect();
        dominating.into_iter().max_by(|a, b| {
            if a.0 == b.0 {
                a.1.cmp(&b.1)
            } else if self
                .dom
                .dominates(self.func.blocks[a.0].id, self.func.blocks[b.0].id)
            {
                std::cmp::Ordering::Less
            } else {
                std::cmp::Ordering::Greater
            }
        })
    }
}
