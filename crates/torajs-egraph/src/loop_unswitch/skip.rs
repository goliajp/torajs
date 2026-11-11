//! Why a loop with a branch of either family is left alone.

use torajs_core::ssa::{BlockId, Function};

use super::defs::{Defs, escapes};
use super::{BODY_INST_BUDGET, LoopUnswitchStats};

#[derive(Clone, Copy)]
pub(super) enum Skip {
    Nested,
    Budget,
    Escaping,
}

pub(super) fn skip_reason(
    func: &Function,
    defs: &Defs,
    body: &[BlockId],
    in_region: &[bool],
    nested: bool,
    recv_only: bool,
) -> Option<Skip> {
    // a loop deciding only one callback's receiver bit already reads it
    // once per entry, and its step tests it: the one copy pays for
    // itself from the second step, whatever the nesting and the size
    if nested && !recv_only {
        Some(Skip::Nested)
    } else if !recv_only && size(func, body) > BODY_INST_BUDGET {
        Some(Skip::Budget)
    } else if escapes(func, defs, in_region) {
        Some(Skip::Escaping)
    } else {
        None
    }
}

pub(super) fn size(func: &Function, body: &[BlockId]) -> usize {
    body.iter()
        .map(|b| func.blocks[b.0 as usize].insts.len())
        .sum()
}

pub(super) fn count(stats: Option<&mut LoopUnswitchStats>, why: Skip) {
    if let Some(s) = stats {
        match why {
            Skip::Nested => s.skipped_nested += 1,
            Skip::Budget => s.skipped_budget += 1,
            Skip::Escaping => s.skipped_escaping += 1,
        }
    }
}
