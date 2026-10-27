//! A chain of selects on one value's equality to constants, each
//! picking a constant, becomes a lookup in a table held in a register
//! (LLVM SimplifyCFG `SwitchToLookupTable`, its bitmap form).
//!
//! ```text
//! %c1 = icmp eq %x, 40               %i = sub %x, 40
//! %s1 = select %c1, 5, 6             %in = icmp ult %i, 6
//! %c2 = icmp eq %x, 42               %sh = shl %i, 2
//! %s2 = select %c2, 4, %s1     →     %t = lshr 0x362465, %sh
//! %c3 = icmp eq %x, 45               %v = and %t, 15
//! %s3 = select %c3, 3, %s2           %s4 = select %in, %v, 6
//! %c4 = icmp eq %x, 43
//! %s4 = select %c4, 2, %s3
//! ```
//!
//! An `if / else if` chain assigning constants (`kind = PLUS` for `+`,
//! `MINUS` for `-`, …) reaches here as such a chain once select
//! formation has flattened it. Entry `i` of the table, `w` bits wide,
//! is the chain's answer for `x = lo + i`: the constant of the
//! outermost select testing that key, the default for a key no select
//! tests. Values are stored as they are, or less their minimum (added
//! back) when that needs fewer bits or a value is negative.
//! Keys outside `[lo, lo + span)` take the default through the final
//! select; the unsigned compare of the wrapped `x - lo` answers that
//! for every i64 `x`. The table must fit one register: `span * w <=
//! 64`, with `w` the power of two that holds the widest stored value.
//! A chain under four tests costs no more as compares and stays.
//!
//! `TORAJS_SELECT_TABLE_OFF=1` skips.

use torajs_core::ssa::{
    BinOp, Function, IPred, Inst, InstKind, Module, Operand, Type, ValueId, visit_value_operands,
};

use crate::float_demote::push_value;
use crate::id_hash::HashMap;

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SelectTableStats {
    /// Chains replaced by a register table.
    pub tables: u32,
    /// Selects those chains held.
    pub selects: u32,
}

/// The fewest tests a chain needs before the table is shorter.
const MIN_TESTS: usize = 4;

pub fn form_select_tables(module: &mut Module) -> SelectTableStats {
    let mut stats = SelectTableStats::default();
    for func in module.funcs.iter_mut() {
        if func.is_declaration() {
            continue;
        }
        let blocks: Vec<usize> = (0..func.blocks.len())
            .filter(|&b| may_hold_chain(&func.blocks[b].insts))
            .collect();
        if blocks.is_empty() {
            continue;
        }
        let uses = use_counts(func);
        for b in blocks {
            while let Some(chain) = find_chain(func, b, &uses) {
                stats.tables += 1;
                stats.selects += chain.links.len() as u32;
                rewrite(func, b, chain);
            }
        }
    }
    stats
}

/// The block holds at least [`MIN_TESTS`] integer selects that pick a
/// constant on the answer of an equality test against a constant made
/// in the same block: what a chain needs, checked in one pass before
/// any use counting.
fn may_hold_chain(insts: &[Inst]) -> bool {
    let mut tests: Vec<ValueId> = Vec::new();
    let mut links = 0;
    for inst in insts {
        match (&inst.kind, inst.result) {
            (InstKind::ICmp(IPred::Eq | IPred::Ne, l, r), Some(c))
                if matches!(l, Operand::ConstI64(_)) || matches!(r, Operand::ConstI64(_)) =>
            {
                tests.push(c)
            }
            (InstKind::Select(Type::I64, Operand::Value(c), t, e), _)
                if tests.contains(c)
                    && (matches!(t, Operand::ConstI64(_)) || matches!(e, Operand::ConstI64(_))) =>
            {
                links += 1;
                if links >= MIN_TESTS {
                    return true;
                }
            }
            _ => {}
        }
    }
    false
}

