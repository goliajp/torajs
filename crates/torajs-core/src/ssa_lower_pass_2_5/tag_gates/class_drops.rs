//! The tag tests of the classes' release fns (`__drop_<C>`) where the
//! slots of the tested sid hold any heap cell.
//!
//! Lowering builds those fns before any slot is read, each tag test
//! sending a cell of another layout to `__torajs_obj_drop_rc`, which
//! sizes it from its class tag's row. Where `any` crossed into the
//! sid's slots, the cell may be no struct at all: a dynamic object
//! keeps its property count where a struct keeps its class tag, so the
//! test can match the sid's own tag, and a miss reads a row past the
//! table or past the cell. Such a test is settled as the release fns
//! built per sid settle theirs (`outline::release_fn`): behind the
//! header's type tag, its miss leg releasing the cell by its header.
//! Run after every scan has read the module, so the proofs and censuses
//! read the fns as lowering left them.

use crate::ssa::{FuncId, InstKind, Module, Operand, Terminator};
use crate::ssa_lower::OBJ_CLASS_TAG_OFF;
use crate::ssa_lower_emit_drop_value::class_drop_fill::{DropHooks, Test};

use super::outline::Late;
use super::{Holds, harden};

/// Settle every tag test of `hooks` whose sid holds anything and whose
/// branch still reads the tag. Answers the fn and sid of each test
/// settled.
pub(in crate::ssa_lower_pass_2_5) fn harden_class_drops(
    module: &mut Module,
    hooks: &DropHooks,
    late: &Late,
) -> Vec<(FuncId, u32)> {
    let mut done = Vec::new();
    let open = hooks
        .hooks
        .iter()
        .filter(|h| h.test == Test::Tag && late.holds.get(h.sid as usize) == Some(&Holds::Any));
    for h in open {
        let f = &mut module.funcs[h.fid.0 as usize];
        let b = &f.blocks[h.blk.0 as usize];
        let branches = matches!(
            b.term,
            Terminator::CondBr {
                cond: Operand::Value(_),
                ..
            }
        );
        let reads_tag = matches!(
            b.insts.first().map(|i| &i.kind),
            Some(InstKind::Load(_, _, OBJ_CLASS_TAG_OFF))
        );
        // a branch still on a value whose block no longer starts with
        // the tag load means the hook names a renumbered block
        debug_assert!(!branches || reads_tag, "{}: tag test moved", f.name);
        if branches && reads_tag {
            harden(f, h.blk, late.frees.by_header);
            done.push((h.fid, h.sid));
        }
    }
    done
}

/// What `TORAJS_DROP_PROOF_STATS` prints of the tests settled: each
/// fn, the sid tested and its layout's field names.
pub(in crate::ssa_lower_pass_2_5) fn print(module: &Module, done: &[(FuncId, u32)]) {
    eprintln!(
        "[drop_proof] {} class release tests behind the type tag",
        done.len()
    );
    for &(fid, sid) in done {
        let fields: Vec<String> = (module.struct_layouts[sid as usize].iter())
            .map(|(k, _)| format!("{k:?}"))
            .collect();
        let name = &module.funcs[fid.0 as usize].name;
        eprintln!("[drop_proof]   {name}: sid {sid} {{{}}}", fields.join(", "));
    }
}
