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
    BinOp, BlockId, FuncId, Function, IPred, Inst, InstKind, Operand, Terminator, Type, ValueId,
};

use crate::phi_promote::cfg_preds;

/// `torajs_rc::FLAG_FROZEN` and `torajs_rc::FLAG_OBJ_EXOTIC_FIELD`,
/// the u16 header flags a leg's guard tests.
const FLAG_FROZEN: u16 = 1 << 4;
pub(super) const FLAG_OBJ_EXOTIC_FIELD: u16 = 1 << 15;

/// Those bits in the i32 word at `+4`, whose high half is the flags.
pub(super) const LEG_BITS: u32 = ((FLAG_FROZEN | FLAG_OBJ_EXOTIC_FIELD) as u32) << 16;

/// On entry to a block: the group's header holds one of `bits`, as
/// the test of the loaded header `word` (masked to `masked`) found it.
#[derive(Clone, Copy)]
struct Fact {
    group: ValueId,
    word: ValueId,
    masked: ValueId,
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
    let mut facts = None;
    for (bi, block) in func.blocks.iter().enumerate() {
        // the fact on entry, once a leg in this block asks for it
        let mut fact = None;
        for inst in &block.insts {
            match &inst.kind {
                InstKind::Call(f, args) if legs.contains(f) => {
                    let Some(g) = args.first().and_then(own) else {
                        continue;
                    };
                    let ft = *fact.get_or_insert_with(|| {
                        facts.get_or_insert_with(|| Facts::new(func, &own)).at(bi)
                    });
                    if !ft.is_some_and(|ft: Fact| ft.group == g && ft.bits & LEG_BITS == ft.bits) {
                        out.insert(g);
                    }
                }
                InstKind::Store(_, ptr, off) if *off < 8 && own(ptr).is_some() => fact = Some(None),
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
        Self {
            func,
            own,
            index,
            preds: cfg_preds(func),
            memo: vec![None; func.blocks.len()],
        }
    }

    /// The fact on entry to block `bi`: it has one predecessor, and
    /// the edge from it is a header test's taken edge, or keeps the
    /// predecessor's fact (narrowed by a test of the same word).
    ///
    /// The chain of single predecessors is walked back first and its
    /// facts settled from the far end, so a long straight run of
    /// blocks (one per throwing call) costs no stack depth.
    fn at(&mut self, bi: usize) -> Option<Fact> {
        let mut chain = Vec::new();
        let mut cur = bi;
        // a cycle of single-predecessor blocks proves nothing: each
        // block on the walk reads as factless until it is settled
        while self.memo[cur].is_none() {
            self.memo[cur] = Some(None);
            chain.push(cur);
            match self.preds[self.func.blocks[cur].id.0 as usize].as_slice() {
                [p] => cur = self.index[p],
                _ => break,
            }
        }
        for &b in chain.iter().rev() {
            let id = self.func.blocks[b].id;
            let fact = match self.preds[id.0 as usize].as_slice() {
                [p] => {
                    let pi = self.index[p];
                    self.edge(pi, id)
                }
                _ => None,
            };
            self.memo[b] = Some(fact);
        }
        self.memo[bi].flatten()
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
            let test = bit_test(&pred.insts, cond);
            if *then_blk == to
                && let Some((masked, src, k)) = test
                && let Some((group, word, bits)) = self.header_bits(&pred.insts, src, k)
            {
                return Some(Fact {
                    group,
                    word,
                    masked,
                    bits,
                });
            }
            let through = self.through(pi)?;
            return match test {
                // every bit of `k` the word holds is clear on this edge
                Some((_, src, k))
                    if *else_blk == to && (src == through.word || src == through.masked) =>
                {
                    Some(Fact {
                        bits: through.bits & !k,
                        ..through
                    })
                }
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

    /// `src & k` as bits of a group's header word, `src` defined in
    /// `insts`: the word `load i32 %cell +4` itself, or that word
    /// masked by a constant. The group, the word, and the bits `k`
    /// keeps of it.
    fn header_bits(&self, insts: &[Inst], src: ValueId, k: u32) -> Option<(ValueId, ValueId, u32)> {
        let at_header = |v: ValueId| match def(insts, v)? {
            InstKind::Load(Type::I32, ptr, 4) => (self.own)(ptr),
            _ => None,
        };
        if let Some(g) = at_header(src) {
            return Some((g, src, k));
        }
        let (w, m) = and_const(def(insts, src)?)?;
        at_header(w).map(|g| (g, w, k & m))
    }
}

/// `(src & k) != 0` with both instructions in `insts` → the masked
/// value, `src`, and `k`.
fn bit_test(insts: &[Inst], cond: &Operand) -> Option<(ValueId, ValueId, u32)> {
    let Operand::Value(c) = cond else { return None };
    let InstKind::ICmp(IPred::Ne, Operand::Value(m), Operand::ConstI32(0)) = def(insts, *c)? else {
        return None;
    };
    let (src, k) = and_const(def(insts, *m)?)?;
    Some((*m, src, k))
}

/// `v & k` → `(v, k)`.
fn and_const(kind: &InstKind) -> Option<(ValueId, u32)> {
    match kind {
        InstKind::BinOp(BinOp::And, Operand::Value(v), Operand::ConstI32(k))
        | InstKind::BinOp(BinOp::And, Operand::ConstI32(k), Operand::Value(v)) => {
            Some((*v, *k as u32))
        }
        _ => None,
    }
}

/// The instruction of `insts` that defines `v`.
fn def(insts: &[Inst], v: ValueId) -> Option<&InstKind> {
    insts.iter().find(|i| i.result == Some(v)).map(|i| &i.kind)
}
