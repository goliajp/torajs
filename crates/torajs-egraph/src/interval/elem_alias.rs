//! Which instructions make a second name for a tracked array or for its
//! data pointer. Split from `elem.rs` at the file-size line.

use crate::id_hash::HashMap;

use torajs_core::ssa::{ANY_SLOT_TAG_HEAP, BinOp, InstKind, Operand, ValueId};

use super::elem::{name_of, val};
use super::elem_defs::Defs;
use super::elem_kernels::*;

pub(super) enum AliasKind {
    /// Same thing as the source operand.
    Same,
    /// The data pointer of the source array.
    DataPtr,
    /// A data pointer moved forward within its own buffer (the fill
    /// loop's slot[0] address). Only a data pointer qualifies, and only
    /// by a non-negative constant or a whole number of slots (`x << 3`):
    /// a write through the result must still land among the slots.
    Advanced,
}

pub(super) fn alias_source(
    kind: &InstKind,
    names: &[String],
    defs: &Defs,
) -> Option<(ValueId, AliasKind)> {
    let whole_slots = |off: &Operand| match off {
        Operand::ConstI64(k) => *k >= 0,
        Operand::Value(o) => matches!(
            defs.get(*o),
            [InstKind::BinOp(BinOp::Shl, _, Operand::ConstI64(3))]
        ),
        _ => false,
    };
    match kind {
        // a heap pointer's NaN-box is the pointer itself
        InstKind::Copy(_, op)
        | InstKind::Identity(op)
        | InstKind::BoxAny(ANY_SLOT_TAG_HEAP, op) => val(op).map(|v| (v, AliasKind::Same)),
        InstKind::Load(_, op, ARR_DATA_PTR_OFF) => val(op).map(|v| (v, AliasKind::DataPtr)),
        InstKind::BinOp(BinOp::Add, op, off) if whole_slots(off) => {
            val(op).map(|v| (v, AliasKind::Advanced))
        }
        InstKind::Call(f, args) => {
            let n = name_of(names, (*f).fid());
            if IDENTITY_CALLS.contains(&n)
                || IDENTITY_PUSH_CALLS.contains(&n)
                || IDENTITY_PUSH_PAIR_CALLS.contains(&n)
            {
                args.first().and_then(val).map(|v| (v, AliasKind::Same))
            } else {
                None
            }
        }
        _ => None,
    }
}

/// Optimistic membership: which values are aliases of a root, and
/// which are data pointers loaded out of one. Both are confirmed by
/// `elem::scan_inst`, which kills a class whose alias-producing use did
/// not land back in the same class.
pub(super) fn classify_values(
    defs: &Defs,
    roots: &[ValueId],
    names: &[String],
    seed_base: &[(ValueId, ValueId)],
) -> (HashMap<ValueId, ValueId>, HashMap<ValueId, ValueId>) {
    let mut class: HashMap<ValueId, ValueId> = roots.iter().map(|r| (*r, *r)).collect();
    let mut base: HashMap<ValueId, ValueId> = seed_base.iter().copied().collect();
    // each value whose every def names a source, with its sources as a
    // range of `srcs`, in ascending value id; a value with a def that
    // names no source never joins a class
    let mut srcs: Vec<(ValueId, AliasKind)> = Vec::new();
    let mut sourced: Vec<(ValueId, u32, u32)> = Vec::new();
    for (v, ds) in defs.iter() {
        let from = srcs.len();
        for d in ds {
            match alias_source(d, names, defs) {
                Some(s) => srcs.push(s),
                None => {
                    srcs.truncate(from);
                    break;
                }
            }
        }
        if srcs.len() > from {
            sourced.push((v, from as u32, srcs.len() as u32));
        }
    }
    // A value can join only once a source has: each value newly in a
    // class wakes the values it is a source of. Joining is monotone and
    // depends only on the sources' memberships, so the order of the
    // wake-ups does not change where it ends.
    let users = Users::build(&sourced, &srcs);
    let mut work: Vec<u32> = (roots.iter())
        .chain(seed_base.iter().map(|(v, _)| v))
        .flat_map(|v| users.of(*v))
        .copied()
        .collect();
    while let Some(i) = work.pop() {
        let (v, from, to) = &sourced[i as usize];
        if class.contains_key(v) || base.contains_key(v) {
            continue;
        }
        // Every definition has to name the same class in the same
        // role, or the value may also hold an array this analysis
        // never saw.
        let mut agreed: Option<(ValueId, bool)> = None;
        let mut ok = true;
        for (src, kind) in &srcs[*from as usize..*to as usize] {
            let seen = match kind {
                // A copy of a data pointer stays a data pointer;
                // a copy of the array stays the array.
                AliasKind::Same => class
                    .get(src)
                    .map(|r| (*r, false))
                    .or_else(|| base.get(src).map(|r| (*r, true))),
                AliasKind::DataPtr => class.get(src).map(|r| (*r, true)),
                AliasKind::Advanced => base.get(src).map(|r| (*r, true)),
            };
            match (seen, agreed) {
                (Some(x), None) => agreed = Some(x),
                (Some(x), Some(y)) if x == y => {}
                _ => ok = false,
            }
            if !ok {
                break;
            }
        }
        let Some((rep, is_base)) = agreed.filter(|_| ok) else {
            continue;
        };
        if is_base { &mut base } else { &mut class }.insert(*v, rep);
        work.extend(users.of(*v));
    }
    (class, base)
}

/// Per value, the indexes of the `sourced` entries naming it as a
/// source, as one table indexed by value id.
struct Users {
    /// `start[v]..start[v + 1]` is the slice of `at` for value `v`
    start: Vec<u32>,
    at: Vec<u32>,
}

impl Users {
    fn build(sourced: &[(ValueId, u32, u32)], all: &[(ValueId, AliasKind)]) -> Self {
        let srcs = || {
            sourced.iter().enumerate().flat_map(|(i, (_, from, to))| {
                all[*from as usize..*to as usize]
                    .iter()
                    .map(move |(src, _)| (src.0 as usize, i as u32))
            })
        };
        let n = srcs().map(|(s, _)| s + 1).max().unwrap_or(0);
        let mut start = vec![0u32; n + 1];
        for (s, _) in srcs() {
            start[s + 1] += 1;
        }
        for i in 0..n {
            start[i + 1] += start[i];
        }
        let mut next = start.clone();
        let mut at = vec![0u32; start[n] as usize];
        for (s, i) in srcs() {
            at[next[s] as usize] = i;
            next[s] += 1;
        }
        Users { start, at }
    }

    fn of(&self, v: ValueId) -> &[u32] {
        let i = v.0 as usize;
        match (self.start.get(i), self.start.get(i + 1)) {
            (Some(&a), Some(&b)) => &self.at[a as usize..b as usize],
            _ => &[],
        }
    }
}
