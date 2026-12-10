//! Whether a sibling call would release a frame an address in it has
//! left through (compile/sibcall.rs).
//!
//! An address in the frame escapes when it is used other than to load
//! or store through it: passed to a call (an argv buffer, a receiver's
//! variable slot), stored as a value, returned or branched on. Once the
//! epilogue releases the frame, whoever got it would hold a dangling
//! pointer. In a function that makes a strict tail call through
//! `__torajs_tail_argv` (torajs-core `ssa_lower_tail_call`), only an
//! escape on a path to the call counts: one in a block the call's block
//! cannot be reached from never happened when the call runs, and a
//! `return c ? f(x) : g(y)` puts an ordinary call's argv buffer in the
//! arm the tail call is not in. Elsewhere any escape refuses the call.

use torajs_core::ssa::id_hash::{HashMap, HashSet};
use torajs_core::ssa::{
    Block, BlockId, Function, GlobalTarget, InstKind, Operand, RuntimeStatic, Terminator,
    visit_value_operands,
};

/// Whether an address in `func`'s frame escapes before the call in
/// `site` (module doc).
pub(super) fn frame_escapes_before(func: &Function, site: BlockId) -> bool {
    let mut slots = HashSet::default();
    let mut tail = false;
    for i in func.blocks.iter().flat_map(|b| b.insts.iter()) {
        match &i.kind {
            InstKind::Alloca(_) | InstKind::AllocaBytes(_) => slots.extend(i.result),
            InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::TailArgv)) => tail = true,
            _ => {}
        }
    }
    if slots.is_empty() {
        return false;
    }
    let escaping: Vec<BlockId> = (func.blocks.iter())
        .filter(|b| escapes_in(b, &slots))
        .map(|b| b.id)
        .collect();
    !escaping.is_empty() && {
        if !tail {
            return true;
        }
        let reach = reaching(func, site);
        escaping.iter().any(|b| reach.contains(&b.0))
    }
}

fn escapes_in(b: &Block, slots: &HashSet<torajs_core::ssa::ValueId>) -> bool {
    let is_slot = |op: &Operand| matches!(op, Operand::Value(v) if slots.contains(v));
    let mut escaped = false;
    for i in &b.insts {
        match &i.kind {
            InstKind::Load(_, _, _) => {}
            InstKind::Store(val, _, _) => escaped |= is_slot(val),
            k => visit_value_operands(k, |v| escaped |= slots.contains(&v)),
        }
    }
    escaped
        || match &b.term {
            Terminator::Ret(Some(op)) | Terminator::CondBr { cond: op, .. } => is_slot(op),
            _ => false,
        }
}

/// The blocks `site` can be reached from, by id.
fn reaching(func: &Function, site: BlockId) -> HashSet<u32> {
    let mut preds: HashMap<u32, Vec<u32>> = HashMap::default();
    for b in &func.blocks {
        let mut edge = |t: BlockId| preds.entry(t.0).or_default().push(b.id.0);
        match b.term {
            Terminator::Br(t) => edge(t),
            Terminator::CondBr {
                then_blk, else_blk, ..
            } => {
                edge(then_blk);
                edge(else_blk);
            }
            Terminator::Ret(_) | Terminator::Unreachable => {}
        }
    }
    let mut seen = HashSet::default();
    let mut work = vec![site.0];
    while let Some(b) = work.pop() {
        if seen.insert(b) {
            work.extend(preds.get(&b).into_iter().flatten().copied());
        }
    }
    seen
}
