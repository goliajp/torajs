//! Every def site of every value in a body, as one table indexed by
//! value id: point evaluation is built for every function the fold
//! visits, and most values have exactly one def.

use torajs_core::ssa::{Function, ValueId};

use super::Point;

pub(crate) struct PointDefs {
    /// `start[v]..start[v + 1]` is the slice of `points` holding `v`'s defs
    start: Vec<u32>,
    /// the def sites, grouped by value id, each group in layout order
    points: Vec<Point>,
}

impl PointDefs {
    pub(super) fn of(func: &Function) -> Self {
        let results = || {
            func.blocks.iter().enumerate().flat_map(|(bi, b)| {
                b.insts
                    .iter()
                    .enumerate()
                    .filter_map(move |(ii, i)| i.result.map(|r| (r.0 as usize, (bi, ii))))
            })
        };
        // sized by the ids the body defines, not by `values`: a
        // hand-built body may define an id it never declared
        let mut start = vec![0u32; func.values.len() + 1];
        for (r, _) in results() {
            if r + 2 > start.len() {
                start.resize(r + 2, 0);
            }
            start[r + 1] += 1;
        }
        let n = start.len() - 1;
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut next = start.clone();
        let mut points = vec![(0, 0); start[n] as usize];
        for (r, p) in results() {
            points[next[r] as usize] = p;
            next[r] += 1;
        }
        PointDefs { start, points }
    }

    /// `v`'s def sites in layout order, empty when it has none.
    pub(crate) fn get(&self, v: ValueId) -> &[Point] {
        let i = v.0 as usize;
        match (self.start.get(i), self.start.get(i + 1)) {
            (Some(&a), Some(&b)) => &self.points[a as usize..b as usize],
            _ => &[],
        }
    }
}