fn use_counts(func: &Function) -> HashMap<ValueId, u32> {
    let mut uses: HashMap<ValueId, u32> = HashMap::default();
    let mut bump = |v: ValueId| *uses.entry(v).or_insert(0) += 1;
    for block in &func.blocks {
        for inst in &block.insts {
            visit_value_operands(&inst.kind, &mut bump);
        }
        match &block.term {
            torajs_core::ssa::Terminator::Ret(Some(Operand::Value(v)))
            | torajs_core::ssa::Terminator::CondBr {
                cond: Operand::Value(v),
                ..
            } => bump(*v),
            _ => {}
        }
    }
    uses
}

struct Chain {
    /// The outermost select's index; the table replaces it.
    root: usize,
    x: ValueId,
    /// (key, value) from the outermost test inwards.
    links: Vec<(i64, i64)>,
    default: i64,
    /// Every other instruction of the chain: the inner selects and all
    /// the compares.
    dead: Vec<ValueId>,
}

/// One test of the chain: `select (x == k), v, next` or its `!=` twin.
fn link(insts: &[Inst], si: usize) -> Option<(ValueId, ValueId, i64, i64, Operand)> {
    let InstKind::Select(Type::I64, Operand::Value(c), t, e) = &insts[si].kind else {
        return None;
    };
    let cmp = insts[..si].iter().rev().find(|i| i.result == Some(*c))?;
    let InstKind::ICmp(pred, l, r) = &cmp.kind else {
        return None;
    };
    let (x, k) = match (l, r) {
        (Operand::Value(x), Operand::ConstI64(k)) | (Operand::ConstI64(k), Operand::Value(x)) => {
            (*x, *k)
        }
        _ => return None,
    };
    let (v, next) = match pred {
        IPred::Eq => (t, e),
        IPred::Ne => (e, t),
        _ => return None,
    };
    let Operand::ConstI64(v) = v else {
        return None;
    };
    Some((*c, x, k, *v, *next))
}

fn find_chain(func: &Function, b: usize, uses: &HashMap<ValueId, u32>) -> Option<Chain> {
    let insts = &func.blocks[b].insts;
    let once = |v: ValueId| uses.get(&v) == Some(&1);
    // inner selects are read once, by the next select out: a root is a
    // select whose result no later select of a chain reads
    for root in (0..insts.len()).rev() {
        let Some((c, x, k, v, mut next)) = link(insts, root) else {
            continue;
        };
        if func.value_type(x) != Type::I64 || !once(c) {
            continue;
        }
        let mut links = vec![(k, v)];
        let mut dead = vec![c];
        let mut at = root;
        let default = loop {
            match next {
                Operand::ConstI64(d) => break Some(d),
                Operand::Value(s) if once(s) => {
                    let Some(si) = insts[..at].iter().rposition(|i| i.result == Some(s)) else {
                        break None;
                    };
                    let Some((c2, x2, k2, v2, n2)) = link(insts, si) else {
                        break None;
                    };
                    if x2 != x || !once(c2) {
                        break None;
                    }
                    links.push((k2, v2));
                    dead.extend([s, c2]);
                    next = n2;
                    at = si;
                }
                _ => break None,
            }
        };
        let Some(default) = default else { continue };
        if links.len() < MIN_TESTS || !single_defs(func, &dead) {
            continue;
        }
        // the table reads `x` where the root stood: no redefinition of
        // it after the first compare
        let first = insts[..root]
            .iter()
            .position(|i| i.result.is_some_and(|r| dead.contains(&r)))?;
        if insts[first..root].iter().any(|i| i.result == Some(x)) {
            continue;
        }
        return Some(Chain {
            root,
            x,
            links,
            default,
            dead,
        })
        .filter(|chain| layout(chain).is_some());
    }
    None
}

/// Values the chain deletes must have no other definition.
fn single_defs(func: &Function, vals: &[ValueId]) -> bool {
    let mut defs = vec![0u32; vals.len()];
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        if let Some(r) = inst.result
            && let Some(p) = vals.iter().position(|v| *v == r)
        {
            defs[p] += 1;
        }
    }
    defs.iter().all(|&d| d == 1)
}

