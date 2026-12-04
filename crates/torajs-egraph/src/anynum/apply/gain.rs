//! Whether a sum of the fast copy may hold a double from some trip on:
//! when an addend it unboxes may be one. A loop whose every unboxed
//! addend is an int32 box or a `length` read sums int32s, and its sum
//! turns double only past int32 range, rare enough that a shape kept for
//! the double case would almost never run.
//!
//! A `length` read counts as int32: the length of a string, an array and
//! a typed array is an integer (ECMA-262 §6.1.4, §10.4.2), the shapes a
//! loop sums lengths of. An integer, not an int32: an array's length
//! reaches 2^32 - 1 and a string's 2^53 - 1, and such a length is boxed
//! as a double. Another object's `length` may be any value. Either way
//! the answer bears on how the copy is laid out, never on what it
//! computes.
//!
//! The defs of an addend are found by reading the function once per
//! step of its copy chain, for the few values the chain reaches: no map
//! of every def in the function is built.

use crate::id_hash::HashSet;

use torajs_core::ssa::{
    BinOp, BlockId, FuncId, Function, InstKind, Operand, TAG_TYPE_NUMBER, Type, ValueId,
};

/// What one def of a value says about it.
enum Shape {
    Int,
    NotInt,
    /// int-shaped when every def of the value is
    Via(Want),
}

/// A value whose every def is to be read, and as what.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Want {
    /// an `any`: an int32 box
    Any(ValueId),
    /// I64 bits: `x | tag` with the int32 tag
    Bits(ValueId),
    /// I64: the int32 tag
    Tag(ValueId),
}

impl Want {
    fn value(self) -> ValueId {
        match self {
            Want::Any(v) | Want::Bits(v) | Want::Tag(v) => v,
        }
    }
}

/// Whether some addend the fast part `fast` unboxes may hold a double.
pub(super) fn may_turn_double(
    func: &Function,
    fast: &[BlockId],
    length_get: Option<FuncId>,
) -> bool {
    let mut want: Vec<Want> = (fast.iter())
        .flat_map(|b| func.blocks[b.0 as usize].insts.iter())
        .filter_map(|i| match i.kind {
            InstKind::AnyIsInt32(Operand::Value(v))
            | InstKind::AnyIsNumber(Operand::Value(v))
            | InstKind::AnyToF64(Operand::Value(v), _) => Some(Want::Any(v)),
            _ => None,
        })
        .collect();
    let mut seen: HashSet<Want> = HashSet::default();
    loop {
        let step: Vec<Want> = want.drain(..).filter(|w| seen.insert(*w)).collect();
        if step.is_empty() {
            return false;
        }
        let ids: HashSet<ValueId> = step.iter().map(|w| w.value()).collect();
        let mut defined: HashSet<ValueId> = HashSet::default();
        for inst in func.blocks.iter().flat_map(|b| b.insts.iter()) {
            let Some(r) = inst.result.filter(|r| ids.contains(r)) else {
                continue;
            };
            defined.insert(r);
            for w in step.iter().filter(|w| w.value() == r) {
                match shape(*w, &inst.kind, length_get) {
                    Shape::Int => {}
                    Shape::NotInt => return true,
                    Shape::Via(next) => want.push(next),
                }
            }
        }
        // a parameter: anything
        if defined.len() < ids.len() {
            return true;
        }
    }
}

fn shape(want: Want, kind: &InstKind, length_get: Option<FuncId>) -> Shape {
    let int = |b: bool| if b { Shape::Int } else { Shape::NotInt };
    match (want, kind) {
        (Want::Any(_), InstKind::Copy(Type::Any, Operand::Value(w))) => Shape::Via(Want::Any(*w)),
        (Want::Any(_), InstKind::BoxInt32(_)) => Shape::Int,
        (Want::Any(_), InstKind::Call(f, _)) => int(Some(f.fid()) == length_get),
        (Want::Any(_), InstKind::IntToPtr(Operand::ConstI64(bits))) => int(int_tag(*bits)),
        (Want::Any(_), InstKind::IntToPtr(Operand::Value(w))) => Shape::Via(Want::Bits(*w)),
        (Want::Bits(_), InstKind::BinOp(BinOp::Or, _, Operand::ConstI64(t))) => int(int_tag(*t)),
        (Want::Bits(_), InstKind::BinOp(BinOp::Or, _, Operand::Value(t))) => {
            Shape::Via(Want::Tag(*t))
        }
        (Want::Tag(_), InstKind::Copy(_, Operand::ConstI64(c))) => int(int_tag(*c)),
        _ => Shape::NotInt,
    }
}

fn int_tag(bits: i64) -> bool {
    bits as u64 >> 48 == TAG_TYPE_NUMBER >> 48
}
