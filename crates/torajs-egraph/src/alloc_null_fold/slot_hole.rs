//! The element reads of a `new Array(n)` array go to the slot-hole arm
//! without the dense test.
//!
//! The inline `any[]` read (`arr_get_any_inline`) tests the masked
//! flags once for a dense cell, whose slots need no test, and on the
//! other arm once more without the slot-hole bit, for a cell whose
//! slots may hold the hole word `0`:
//!
//! ```text
//! b:  %w = load i64 %a ; %f = and %w, M ; %d = icmp eq %f, C
//!     cond_br %d, E, H          ; E: load_dyn any ... (no slot test)
//! H:  %r = and %f, !HOLEY ; %h = icmp eq %r, C
//!     cond_br %h, ...           ; the slot read, tested for the hole
//! ```
//!
//! The arm `H` answers whatever `E` answers: a cell the dense test
//! takes passes the second test too, and its slots never hold `0`, so
//! the slot test lets every read through. Taking `H` without the dense
//! test is therefore always right; it is the faster choice for an array
//! born with slot holes, which keeps the bit once filled, and every
//! iteration then pays one flags test and no jump out of line. So for a
//! fresh array of a `new Array(n)` entry the dense test answers false,
//! and `%r` masks the word directly (`and %w, M & !HOLEY`, the same
//! value), leaving one masked read with one constant to test, the
//! shape `load_reread` keeps in a register.
//!
//! Only this shape is taken: `M` holds the slot-hole bit and nothing
//! below the flags half, `C` does not hold it, the `then` arm reads an
//! `any` slot and the `else` arm opens with the two instructions above.

use crate::id_hash::{HashMap, HashSet};

use torajs_core::ssa::{BinOp, Function, IPred, InstKind, Operand, Terminator, Type, ValueId};

/// `FLAG_ARR_ANY_HOLEY` (bit 10 of the flags half-word) in the header
/// word.
const HOLEY: i64 = 1 << (10 + 48);

/// The dense tests to answer false (each `%d`), after rewriting each
/// matching slot-hole arm's mask to read the word itself. `holey` are
/// the fresh arrays of the `new Array(n)` entries, `single` says a value
/// has one def. Also returns the masks (`%f`) the rewrite stopped
/// reading.
pub(super) fn dense_tests(
    func: &mut Function,
    holey: &HashSet<ValueId>,
    single: impl Fn(&ValueId) -> bool,
) -> (HashMap<ValueId, Operand>, HashSet<ValueId>) {
    let mut answers = HashMap::default();
    let mut masks_read = HashSet::default();
    if holey.is_empty() {
        return (answers, masks_read);
    }
    // header words of the arrays, then their flags masks: mask → (word, M)
    let mut words: HashSet<ValueId> = HashSet::default();
    let mut masks: HashMap<ValueId, (ValueId, i64)> = HashMap::default();
    for inst in func.blocks.iter().flat_map(|b| &b.insts) {
        let Some(r) = inst.result.filter(|r| single(r)) else {
            continue;
        };
        match &inst.kind {
            InstKind::Load(Type::I64, Operand::Value(a), 0) if holey.contains(a) => {
                words.insert(r);
            }
            InstKind::BinOp(BinOp::And, Operand::Value(w), Operand::ConstI64(m))
                if words.contains(w) && m & HOLEY != 0 && m & 0xffff_ffff_ffff == 0 =>
            {
                masks.insert(r, (*w, *m));
            }
            _ => {}
        }
    }
    if masks.is_empty() {
        return (answers, masks_read);
    }
    for bi in 0..func.blocks.len() {
        let Terminator::CondBr {
            cond: Operand::Value(d),
            then_blk,
            else_blk,
        } = func.blocks[bi].term
        else {
            continue;
        };
        let Some((f, c)) = func.blocks[bi].insts.iter().find_map(|i| match i.kind {
            InstKind::ICmp(IPred::Eq, Operand::Value(f), Operand::ConstI64(c))
                if i.result == Some(d) && single(&d) && c & HOLEY == 0 =>
            {
                Some((f, c))
            }
            _ => None,
        }) else {
            continue;
        };
        let Some(&(w, m)) = masks.get(&f) else {
            continue;
        };
        let reads_slot = (func.blocks[then_blk.0 as usize].insts.iter())
            .any(|i| matches!(i.kind, InstKind::LoadDyn(Type::Any, ..)));
        let arm = &mut func.blocks[else_blk.0 as usize];
        let opens = match arm.insts.as_slice() {
            [and, test, ..] => {
                matches!(and.kind, InstKind::BinOp(BinOp::And, Operand::Value(x), Operand::ConstI64(n))
                        if x == f && n == !HOLEY)
                    && matches!(test.kind, InstKind::ICmp(IPred::Eq, Operand::Value(x), Operand::ConstI64(k))
                        if Some(x) == and.result && k == c)
                    && matches!(arm.term, Terminator::CondBr { cond: Operand::Value(h), .. }
                        if Some(h) == test.result)
            }
            _ => false,
        };
        if !reads_slot || !opens {
            continue;
        }
        arm.insts[0].kind =
            InstKind::BinOp(BinOp::And, Operand::Value(w), Operand::ConstI64(m & !HOLEY));
        answers.insert(d, Operand::ConstBool(false));
        masks_read.insert(f);
    }
    (answers, masks_read)
}
