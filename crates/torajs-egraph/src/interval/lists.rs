//! One constraint list per block, all of them in one buffer: a block's
//! list is a span of it, so filling every block's list allocates as
//! the buffer grows rather than once per block.

use super::refine::Constraint;

pub(super) struct Lists {
    flat: Vec<Constraint>,
    /// per block, its list's start and end in `flat`
    span: Vec<(u32, u32)>,
}

impl Lists {
    /// An empty list for each of `blocks` blocks.
    pub(super) fn empty(blocks: usize) -> Self {
        Lists {
            flat: Vec::new(),
            span: vec![(0, 0); blocks],
        }
    }

    /// Block `b`'s list.
    pub(super) fn get(&self, b: usize) -> &[Constraint] {
        let (start, end) = self.span[b];
        &self.flat[start as usize..end as usize]
    }

    /// Make `cs` block `b`'s list, which was empty.
    pub(super) fn set(&mut self, b: usize, cs: impl IntoIterator<Item = Constraint>) {
        let start = self.flat.len() as u32;
        self.flat.extend(cs);
        self.span[b] = (start, self.flat.len() as u32);
    }

    /// Every block's list, in block order.
    pub(super) fn iter(&self) -> impl Iterator<Item = &[Constraint]> {
        (0..self.span.len()).map(|b| self.get(b))
    }
}
