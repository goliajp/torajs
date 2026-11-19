//! A module's evaluation list (InnerModuleEvaluation steps 11–12 of the
//! import-defer proposal): its requests in source order, each deferred
//! request replaced by GatherAsynchronousTransitiveDependencies of its
//! target, with modules already in the list left out.
//!
//! The lists of deferred requests are computed when the module is
//! entered, over the module states at that moment, and kept in the
//! deferred edge's words of `marks`; ordinary requests are read from the
//! graph as the traversal reaches them.

use super::{Graph, Machine, Status};

impl<E: Clone> Machine<'_, E> {
    /// GatherAsynchronousTransitiveDependencies for every deferred
    /// request of `m`, which has just been entered.
    ///
    /// `stack[seen_from..]` holds the modules a search has seen and
    /// `queue[dfs_from..]` its depth-first stack. Both fit: every module
    /// the search expands is not evaluating, so there are at most as many
    /// as the modules not on the specification's stack (whose length is
    /// `seen_from`), and every module still being traversed is on that
    /// stack (so `dfs_from` is at most `seen_from`).
    pub(super) fn gather_lists(
        &mut self,
        graph: &Graph<'_>,
        m: u32,
        seen_from: usize,
        dfs_from: usize,
    ) {
        let range = graph.edge_range(m);
        if !range.clone().any(|e| graph.edge(e).deferred) {
            return;
        }
        let mut rank = graph.deferred_before(range.start);
        self.states[m as usize].defer_rank = rank;
        for e in range {
            if graph.edge(e).deferred {
                self.gather_one(graph, m, e, rank, seen_from, dfs_from);
                rank += 1;
            }
        }
    }

    /// GatherAsynchronousTransitiveDependencies of the target of `m`'s
    /// deferred edge `edge`, whose rank among deferred edges is `rank`.
    fn gather_one(
        &mut self,
        graph: &Graph<'_>,
        m: u32,
        edge: u32,
        rank: u32,
        seen_from: usize,
        dfs_from: usize,
    ) {
        let base = graph.region(rank);
        let start = graph.edge(edge).target;
        let mut found = 0usize;
        let mut seen = seen_from;
        let mut top = dfs_from;
        let mut next = Some(start);
        loop {
            if let Some(x) = next.take() {
                let s = &self.states[x as usize];
                // a module already seen, evaluating, or whose component
                // is evaluated ends this branch
                let stop = s.queued
                    || s.status == Status::Evaluating
                    || self.states[s.scc_root(x) as usize].status == Status::Evaluated;
                if !stop {
                    self.states[x as usize].queued = true;
                    self.stack[seen] = x;
                    seen += 1;
                    if graph.unit(x).has_tla {
                        if !self.listed_before(graph, m, edge, x) {
                            self.marks[base + found] = x + 1;
                            found += 1;
                        }
                    } else {
                        self.states[x as usize].cursor = 0;
                        self.queue[top] = x;
                        top += 1;
                    }
                }
            }
            if top == dfs_from {
                break;
            }
            let x = self.queue[top - 1];
            let range = graph.edge_range(x);
            let e = range.start + self.states[x as usize].cursor;
            if e < range.end {
                self.states[x as usize].cursor += 1;
                next = Some(graph.edge(e).target);
            } else {
                top -= 1;
            }
        }
        for &x in &self.stack[seen_from..seen] {
            self.states[x as usize].queued = false;
        }
    }

    /// Whether `target` is already in `m`'s evaluation list through a
    /// request before edge `before`.
    fn listed_before(&self, graph: &Graph<'_>, m: u32, before: u32, target: u32) -> bool {
        let range = graph.edge_range(m);
        let tla = graph.tla_units() as usize;
        let mut rank = self.states[m as usize].defer_rank;
        for e in range.start..before {
            let edge = graph.edge(e);
            if !edge.deferred {
                if edge.target == target {
                    return true;
                }
                continue;
            }
            let base = graph.region(rank);
            rank += 1;
            if self.marks[base..base + tla]
                .iter()
                .take_while(|&&w| w != 0)
                .any(|&w| w == target + 1)
            {
                return true;
            }
        }
        false
    }

    /// The next entry of `m`'s evaluation list: the index of its
    /// registration word in `marks` and the module.
    pub(super) fn next_item(&mut self, graph: &Graph<'_>, m: u32) -> Option<(usize, u32)> {
        let range = graph.edge_range(m);
        let tla = graph.tla_units();
        loop {
            let s = &self.states[m as usize];
            let e = range.start + s.cursor;
            if e >= range.end {
                return None;
            }
            let edge = graph.edge(e);
            if edge.deferred {
                let k = s.item;
                let base = self.region_of(graph, m, e);
                let word = if k < tla {
                    self.marks[base + k as usize]
                } else {
                    0
                };
                let s = &mut self.states[m as usize];
                if word != 0 {
                    s.item += 1;
                    return Some((base + (tla + k) as usize, word - 1));
                }
                s.cursor += 1;
                s.item = 0;
                continue;
            }
            self.states[m as usize].cursor += 1;
            if !self.listed_before(graph, m, e, edge.target) {
                return Some((e as usize, edge.target));
            }
        }
    }

    /// The registration word of the entry [`Machine::next_item`] last
    /// returned for `m`.
    pub(super) fn current_slot(&self, graph: &Graph<'_>, m: u32) -> usize {
        let s = &self.states[m as usize];
        let e = graph.edge_range(m).start + s.cursor;
        if s.item > 0 {
            self.region_of(graph, m, e) + (graph.tla_units() + s.item - 1) as usize
        } else {
            e as usize - 1
        }
    }

    // the words of `m`'s deferred edge `e` in `marks`
    fn region_of(&self, graph: &Graph<'_>, m: u32, e: u32) -> usize {
        let start = graph.edge_range(m).start;
        let before = (start..e).filter(|&i| graph.edge(i).deferred).count() as u32;
        graph.region(self.states[m as usize].defer_rank + before)
    }
}
