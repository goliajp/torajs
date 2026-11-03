//! Installing a plan: the fast part is copied, its web cells become three
//! lanes each, and every way out of the copy boxes the lanes back.
//!
//! Lanes of a cell: `i` (I64) holds the value while `b` (Bool) says
//! the box would be an int32 — `i` means nothing otherwise — and `f`
//! (F64) always holds the value. A `box_int32` def writes `i`, `f`
//! and `b`; a `box_f64` def writes `f` and `b` and leaves `i` as it
//! was: with `b` false nothing reads `i` for its value. `any_to_f64`
//! of the cell reads `f`, `any_to_int32` reads `i` (the node is
//! defined only where `any_is_int32` held, so only under a true `b`),
//! `any_is_int32` reads `b`, `any_is_number` is true; a rebox selects
//! on `b`, and a copy into another cell carries `b` with `i`.
//!
//! The box a lane set stands for is `b ? box_int32 i : box_f64 f` —
//! the same encoding the slow loop would hold, bit for bit, since
//! every def recorded the int32 decision the box itself made.
//!
//! On the way in a seed block gives every lane its value from what
//! the entering blocks stored; a cell they stored an unknown `any`
//! into is tested there and the loop as it was takes anything that
//! is not a number. A side exit (an edge into the slow part) boxes
//! the cells the slow block reads and writes back every copied value
//! live there; an exit of the loop stores into the out cells the
//! readers after the loop were pointed at.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    BinOp, BlockId, FuncId, Function, IPred, Inst, InstKind, Operand, Terminator, Type, ValueId,
};

use super::live;
use super::web::{Defs, LaneDef, Plan, classify};
use crate::anynum::expand::is_number_node;
use crate::float_demote::cfg::{remap_term_operand, retarget_edge, term_operand_value};
use crate::float_demote::push_value;
use crate::int_entry::region::{FastCopy, cells_of, clone_blocks, entry_value};
use crate::rc_peephole::visit_value_operands;
use crate::slot_forward::rewrite_operands;

mod exits;
mod gain;
mod share;
mod tag_first;

#[derive(Clone, Copy)]
pub(super) struct Lanes {
    i: ValueId,
    f: ValueId,
    b: ValueId,
}

fn mk(result: ValueId, kind: InstKind) -> Inst {
    Inst {
        result: Some(result),
        kind,
        origin: None,
    }
}

fn val(v: ValueId) -> Operand {
    Operand::Value(v)
}

struct Install<'p> {
    plan: &'p Plan,
    web: HashSet<ValueId>,
    /// the cells that run on the lanes of the cell they are copied into
    shared: HashSet<ValueId>,
    region: HashSet<BlockId>,
    copy: FastCopy,
    lanes: HashMap<ValueId, Lanes>,
    /// the original single defs and the copy's, by id
    defs: HashMap<ValueId, InstKind>,
    /// the copy's id of a web cell → the cell
    fresh_web: HashMap<ValueId, ValueId>,
    /// the cells a block before the install, outside the loop, stores
    stored_outside: HashSet<ValueId>,
    /// the blocks before the install: every block from here on is one
    /// the install made
    outside: usize,
}

