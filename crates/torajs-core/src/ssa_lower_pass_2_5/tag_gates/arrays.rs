//! The release kernel of an array of leaf cells (`leaf_arr`), where
//! its element sid kept the tag test.

use crate::ssa::{InstKind, Module, Operand};

use super::outline::Frees;

pub(super) const ARR_DROP_HEAP: &str = "__torajs_arr_drop_heap";

/// Hand each array of leaf cells whose element sid `foreign` answers
/// for, in the functions `only` admits, to the runtime's element walk.
/// It reads the slots as the kernel did, one cell pointer each (an
/// array holding its elements in place never leaves lowering as the
/// kernel's).
pub(in crate::ssa_lower_pass_2_5) fn settle_arrays(
    module: &mut Module,
    frees: &Frees,
    foreign: impl Fn(u32) -> bool,
    only: impl Fn(usize) -> bool,
) {
    for (i, f) in module.funcs.iter_mut().enumerate() {
        if !only(i) {
            continue;
        }
        for inst in f.blocks.iter_mut().flat_map(|b| &mut b.insts) {
            if let InstKind::Call(fid, args) = &mut inst.kind
                && fid.fid() == frees.leaf
                && let [_, _, Operand::ConstI64(sid)] = args.as_slice()
                && foreign(*sid as u32)
            {
                *fid = frees.arr_heap.into();
                args.truncate(1);
            }
        }
    }
}
