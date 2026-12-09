//! The call holds of the functions the rewrite folded, renumbered by
//! its block map. This is the one place a hold meets a removed block.
//!
//! A piece is a guard `at` ending in `cond_br true, body.0, join` and
//! the blocks `body` and `join` the guard made; no throw check is
//! emitted while it is made, and the code a check emits runs in its
//! throw side until the check is done. So a piece lies wholly on the
//! throw side of one dropped check or wholly off every one; its body
//! blocks are never a check's block or clear side, so they stay one
//! run. Off, the piece is renumbered; on, it is a release on the throw
//! path of a dropped check, which never runs now, and leaves its hold.
//!
//! A piece partly removed, a retain removed, or a normal path's release
//! removed is an internal error.

use std::collections::{BTreeMap, HashMap};

use super::dump::Out;
use super::rewrite::BlockMap;
use crate::ssa::call_hold::{CallHold, HoldGuard};
use crate::ssa::{BlockId, FuncId, Module};

/// A piece after the rewrite: renumbered, or `None` once out of its
/// hold.
fn piece(g: &HoldGuard, to: &BlockMap, tally: &mut Tally, role: &'static str) -> Option<HoldGuard> {
    let at = to[g.at.0 as usize];
    let join = to[g.join.0 as usize];
    let body: Vec<Option<u32>> = (g.body.0..g.body.1).map(|b| to[b as usize]).collect();
    let start = body.first().copied().flatten();
    let run = start.is_some_and(|s| (body.iter().zip(s..)).all(|(b, n)| *b == Some(n)));
    let kept = match (at, join) {
        (Some(_), Some(_)) if run => true,
        (None, None) if body.iter().all(Option::is_none) => false,
        _ => panic!(
            "a hold piece the settling cut in part: {role} at {:?} body {:?} join {:?}",
            at, body, join
        ),
    };
    let key = (role, if kept { "kept" } else { "cut" });
    *tally.pieces.entry(key).or_default() += 1;
    let (at, join, start) = (at?, join?, start?);
    Some(HoldGuard {
        at: BlockId(at),
        body: (start, start + body.len() as u32),
        join: BlockId(join),
    })
}

#[derive(Default)]
struct Tally {
    pieces: BTreeMap<(&'static str, &'static str), u64>,
    holds: BTreeMap<&'static str, u64>,
}

pub(super) fn renumber(module: &mut Module, moved: &HashMap<FuncId, BlockMap>, out: &mut Out) {
    let mut tally = Tally::default();
    for (fid, holds) in module.call_holds.iter_mut() {
        let Some(to) = moved.get(fid) else { continue };
        holds
            .iter_mut()
            .for_each(|h| renumber_hold(h, to, &mut tally));
    }
    for ((role, state), n) in &tally.pieces {
        out.line("hold-piece", &[role, state, n]);
    }
    for (key, n) in &tally.holds {
        out.line("hold", &[key, n]);
    }
}