/// The table: (lo, span, entry width, bias, packed bits).
fn layout(chain: &Chain) -> Option<(i64, i64, u32, i64, u64)> {
    let lo = chain.links.iter().map(|l| l.0).min()?;
    let hi = chain.links.iter().map(|l| l.0).max()?;
    let span = hi as i128 - lo as i128 + 1;
    if span > 64 {
        return None;
    }
    let span = span as usize;
    let mut table = vec![chain.default; span];
    for &(k, v) in chain.links.iter().rev() {
        table[(k - lo) as usize] = v;
    }
    let (min, max) = (*table.iter().min()?, *table.iter().max()?);
    let width = |range: u128| (128 - range.leading_zeros()).max(1).next_power_of_two();
    // stored as they are when that is no wider: no add to undo a bias
    let w = width((max as i128 - min as i128) as u128);
    let bias = if min >= 0 && width(max as u128) == w {
        0
    } else {
        min
    };
    if w >= 64 || span as u32 * w > 64 {
        return None;
    }
    let mut packed = 0u64;
    for (i, v) in table.iter().enumerate() {
        packed |= ((*v as i128 - bias as i128) as u64) << (i as u32 * w);
    }
    Some((lo, span as i64, w, bias, packed))
}

fn rewrite(func: &mut Function, b: usize, chain: Chain) {
    let (lo, span, w, bias, packed) = layout(&chain).expect("checked by find_chain");
    let root = func.blocks[b].insts[chain.root].clone();
    let x = Operand::Value(chain.x);
    let mut out: Vec<Inst> = Vec::new();
    let mut emit = |func: &mut Function, ty: Type, kind: InstKind| {
        let r = push_value(&mut func.values, ty);
        out.push(Inst {
            result: Some(r),
            kind,
            origin: root.origin,
        });
        Operand::Value(r)
    };
    let idx = match lo {
        0 => x,
        lo if lo > 0 => emit(
            func,
            Type::I64,
            InstKind::BinOp(BinOp::Sub, x, Operand::ConstI64(lo)),
        ),
        lo => emit(
            func,
            Type::I64,
            InstKind::BinOp(BinOp::Add, x, Operand::ConstI64(lo.wrapping_neg())),
        ),
    };
    let inside = emit(
        func,
        Type::Bool,
        InstKind::ICmp(IPred::Ult, idx, Operand::ConstI64(span)),
    );
    let shift = match w.trailing_zeros() {
        0 => idx,
        s => emit(
            func,
            Type::I64,
            InstKind::BinOp(BinOp::Shl, idx, Operand::ConstI64(s as i64)),
        ),
    };
    let bits = emit(
        func,
        Type::I64,
        InstKind::BinOp(BinOp::LShr, Operand::ConstI64(packed as i64), shift),
    );
    let mut value = emit(
        func,
        Type::I64,
        InstKind::BinOp(BinOp::And, bits, Operand::ConstI64((1i64 << w) - 1)),
    );
    if bias > 0 {
        value = emit(
            func,
            Type::I64,
            InstKind::BinOp(BinOp::Add, value, Operand::ConstI64(bias)),
        );
    } else if bias < 0 {
        value = emit(
            func,
            Type::I64,
            InstKind::BinOp(BinOp::Sub, value, Operand::ConstI64(bias.wrapping_neg())),
        );
    }
    out.push(Inst {
        result: root.result,
        kind: InstKind::Select(Type::I64, inside, value, Operand::ConstI64(chain.default)),
        origin: root.origin,
    });
    let block = &mut func.blocks[b];
    block.insts.splice(chain.root..=chain.root, out);
    block
        .insts
        .retain(|i| i.result.is_none_or(|r| !chain.dead.contains(&r)));
}

#[cfg(test)]
mod tests;
