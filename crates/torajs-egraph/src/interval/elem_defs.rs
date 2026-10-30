//! Every def of every value in a body, as one table indexed by value id
//! (the array-class analysis reads them for every value, and most values
//! have exactly one def).

use torajs_core::ssa::{Function, InstKind, ValueId};

pub(super) struct Defs<'a> {
    /// `start[v]..start[v + 1]` is the slice of `kinds` holding `v`'s defs
    start: Vec<u32>,
    /// the defs, grouped by value id, each group in layout order
    kinds: Vec<&'a InstKind>,
}

impl<'a> Defs<'a> {
    pub(super) fn of(func: &'a Function) -> Self {
        let results = || {
            func.blocks
                .iter()
                .flat_map(|b| &b.insts)
                .filter_map(|i| i.result.map(|r| (r.0 as usize, &i.kind)))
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
        let mut slots: Vec<Option<&InstKind>> = vec![None; start[n] as usize];
        for (r, kind) in results() {
            slots[next[r] as usize] = Some(kind);
            next[r] += 1;
        }
        Defs {
            start,
            kinds: slots.into_iter().flatten().collect(),
        }
    }

    /// `v`'s defs, empty when it has none.
    pub(super) fn get(&self, v: ValueId) -> &[&'a InstKind] {
        let i = v.0 as usize;
        match (self.start.get(i), self.start.get(i + 1)) {
            (Some(&a), Some(&b)) => &self.kinds[a as usize..b as usize],
            _ => &[],
        }
    }

    /// The values with at least one def, in ascending id order.
    pub(super) fn iter(&self) -> impl Iterator<Item = (ValueId, &[&'a InstKind])> + '_ {
        self.start
            .windows(2)
            .enumerate()
            .filter(|(_, w)| w[0] < w[1])
            .map(|(i, w)| (ValueId(i as u32), &self.kinds[w[0] as usize..w[1] as usize]))
    }
}