pub(super) fn apply(
    func: &mut Function,
    plan: &Plan,
    cells: &HashSet<ValueId>,
    mut defs: HashMap<ValueId, InstKind>,
    length_get: Option<FuncId>,
) {
    // a side exit writes back only lanes and the fast part's own values
    let own: Vec<ValueId> = plan
        .fast
        .iter()
        .flat_map(|b| func.blocks[b.0 as usize].insts.iter())
        .filter_map(|inst| inst.result)
        .collect();
    let live = live::live_in(func, &own);
    let outside = func.blocks.len();
    let region: HashSet<BlockId> = plan.region.iter().copied().collect();
    let stored_outside: HashSet<ValueId> = func
        .blocks
        .iter()
        .filter(|b| !region.contains(&b.id))
        .flat_map(|b| b.insts.iter())
        .filter_map(|i| i.result.filter(|r| cells.contains(r)))
        .collect();
    let web: HashSet<ValueId> = plan.web.iter().copied().collect();
    let shared = share::shared_lanes(func, plan, &web, &stored_outside, &live);
    let copy = clone_blocks(func, &plan.fast);
    let fresh_cells: HashSet<ValueId> = cells
        .iter()
        .filter_map(|c| copy.values.get(c).copied())
        .collect();
    for b in &plan.fast {
        for inst in &func.blocks[copy.blocks[b].0 as usize].insts {
            if let Some(r) = inst.result
                && !fresh_cells.contains(&r)
            {
                defs.insert(r, inst.kind.clone());
            }
        }
    }
    let mut lanes: HashMap<ValueId, Lanes> = plan
        .web
        .iter()
        .filter(|c| !shared.contains_key(c))
        .map(|c| {
            let l = Lanes {
                i: push_value(&mut func.values, Type::I64),
                f: push_value(&mut func.values, Type::F64),
                b: push_value(&mut func.values, Type::Bool),
            };
            (*c, l)
        })
        .collect();
    for (src, dst) in &shared {
        lanes.insert(*src, lanes[dst]);
    }
    let fresh_web = plan.web.iter().map(|c| (copy.values[c], *c)).collect();
    let ins = Install {
        plan,
        web,
        shared: shared.into_keys().collect(),
        region,
        copy,
        lanes,
        defs,
        fresh_web,
        stored_outside,
        outside,
    };
    let seed = ins.build_seed(func, cells);
    for bi in 0..outside {
        if !ins.region.contains(&BlockId(bi as u32)) {
            retarget_edge(&mut func.blocks[bi].term, plan.header, seed);
        }
    }
    ins.rewrite_fast(func, cells);
    ins.write_out(func);
    for (from, to) in &plan.cuts {
        let exit = ins.side_exit(func, *to, &live.of(*to));
        let fb = ins.copy.blocks[from];
        retarget_edge(&mut func.blocks[fb.0 as usize].term, *to, exit);
    }
    let fast: Vec<BlockId> = plan.fast.iter().map(|b| ins.copy.blocks[b]).collect();
    if gain::may_turn_double(func, &fast, length_get) {
        let flags: HashSet<ValueId> = ins.lanes.values().map(|l| l.b).collect();
        let header = ins.copy.blocks[&plan.header];
        tag_first::tag_first(func, &fast, header, &flags, outside);
    }
}

