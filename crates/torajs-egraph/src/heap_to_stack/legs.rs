//! Which field-leg calls on a candidate the frame version may drop.
//!
//! A leg (`field_set_exotic` / `field_get_exotic`) is dead on a frame
//! cell only where it runs behind the header test of the guards that
//! emit it: `(hdr & K) != 0` with K among FROZEN / EXOTIC_FIELD, the
//! bits no SSA store raises and whose runtime writers take the cell as
//! an argument. The set leg is one of those writers: called on its own
//! — an object literal's or `Object.assign`'s any-lane [[Set]] of a
//! value its slot cannot spell — it parks the value in the field's
//! sidecar and raises EXOTIC_FIELD, so dropping it loses the value. A
//! leg the test does not dominate therefore keeps the cell on the heap.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{
    BinOp, BlockId, FuncId, Function, IPred, InstKind, Operand, Terminator, Type, ValueId,
};

use crate::phi_promote::cfg_preds;

/// `torajs_rc::FLAG_FROZEN` and `torajs_rc::FLAG_OBJ_EXOTIC_FIELD`,
/// the u16 header flags a leg's guard tests.
const FLAG_FROZEN: u16 = 1 << 4;
pub(super) const FLAG_OBJ_EXOTIC_FIELD: u16 = 1 << 15;

/// Those bits in the i32 word at `+4`, whose high half is the flags.
pub(super) const LEG_BITS: u32 = ((FLAG_FROZEN | FLAG_OBJ_EXOTIC_FIELD) as u32) << 16;

/// On entry to a block: the group's header holds one of `bits`, as
/// the test of the loaded header `word` found it.
#[derive(Clone, Copy)]
struct Fact {
    group: ValueId,
    word: ValueId,
    bits: u32,
}

/// The groups with a leg call no guard dominates.
pub(super) fn unguarded(
    func: &Function,
    legs: &HashSet<FuncId>,
    owner: &HashMap<ValueId, ValueId>,
) -> HashSet<ValueId> {
    let own = |op: &Operand| match op {
        Operand::Value(v) => owner.get(v).copied(),
        _ => None,
    };
    let mut out = HashSet::default();
    let mut facts = Facts::new(func, &own);
    for (bi, block) in func.blocks.iter().enumerate() {
        let mut fact = facts.at(bi);
        for inst in &block.insts {
            match &inst.kind {
                InstKind::Call(f, args) if legs.contains(f) => {
                    if let Some(g) = args.first().and_then(own)
                        && !fact.is_some_and(|ft| ft.group == g && ft.bits & LEG_BITS == ft.bits)
                    {
                        out.insert(g);
                    }
                }
                InstKind::Store(_, ptr, off) if *off < 8 && own(ptr).is_some() => fact = None,
                _ => {}
            }
        }
    }
    out
}

struct Facts<'a, F> {
    func: &'a Function,
    own: &'a F,
    index: HashMap<BlockId, usize>,
    preds: Vec<Vec<BlockId>>,
    defs: HashMap<ValueId, &'a InstKind>,
    memo: Vec<Option<Option<Fact>>>,
}

impl<'a, F: Fn(&Operand) -> Option<ValueId>> Facts<'a, F> {
    fn new(func: &'a Function, own: &'a F) -> Self {
        let index = func
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| (b.id, i))
            .collect();
        let defs = func
            .blocks
            .iter()
            .flat_map(|b| &b.insts)
            .filter_map(|i| Some((i.result?, &i.kind)))
            .collect();
        Self {
            func,
            own,
            index,
            preds: cfg_preds(func),
            defs,
            memo: vec![None; func.blocks.len()],
        }
    }

    /// The fact on entry to block `bi`: it has one predecessor, and
    /// the edge from it is a header test's taken edge, or keeps the
    /// predecessor's fact (narrowed by a test of the same word).
    fn at(&mut self, bi: usize) -> Option<Fact> {
        if let Some(known) = self.memo[bi] {
            return known;
        }
        // a cycle of single-predecessor blocks proves nothing
        self.memo[bi] = Some(None);
        let id = self.func.blocks[bi].id;
        let fact = match self.preds[id.0 as usize].as_slice() {
            [p] => {
                let pi = self.index[p];
                self.edge(pi, id)
            }
            _ => None,
        };
        self.memo[bi] = Some(fact);
        fact
    }

    fn edge(&mut self, pi: usize, to: BlockId) -> Option<Fact> {
        let pred = &self.func.blocks[pi];
        if let Terminator::CondBr {
            cond,
            then_blk,
            else_blk,
        } = &pred.term
            && then_blk != else_blk
        {
            let test = self
                .bit_test(cond)
                .and_then(|(src, k)| self.header_bits(src, k));
            if *then_blk == to
                && let Some((group, word, bits)) = test
            {
                return Some(Fact { group, word, bits });
            }
            let through = self.through(pi)?;
            return match test {
                Some((_, word, k)) if *else_blk == to && word == through.word => Some(Fact {
                    bits: through.bits & !k,
                    ..through
                }),
                _ => Some(through),
            };
        }
        self.through(pi)
    }

    /// The predecessor's fact, unless one of its stores may rewrite
    /// the header.
    fn through(&mut self, pi: usize) -> Option<Fact> {
        let fact = self.at(pi)?;
        let own = self.own;
        let stores = self.func.blocks[pi].insts.iter().any(
            |i| matches!(&i.kind, InstKind::Store(_, ptr, off) if *off < 8 && own(ptr).is_some()),
        );
        (!stores).then_some(fact)
    }

    /// `(src & K) != 0` → `(src, K)`.
    fn bit_test(&self, cond: &Operand) -> Option<(ValueId, u32)> {
        let Operand::Value(c) = cond else { return None };
        let InstKind::ICmp(IPred::Ne, Operand::Value(m), Operand::ConstI32(0)) =
            self.defs.get(c)?
        else {
            return None;
        };
        match self.defs.get(m)? {
            InstKind::BinOp(BinOp::And, Operand::Value(src), Operand::ConstI32(k))
            | InstKind::BinOp(BinOp::And, Operand::ConstI32(k), Operand::Value(src)) => {
                Some((*src, *k as u32))
            }
            _ => None,
        }
    }

    /// `src & k` as bits of a group's header word: `src` is the word
    /// `load i32 %cell +4` itself or that word masked by a constant.
    /// The group, the word, and the bits `k` keeps of it.
    fn header_bits(&self, src: ValueId, k: u32) -> Option<(ValueId, ValueId, u32)> {
        let at_header = |v: &ValueId| match self.defs.get(v)? {
            InstKind::Load(Type::I32, ptr, 4) => (self.own)(ptr),
            _ => None,
        };
        if let Some(g) = at_header(&src) {
            return Some((g, src, k));
        }
        match self.defs.get(&src)? {
            InstKind::BinOp(BinOp::And, Operand::Value(w), Operand::ConstI32(m))
            | InstKind::BinOp(BinOp::And, Operand::ConstI32(m), Operand::Value(w)) => {
                at_header(w).map(|g| (g, *w, k & *m as u32))
            }
            _ => None,
        }
    }
}
