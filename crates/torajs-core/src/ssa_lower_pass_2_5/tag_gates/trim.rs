//! The blocks settling left behind: the empty block of every test
//! that went, and the emptied expansion of every drop that went out of
//! line. Nothing enters them, but each pass after lowering would walk
//! them until one drops unreached blocks; they go here instead, in the
//! functions settling touched.

use crate::ssa::{Function, Module};

use super::super::call_holds::drop_blocks;
use super::outline::successors;

/// Remove the empty blocks nothing reaches from the entry in each of
/// the functions `emptied` names.
pub(in crate::ssa_lower_pass_2_5) fn trim(module: &mut Module, emptied: &[usize]) {
    let mut done = vec![false; module.funcs.len()];
    for &i in emptied {
        if !std::mem::replace(&mut done[i], true) {
            trim_fn(&mut module.funcs[i]);
        }
    }
}

fn trim_fn(f: &mut Function) {
    let n = f.blocks.len();
    let mut reached = vec![false; n];
    let mut work = vec![0];
    while let Some(b) = work.pop() {
        if !std::mem::replace(&mut reached[b], true) {
            work.extend(successors(&f.blocks[b].term).into_iter().flatten());
        }
    }
    let mut dead: Vec<bool> = (f.blocks.iter().zip(&reached))
        .map(|(blk, r)| !r && blk.insts.is_empty())
        .collect();
    // a block that stays may not branch into one that goes
    loop {
        let mut kept = false;
        for b in 0..n {
            if dead[b] {
                continue;
            }
            for s in successors(&f.blocks[b].term).into_iter().flatten() {
                kept |= std::mem::replace(&mut dead[s], false);
            }
        }
        if !kept {
            break;
        }
    }
    if dead.contains(&true) {
        drop_blocks(f, &dead);
    }
}