impl Install<'_> {
    /// The lane writes of one def.
    fn lane_defs(&self, func: &mut Function, l: Lanes, def: LaneDef, out: &mut Vec<Inst>) {
        let sitofp = |func: &mut Function, op: Operand, out: &mut Vec<Inst>| {
            let t = push_value(&mut func.values, Type::F64);
            out.push(mk(t, InstKind::SiToFp(op)));
            out.push(mk(l.f, InstKind::Copy(Type::F64, val(t))));
        };
        match def {
            LaneDef::Lanes(d) => {
                let s = self.lanes[&d];
                if s.i == l.i {
                    return;
                }
                out.push(mk(l.i, InstKind::Copy(Type::I64, val(s.i))));
                out.push(mk(l.f, InstKind::Copy(Type::F64, val(s.f))));
                out.push(mk(l.b, InstKind::Copy(Type::Bool, val(s.b))));
            }
            LaneDef::Int32(op) => {
                out.push(mk(l.i, InstKind::Copy(Type::I64, op)));
                sitofp(func, op, out);
                out.push(mk(
                    l.b,
                    InstKind::Copy(Type::Bool, Operand::ConstBool(true)),
                ));
            }
            LaneDef::Double(op) => {
                out.push(mk(l.f, InstKind::Copy(Type::F64, op)));
                out.push(mk(
                    l.b,
                    InstKind::Copy(Type::Bool, Operand::ConstBool(false)),
                ));
            }
            LaneDef::DoubleBits(op) => {
                let t = push_value(&mut func.values, Type::F64);
                out.push(mk(t, InstKind::BitCastI64ToF64(op)));
                out.push(mk(l.f, InstKind::Copy(Type::F64, val(t))));
                out.push(mk(
                    l.b,
                    InstKind::Copy(Type::Bool, Operand::ConstBool(false)),
                ));
            }
            LaneDef::IntMaybe(op) => {
                out.push(mk(l.i, InstKind::Copy(Type::I64, op)));
                sitofp(func, op, out);
                let hi = push_value(&mut func.values, Type::I64);
                out.push(mk(
                    hi,
                    InstKind::BinOp(BinOp::Shl, op, Operand::ConstI64(32)),
                ));
                let lo = push_value(&mut func.values, Type::I64);
                out.push(mk(
                    lo,
                    InstKind::BinOp(BinOp::AShr, val(hi), Operand::ConstI64(32)),
                ));
                let fits = push_value(&mut func.values, Type::Bool);
                out.push(mk(fits, InstKind::ICmp(IPred::Eq, val(lo), op)));
                out.push(mk(l.b, InstKind::Copy(Type::Bool, val(fits))));
            }
            LaneDef::Const { i, f, is_int } => {
                out.push(mk(l.i, InstKind::Copy(Type::I64, Operand::ConstI64(i))));
                out.push(mk(l.f, InstKind::Copy(Type::F64, Operand::ConstF64(f))));
                out.push(mk(
                    l.b,
                    InstKind::Copy(Type::Bool, Operand::ConstBool(is_int)),
                ));
            }
            LaneDef::Opaque => unreachable!("an opaque def never reaches the fast part"),
        }
    }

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

    /// The seed block every entering edge is pointed at: the copy's
    /// cells and the lanes take their entry values, a cell entered
    /// with an unknown `any` is tested, and the chain falls through
    /// into the copy's header.
    fn build_seed(&self, func: &mut Function, cells: &HashSet<ValueId>) -> BlockId {
        let seed = func.add_block();
        let mut insts: Vec<Inst> = Vec::new();
        let mut dynamic: Vec<(ValueId, Operand)> = Vec::new();
        let entry = |func: &Function, c: ValueId| {
            entry_value(func, &self.region, self.plan.header, c, cells).unwrap_or(Operand::Value(c))
        };
        for c in cells_of(func, &self.plan.fast, cells) {
            if self.web.contains(&c) || !self.stored_outside.contains(&c) {
                continue;
            }
            let ty = func.values[c.0 as usize].ty;
            let from = entry(func, c);
            insts.push(mk(self.copy.values[&c], InstKind::Copy(ty, from)));
        }
        let defs: Defs<'_> = self.defs.iter().map(|(v, k)| (*v, k)).collect();
        for &c in &self.plan.web {
            // a shared cell enters holding what its destination holds
            if self.shared.contains(&c) {
                continue;
            }
            let l = self.lanes[&c];
            // a cell only the loop stores holds nothing on the way in
            if !self.stored_outside.contains(&c) {
                let zero = LaneDef::Const {
                    i: 0,
                    f: 0.0,
                    is_int: false,
                };
                self.lane_defs(func, l, zero, &mut insts);
                continue;
            }
            let from = entry(func, c);
            match classify(func, &defs, &self.web, from) {
                LaneDef::Opaque | LaneDef::Lanes(_) => dynamic.push((c, from)),
                def => {
                    // a double def leaves the int lane alone; on the way in it
                    // still gets a def, so no path reads it before a write
                    if matches!(def, LaneDef::Double(_) | LaneDef::DoubleBits(_)) {
                        insts.push(mk(l.i, InstKind::Copy(Type::I64, Operand::ConstI64(0))));
                    }
                    self.lane_defs(func, l, def, &mut insts)
                }
            }
        }
        func.blocks[seed.0 as usize].insts = insts;
        let mut cur = seed;
        for (c, op) in dynamic {
            let l = self.lanes[&c];
            let is_num = push_value(&mut func.values, Type::Bool);
            func.blocks[cur.0 as usize]
                .insts
                .push(mk(is_num, InstKind::AnyIsNumber(op)));
            let pass = func.add_block();
            func.blocks[cur.0 as usize].term = Terminator::CondBr {
                cond: val(is_num),
                then_blk: pass,
                else_blk: self.plan.header,
            };
            let b = push_value(&mut func.values, Type::Bool);
            let i = push_value(&mut func.values, Type::I64);
            let f = push_value(&mut func.values, Type::F64);
            func.blocks[pass.0 as usize].insts = vec![
                mk(b, InstKind::AnyIsInt32(op)),
                mk(l.b, InstKind::Copy(Type::Bool, val(b))),
                mk(i, InstKind::AnyToInt32(op)),
                mk(l.i, InstKind::Copy(Type::I64, val(i))),
                mk(f, InstKind::AnyToF64(op, val(b))),
                mk(l.f, InstKind::Copy(Type::F64, val(f))),
            ];
            cur = pass;
        }
        func.blocks[cur.0 as usize].term = Terminator::Br(self.copy.blocks[&self.plan.header]);
        seed
    }

    /// The copy's web cells become lanes: every def writes them,
    /// every node reading one is answered from them.
    fn rewrite_fast(&self, func: &mut Function, cells: &HashSet<ValueId>) {
        let defs: Defs<'_> = self.defs.iter().map(|(v, k)| (*v, k)).collect();
        let no_web: HashSet<ValueId> = HashSet::default();
        let mut op_map: HashMap<ValueId, Operand> = HashMap::default();
        for b in &self.plan.fast {
            let fb = self.copy.blocks[b];
            let insts = std::mem::take(&mut func.blocks[fb.0 as usize].insts);
            let mut out: Vec<Inst> = Vec::with_capacity(insts.len());
            for inst in insts {
                let cell = |op: &Operand| match op {
                    Operand::Value(v) => self.fresh_web.get(v).copied(),
                    _ => None,
                };
                // the web cell the node reads, with its lanes
                let read = match &inst.kind {
                    InstKind::AnyIsInt32(v)
                    | InstKind::AnyIsNumber(v)
                    | InstKind::AnyToInt32(v)
                    | InstKind::AnyToF64(v, _)
                    | InstKind::RcIncAny(v)
                    | InstKind::RcDecAny(v) => cell(v).map(|c| self.lanes[&c]),
                    _ => None,
                };
                match (inst.result, &inst.kind, read) {
                    (Some(r), InstKind::Copy(Type::Any, src), _)
                        if self.fresh_web.contains_key(&r) =>
                    {
                        let def = match cell(src) {
                            Some(d) => LaneDef::Lanes(d),
                            None => classify(func, &defs, &no_web, *src),
                        };
                        let l = self.lanes[&self.fresh_web[&r]];
                        self.lane_defs(func, l, def, &mut out);
                    }
                    (Some(r), InstKind::AnyIsInt32(_), Some(l)) => {
                        op_map.insert(r, val(l.b));
                    }
                    (Some(r), InstKind::AnyIsNumber(_), Some(_)) => {
                        op_map.insert(r, Operand::ConstBool(true));
                    }
                    (Some(r), InstKind::AnyToInt32(_), Some(l)) => {
                        op_map.insert(r, val(l.i));
                    }
                    (Some(r), InstKind::AnyToF64(_, _), Some(l)) => {
                        op_map.insert(r, val(l.f));
                    }
                    (None, InstKind::RcIncAny(_) | InstKind::RcDecAny(_), Some(_)) => {}
                    _ => out.push(inst),
                }
            }
            func.blocks[fb.0 as usize].insts = out;
        }
        for b in &self.plan.fast {
            let block = &mut func.blocks[self.copy.blocks[b].0 as usize];
            for inst in &mut block.insts {
                rewrite_operands(&mut inst.kind, &op_map);
            }
            let term = std::mem::replace(&mut block.term, Terminator::Unreachable);
            block.term = match remap_term_operand(term, &op_map) {
                Terminator::CondBr {
                    cond: Operand::ConstBool(c),
                    then_blk,
                    else_blk,
                } => Terminator::Br(if c { then_blk } else { else_blk }),
                term => term,
            };
        }
        self.drop_dead_boxes(func, cells);
    }

    /// The boxes the lanes replaced have no reader left; a bit cast
    /// feeding one goes with it. Only a block the install made reads a
    /// value the copy defines.
    fn drop_dead_boxes(&self, func: &mut Function, cells: &HashSet<ValueId>) {
        loop {
            let mut used: HashSet<ValueId> = HashSet::default();
            for block in &func.blocks[self.outside..] {
                for inst in &block.insts {
                    visit_value_operands(&inst.kind, |v| {
                        used.insert(v);
                    });
                }
                if let Some(v) = term_operand_value(&block.term) {
                    used.insert(v);
                }
            }
            let mut dropped = false;
            for b in &self.plan.fast {
                let block = &mut func.blocks[self.copy.blocks[b].0 as usize];
                block.insts.retain(|inst| {
                    let dead = match (inst.result, &inst.kind) {
                        (Some(r), kind) if !used.contains(&r) && !cells.contains(&r) => {
                            is_number_node(kind)
                                || matches!(
                                    kind,
                                    InstKind::BoxAny(..)
                                        | InstKind::BitCastF64ToI64(_)
                                        | InstKind::SiToFp(_)
                                )
                        }
                        _ => false,
                    };
                    dropped |= dead;
                    !dead
                });
            }
            if !dropped {
                return;
            }
        }
    }
}
