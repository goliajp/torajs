//! What an install reads of the function it is about to change.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{BlockId, Function, InstKind, Operand, Type, ValueId};

use super::web::{Defs, Plan};
use crate::int_entry::region::entry_value;

/// The single defs `classify` reads while `plan` is installed: those of
/// the values the web cells enter with and of the sources the fast part
/// copies into them, and of the bits a `box_any 3` among them boxes.
/// Taken while `defs` still borrows the function, so the install
/// clones these and not every def of the function.
pub(super) fn plan_defs(
    func: &Function,
    plan: &Plan,
    defs: &Defs<'_>,
    cells: &HashSet<ValueId>,
) -> HashMap<ValueId, InstKind> {
    let region: HashSet<BlockId> = plan.region.iter().copied().collect();
    let web: HashSet<ValueId> = plan.web.iter().copied().collect();
    let mut want: Vec<ValueId> = Vec::new();
    for &c in &plan.web {
        if let Some(Operand::Value(v)) = entry_value(func, &region, plan.header, c, cells) {
            want.push(v);
        }
    }
    for b in &plan.fast {
        for inst in &func.blocks[b.0 as usize].insts {
            if let (Some(r), InstKind::Copy(Type::Any, Operand::Value(v))) =
                (inst.result, &inst.kind)
                && web.contains(&r)
            {
                want.push(*v);
            }
        }
    }
    let mut out: HashMap<ValueId, InstKind> = HashMap::default();
    for v in want {
        let Some(kind) = defs.get(&v) else {
            continue;
        };
        if let InstKind::BoxAny(3, Operand::Value(w)) = kind
            && let Some(inner) = defs.get(w)
        {
            out.insert(*w, (*inner).clone());
        }
        out.insert(v, (*kind).clone());
    }
    out
}
