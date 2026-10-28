//! Why a loop with a branch of either family is left alone.

use crate::id_hash::HashSet;

use torajs_core::ssa::{BlockId, Function, ValueId};

use super::{BODY_INST_BUDGET, LoopUnswitchStats};
use crate::int_entry::region::escapes;

#[derive(Clone, Copy)]
pub(super) enum Skip {
    Nested,
    Budget,
    Escaping,
}

pub(super) fn skip_reason(
    func: &Function,
    body: &[BlockId],
    region: &HashSet<BlockId>,
    cells: &HashSet<ValueId>,
    nested: bool,
) -> Option<Skip> {
    let size: usize = body
        .iter()
        .map(|b| func.blocks[b.0 as usize].insts.len())
        .sum();
    if nested {
        Some(Skip::Nested)
    } else if size > BODY_INST_BUDGET {
        Some(Skip::Budget)
    } else if escapes(func, region, cells) {
        Some(Skip::Escaping)
    } else {
        None
    }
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
