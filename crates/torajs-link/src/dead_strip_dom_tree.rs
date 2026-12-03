//! Immediate dominators over a graph of `u32` nodes rooted at node 0
//! (Cooper, Harvey and Kennedy, "A Simple, Fast Dominance
//! Algorithm"), and the bytes each node's dominator subtree holds:
//! the arithmetic of the dead-strip dominator report.

/// No immediate dominator: the node is not reachable from the root.
pub(crate) const UNREACHED: u32 = u32::MAX;

/// Immediate dominator of every node of `succ`, node 0 the root (its
/// own dominator); [`UNREACHED`] for a node the root does not reach.
pub(crate) fn dominators(succ: &[Vec<u32>]) -> Vec<u32> {
    let n = succ.len();
    let post = postorder(succ);
    let mut order = vec![UNREACHED; n];
    for (k, &v) in post.iter().enumerate() {
        order[v as usize] = k as u32;
    }
    let mut preds: Vec<Vec<u32>> = vec![Vec::new(); n];
    for (v, out) in succ.iter().enumerate() {
        if order[v] != UNREACHED {
            out.iter().for_each(|&w| preds[w as usize].push(v as u32));
        }
    }
    let mut idom = vec![UNREACHED; n];
    idom[0] = 0;
    let intersect = |idom: &[u32], mut a: u32, mut b: u32| {
        while a != b {
            while order[a as usize] < order[b as usize] {
                a = idom[a as usize];
            }
            while order[b as usize] < order[a as usize] {
                b = idom[b as usize];
            }
        }
        a
    };
    let mut changed = true;
    while changed {
        changed = false;
        for &v in post.iter().rev().skip(1) {
            let mut done = preds[v as usize]
                .iter()
                .copied()
                .filter(|&p| idom[p as usize] != UNREACHED);
            let Some(first) = done.next() else { continue };
            let new = done.fold(first, |d, p| intersect(&idom, p, d));
            if idom[v as usize] != new {
                idom[v as usize] = new;
                changed = true;
            }
        }
    }
    idom
}

/// The nodes the root reaches, in depth-first postorder (the root last).
fn postorder(succ: &[Vec<u32>]) -> Vec<u32> {
    let mut seen = vec![false; succ.len()];
    let mut post = Vec::with_capacity(succ.len());
    let mut stack: Vec<(u32, usize)> = vec![(0, 0)];
    seen[0] = true;
    while let Some(top) = stack.last_mut() {
        let (v, k) = *top;
        if let Some(&w) = succ[v as usize].get(k) {
            top.1 += 1;
            if !seen[w as usize] {
                seen[w as usize] = true;
                stack.push((w, 0));
            }
        } else {
            post.push(v);
            stack.pop();
        }
    }
    post
}

/// Each node's bytes plus those of every node it dominates; 0 for a
/// node the root does not reach.
pub(crate) fn subtree_bytes(succ: &[Vec<u32>], idom: &[u32], bytes: &[u64]) -> Vec<u64> {
    let mut sub = vec![0u64; succ.len()];
    // postorder puts every node ahead of its dominators
    for v in postorder(succ) {
        sub[v as usize] += bytes[v as usize];
        if v != 0 {
            sub[idom[v as usize] as usize] += sub[v as usize];
        }
    }
    sub
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `edges` over nodes `0..n`, node 0 the root.
    fn graph(n: usize, edges: &[(u32, u32)]) -> Vec<Vec<u32>> {
        let mut succ = vec![Vec::new(); n];
        for &(a, b) in edges {
            succ[a as usize].push(b);
        }
        succ
    }

    #[test]
    fn a_chain_dominates_down_the_chain() {
        let g = graph(4, &[(0, 1), (1, 2), (2, 3)]);
        let idom = dominators(&g);
        assert_eq!(idom, [0, 0, 1, 2]);
        assert_eq!(
            subtree_bytes(&g, &idom, &[0, 1, 10, 100]),
            [111, 111, 110, 100]
        );
    }

    #[test]
    fn a_diamond_joins_at_its_head() {
        let g = graph(5, &[(0, 1), (1, 2), (1, 3), (2, 4), (3, 4)]);
        let idom = dominators(&g);
        assert_eq!(idom, [0, 0, 1, 1, 1]);
        let sub = subtree_bytes(&g, &idom, &[0, 1, 2, 4, 8]);
        assert_eq!(sub, [15, 15, 2, 4, 8]);
    }

    /// Two roots reaching one node: neither entry owns it, the virtual
    /// root dominates it, and the three subtrees add up to the whole.
    #[test]
    fn two_roots_share_what_both_reach() {
        let g = graph(5, &[(0, 1), (0, 2), (1, 3), (2, 3), (3, 4)]);
        let idom = dominators(&g);
        assert_eq!(idom, [0, 0, 0, 0, 3]);
        let sub = subtree_bytes(&g, &idom, &[0, 1, 2, 4, 8]);
        assert_eq!(sub, [15, 1, 2, 12, 8]);
        assert_eq!(sub[1] + sub[2] + sub[3], 15);
    }

    #[test]
    fn a_self_loop_changes_nothing() {
        let g = graph(3, &[(0, 1), (1, 1), (1, 2), (2, 2), (2, 1)]);
        let idom = dominators(&g);
        assert_eq!(idom, [0, 0, 1]);
        assert_eq!(subtree_bytes(&g, &idom, &[0, 3, 5]), [8, 8, 5]);
    }

    /// A node only an unreached node points at is unreached too, and
    /// counts in no subtree.
    #[test]
    fn an_unreached_node_has_no_dominator() {
        let g = graph(4, &[(0, 1), (2, 3), (3, 1)]);
        let idom = dominators(&g);
        assert_eq!(idom, [0, 0, UNREACHED, UNREACHED]);
        assert_eq!(subtree_bytes(&g, &idom, &[0, 1, 2, 4]), [1, 1, 0, 0]);
    }
}
