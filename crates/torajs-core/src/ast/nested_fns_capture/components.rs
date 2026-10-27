//! Which routed declarations [`super::route_list`] actually rewrites:
//! the routed set closed under reference edges, minus every connected
//! group that holds a declaration the rewrite cannot express.

use crate::ast::Stmt;

/// Close `routed` under reference edges, then unroute each connected
/// group of routed declarations that has a member `rewritable` refuses.
/// A group is all or nothing (its members name each other, so a
/// rewritten one would read a peer that is still a declaration), but
/// an unrelated group in the same list keeps its rewrite: one nested
/// function reading `arguments` no longer leaves a sibling that reads
/// `this` to the lift that gives it no receiver.
pub(super) fn settle(
    names: &[String],
    free: &[Vec<String>],
    rewritable: &[bool],
    routed: &mut [bool],
) {
    grow_to_components(names, free, routed);
    let n = names.len();
    let mut group: Vec<usize> = (0..n).collect();
    fn root(group: &mut [usize], mut a: usize) -> usize {
        while group[a] != a {
            group[a] = group[group[a]];
            a = group[a];
        }
        a
    }
    for a in 0..n {
        for b in 0..n {
            if a != b && routed[a] && routed[b] && edge(names, free, a, b) {
                let (ra, rb) = (root(&mut group, a), root(&mut group, b));
                group[ra] = rb;
            }
        }
    }
    let refused: Vec<usize> = (0..n)
        .filter(|k| routed[*k] && !rewritable[*k])
        .map(|k| root(&mut group, k))
        .collect();
    for (k, r) in routed.iter_mut().enumerate() {
        if *r && refused.contains(&root(&mut group, k)) {
            *r = false;
        }
    }
}

fn edge(names: &[String], free: &[Vec<String>], a: usize, b: usize) -> bool {
    free[a].iter().any(|n| *n == names[b]) || free[b].iter().any(|n| *n == names[a])
}

/// Pull every peer joined to a routed one by a reference edge, in either
/// direction, until the routed set is closed under the relation.
fn grow_to_components(names: &[String], free: &[Vec<String>], routed: &mut [bool]) {
    loop {
        let mut changed = false;
        for a in 0..names.len() {
            for b in 0..names.len() {
                if a == b || routed[a] == routed[b] {
                    continue;
                }
                if edge(names, free, a, b) {
                    routed[a] = true;
                    routed[b] = true;
                    changed = true;
                }
            }
        }
        if !changed {
            return;
        }
    }
}

/// An arrow has no type parameters, is never a generator, and does not
/// own `arguments`. A declaration wanting any of those keeps its
/// declaration form — today's answer beats a quietly different one.
pub(super) fn can_rewrite(s: &Stmt, free: &[String]) -> bool {
    let Stmt::FnDecl {
        type_params,
        is_generator,
        ..
    } = s
    else {
        unreachable!("site is a FnDecl");
    };
    !*is_generator && type_params.is_empty() && !free.iter().any(|n| n == "arguments")
}
