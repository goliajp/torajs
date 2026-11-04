//! The ways out of the fast copy: a side exit into the slow part, and
//! the exits of the loop into the code after it.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId};

use super::{Install, Lanes, mk, val};
use crate::float_demote::cfg::{remap_term_operand, retarget_edge, successors};
use crate::float_demote::push_value;
use crate::slot_forward::rewrite_operands;

impl Install<'_> {
    /// The box the lanes stand for.
    fn rebox(&self, func: &mut Function, l: Lanes, out: &mut Vec<Inst>) -> ValueId {
        let bi = push_value(&mut func.values, Type::Any);
        out.push(mk(bi, InstKind::BoxInt32(val(l.i))));
        let bf = push_value(&mut func.values, Type::Any);
        out.push(mk(bf, InstKind::BoxF64(val(l.f))));
        let s = push_value(&mut func.values, Type::Any);
        out.push(mk(
            s,
            InstKind::Select(Type::Any, val(l.b), val(bi), val(bf)),
        ));
        s
    }

    /// A block on an edge into the slow part: the web cells the
    /// target reads are boxed back, every copied value it reads is
    /// written to its own id.
    /// `live`: the values live into `target`, in id order.
    pub(super) fn side_exit(
        &self,
        func: &mut Function,
        target: BlockId,
        live: &[ValueId],
    ) -> BlockId {
        let mut insts: Vec<Inst> = Vec::new();
        for &v in live {
            if let Some(l) = self.lanes.get(&v) {
                let boxed = self.rebox(func, *l, &mut insts);
                insts.push(mk(v, InstKind::Copy(Type::Any, val(boxed))));
            } else if let Some(fresh) = self.copy.values.get(&v) {
                let ty = func.values[v.0 as usize].ty;
                insts.push(mk(v, InstKind::Copy(ty, val(*fresh))));
            }
        }
        let id = func.add_block();
        func.blocks[id.0 as usize].insts = insts;
        func.blocks[id.0 as usize].term = Terminator::Br(target);
        id
    }

    /// Out cells for the loop cells read after the loop, stored on
    /// every edge leaving either copy for a reader; the readers read them.
    pub(super) fn write_out(&self, func: &mut Function) {
        let plan = self.plan;
        let out: Vec<(ValueId, ValueId)> = plan
            .out
            .iter()
            .map(|c| {
                let ty = func.values[c.0 as usize].ty;
                (*c, push_value(&mut func.values, ty))
            })
            .collect();
        let to_out: HashMap<ValueId, Operand> = out.iter().map(|(c, o)| (*c, val(*o))).collect();
        for b in &plan.readers {
            let block = &mut func.blocks[b.0 as usize];
            for inst in block.insts.iter_mut() {
                rewrite_operands(&mut inst.kind, &to_out);
            }
            let term = std::mem::replace(&mut block.term, Terminator::Unreachable);
            block.term = remap_term_operand(term, &to_out);
        }
        let mut inside: HashSet<BlockId> = self.region.clone();
        inside.extend(self.copy.blocks.values().copied());
        let reach = crate::cfg_edit::reaching(func, &plan.readers, &inside);
        let mut leaving: Vec<(BlockId, bool)> = plan.region.iter().map(|b| (*b, false)).collect();
        leaving.extend(plan.fast.iter().map(|b| (self.copy.blocks[b], true)));
        for (b, fast) in leaving {
            let targets: Vec<BlockId> = successors(&func.blocks[b.0 as usize].term)
                .filter(|t| !inside.contains(t) && reach.contains(t))
                .collect();
            for target in targets {
                let mut insts: Vec<Inst> = Vec::new();
                for (c, o) in &out {
                    let ty = func.values[c.0 as usize].ty;
                    let from = match (fast, self.lanes.get(c), self.copy.values.get(c)) {
                        (true, Some(l), _) => val(self.rebox(func, *l, &mut insts)),
                        (true, None, Some(fresh)) => val(*fresh),
                        _ => val(*c),
                    };
                    insts.push(mk(*o, InstKind::Copy(ty, from)));
                }
                let exit = func.add_block();
                func.blocks[exit.0 as usize].insts = insts;
                func.blocks[exit.0 as usize].term = Terminator::Br(target);
                retarget_edge(&mut func.blocks[b.0 as usize].term, target, exit);
            }
        }
    }
}