/// Renumbers `h`'s pieces.
fn renumber_hold(h: &mut CallHold, to: &BlockMap, tally: &mut Tally) {
    let take = piece(&h.take, to, tally, "take").expect("the settling removed a hold's retain");
    let mut at = Vec::with_capacity(h.drops.len());
    let mut drops = Vec::with_capacity(h.drops.len());
    for (i, d) in h.drops.iter().enumerate() {
        let end = h.ends.contains(&i);
        match piece(d, to, tally, if end { "end" } else { "drop" }) {
            Some(g) => {
                at.push(Some(drops.len()));
                drops.push(g);
            }
            None => {
                assert!(!end, "the settling removed a hold's normal path release");
                at.push(None);
            }
        }
    }
    let gone = at.contains(&None);
    let ends: Vec<usize> = h.ends.iter().filter_map(|e| at[*e]).collect();
    let kind = if gone {
        "kept-throw-drops-gone"
    } else {
        "kept"
    };
    *tally.holds.entry(kind).or_default() += 1;
    h.take = take;
    h.drops = drops;
    h.ends = ends;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa::Type;

    const X: Option<u32> = None;

    fn g(at: u32, body: (u32, u32), join: u32) -> HoldGuard {
        HoldGuard {
            at: BlockId(at),
            body,
            join: BlockId(join),
        }
    }

    fn map(to: &[Option<u32>]) -> BlockMap {
        to.to_vec()
    }

    /// take 0 -> [1] -> 2; normal release 2 -> [3] -> 4; throw-path
    /// release 5 -> [6] -> 7; a second normal release 8 -> [9] -> 10.
    fn hold() -> CallHold {
        CallHold {
            cell: Type::Str,
            take: g(0, (1, 2), 2),
            drops: vec![g(2, (3, 4), 4), g(5, (6, 7), 7), g(8, (9, 10), 10)],
            ends: vec![0, 2],
        }
    }

    fn run(h: &mut CallHold, to: &BlockMap) -> Tally {
        let mut t = Tally::default();
        renumber_hold(h, to, &mut t);
        t
    }

    fn s(n: u32) -> Option<u32> {
        Some(n)
    }

    #[test]
    fn a_throw_path_release_the_settling_cut_leaves_and_the_ends_follow() {
        let mut h = hold();
        let to = map(&[s(0), s(1), s(2), s(3), s(4), X, X, X, s(5), s(6), s(7)]);
        let t = run(&mut h, &to);
        assert_eq!(h.drops, vec![g(2, (3, 4), 4), g(5, (6, 7), 7)]);
        assert_eq!(h.ends, vec![0, 1]);
        assert_eq!(t.holds["kept-throw-drops-gone"], 1);
        assert_eq!(t.pieces[&("drop", "cut")], 1);
    }

    #[test]
    fn a_guard_merged_into_the_block_before_it_keeps_its_piece() {
        let mut h = CallHold {
            cell: Type::Str,
            take: g(2, (3, 4), 4),
            drops: vec![g(4, (5, 6), 6)],
            ends: vec![0],
        };
        // block 1 was a check's throw side, block 2 its clear side
        let to = map(&[s(0), X, s(0), s(1), s(2), s(3), s(4)]);
        let t = run(&mut h, &to);
        assert_eq!(h.take, g(0, (1, 2), 2));
        assert_eq!(h.drops, vec![g(2, (3, 4), 4)]);
        assert_eq!(t.holds["kept"], 1);
    }

    #[test]
    #[should_panic(expected = "cut in part")]
    fn a_cut_block_under_a_kept_guard_is_an_internal_error() {
        let mut h = hold();
        let to = map(&[
            s(0),
            X,
            s(1),
            s(2),
            s(3),
            s(4),
            s(5),
            s(6),
            s(7),
            s(8),
            s(9),
        ]);
        run(&mut h, &to);
    }

    #[test]
    #[should_panic(expected = "cut in part")]
    fn a_body_no_longer_one_run_is_an_internal_error() {
        let mut h = CallHold {
            cell: Type::Str,
            take: g(0, (1, 3), 3),
            drops: vec![g(3, (4, 5), 5)],
            ends: vec![0],
        };
        let to = map(&[s(0), s(1), s(1), s(2), s(3), s(4)]);
        run(&mut h, &to);
    }

    #[test]
    #[should_panic(expected = "removed a hold's normal path release")]
    fn a_normal_path_the_settling_cut_is_an_internal_error() {
        let mut h = hold();
        let to = map(&[s(0), s(1), s(2), s(3), s(4), s(5), s(6), s(7), X, X, X]);
        run(&mut h, &to);
    }

    #[test]
    #[should_panic(expected = "removed a hold's retain")]
    fn a_retain_the_settling_cut_is_an_internal_error() {
        let mut h = hold();
        let to = map(&[X, X, X, s(0), s(1), X, X, X, s(2), s(3), s(4)]);
        run(&mut h, &to);
    }
}
