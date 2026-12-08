//! What `cell_size` decided over the whole module, printed with the
//! throw settling's dump (`TORAJS_THROW_SETTLE_DUMP=1`) as
//! `THROW-SETTLE cs <round> <what> <count> <hash>`, so the builds of one
//! source with and without the settling can be compared.

use std::hash::{DefaultHasher, Hash, Hasher};

use crate::ssa::throw_ledger;

use super::tag_gates::outline::Late;

fn line(what: &str, n: usize, h: impl Hash) {
    let mut s = DefaultHasher::new();
    h.hash(&mut s);
    let round = throw_ledger::round();
    eprintln!(
        "THROW-SETTLE\tcs\t{round}\t{what}\t{n}\t{:016x}",
        s.finish()
    );
}

pub(super) fn print(late: &Late, disagree: usize) {
    if !throw_ledger::dumping() {
        return;
    }
    let open: Vec<usize> = (late.open.iter().enumerate())
        .filter_map(|(s, o)| o.then_some(s))
        .collect();
    line("open", open.len(), &open);
    let holds: Vec<String> = late.holds.iter().map(|h| format!("{h:?}")).collect();
    line("gate-holds", holds.len(), &holds);
    let mut unsettled: Vec<usize> = late.unsettled.iter().copied().collect();
    unsettled.sort_unstable();
    line("unsettled", unsettled.len(), &unsettled);
    let seals: Option<Vec<(u32, bool, bool, bool)>> = late.seals.as_ref().map(|m| {
        let mut v: Vec<_> = (m.iter())
            .map(|(s, x)| (*s, x.sealed, x.closed, x.unwidened))
            .collect();
        v.sort_unstable();
        v
    });
    line("seals", seals.as_ref().map_or(0, Vec::len), &seals);
    line("disagree", disagree, disagree);
}

/// One function's call holds as `call_holds` judged them.
pub(super) fn holds(f: &str, kept: usize, total: usize) {
    if throw_ledger::dumping() {
        let round = throw_ledger::round();
        eprintln!("THROW-SETTLE\tcs-hold\t{round}\t{f}\t{kept}\t{total}");
    }
}
