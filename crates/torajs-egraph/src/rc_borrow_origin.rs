//! Which origins `rc_borrow` may borrow from: the inline element read
//! of a dense `any[]`, whose slot owns a share of the box it answers.

use crate::id_hash::HashMap;

use torajs_core::ssa::{
    BinOp, Function, HEADER_WORD_ARR_ANY, IPred, InstKind, Operand, Terminator, Type, ValueId,
};

use torajs_core::ssa_lower::ARR_DATA_PTR_OFF;

use crate::rc_borrow::Site;

/// Is the origin at `site` an element read of a dense `any[]`: a
/// `load_dyn any` through the array's buffer pointer, in a block
/// entered only from the header test for `FLAG_ARR_ANY` on that
/// array?
///
/// The pointer and the masked header word may come out of the
/// register cells `load_licm::reread` keeps them in across a loop: a
/// multi-def copy each of whose defs copies a fresh read of the word,
/// read through a copy of the cell or the cell itself. The flags cell
/// may hold the masked word xor a constant, tested against zero.
pub(crate) fn is_array_elem_read(
    func: &Function,
    site: Site,
    defs: &HashMap<ValueId, Vec<Site>>,
    preds: &[Vec<usize>],
) -> bool {
    let (b, i) = site;
    let kind_of = |v: ValueId| match defs.get(&v).map(Vec::as_slice) {
        Some(&[(db, di)]) => Some(&func.blocks[db].insts[di].kind),
        _ => None,
    };
    let const_i64 = |op: &Operand| match op {
        Operand::ConstI64(k) => Some(*k),
        Operand::Value(v) => match kind_of(*v) {
            Some(InstKind::Copy(Type::I64, Operand::ConstI64(k))) => Some(*k),
            _ => None,
        },
        _ => None,
    };
    // what `v` holds: its def, or every def a cell copies in
    let sources = |v: ValueId| -> Option<Vec<&InstKind>> {
        let v = match kind_of(v) {
            Some(InstKind::Copy(_, Operand::Value(s))) => *s,
            _ => v,
        };
        match defs.get(&v)?.as_slice() {
            [] => None,
            [_] => kind_of(v).map(|k| vec![k]),
            ds => ds
                .iter()
                .map(|&(db, di)| match &func.blocks[db].insts[di].kind {
                    InstKind::Copy(_, Operand::Value(s)) => kind_of(*s),
                    _ => None,
                })
                .collect(),
        }
    };
    let (InstKind::LoadDyn(Type::Any, Operand::Value(data), _)
    | InstKind::LoadDynScaled8(Type::Any, Operand::Value(data), _)) = &func.blocks[b].insts[i].kind
    else {
        return false;
    };
    let Some(datas) = sources(*data) else {
        return false;
    };
    let data_of = |k: &InstKind| match k {
        InstKind::Load(Type::Ptr, Operand::Value(arr), ARR_DATA_PTR_OFF) => Some(*arr),
        _ => None,
    };
    let Some(arr) = datas.first().and_then(|k| data_of(k)) else {
        return false;
    };
    if datas.iter().any(|k| data_of(k) != Some(arr)) {
        return false;
    }
    let [p] = preds[b].as_slice() else {
        return false;
    };
    let Terminator::CondBr {
        cond: Operand::Value(c),
        then_blk,
        ..
    } = &func.blocks[*p].term
    else {
        return false;
    };
    if then_blk.0 as usize != b {
        return false;
    }
    let Some(InstKind::ICmp(IPred::Eq, Operand::Value(flags), word)) = kind_of(*c) else {
        return false;
    };
    let Some(word) = const_i64(word) else {
        return false;
    };
    let masked_word = |k: &InstKind| match k {
        InstKind::BinOp(BinOp::And, Operand::Value(w), mask) => {
            const_i64(mask).is_some_and(|m| m & HEADER_WORD_ARR_ANY != 0)
                && matches!(kind_of(*w), Some(InstKind::Load(Type::I64, Operand::Value(a), 0)) if *a == arr)
        }
        _ => false,
    };
    // the masked word tested against the flag, or that word xor a
    // constant (a cell `reread` folded the test into) tested against
    // the flag xor the same constant
    let tests_flag = |k: &InstKind| match k {
        InstKind::BinOp(BinOp::Xor, Operand::Value(m), c) => {
            const_i64(c).is_some_and(|c| c ^ word == HEADER_WORD_ARR_ANY)
                && kind_of(*m).is_some_and(masked_word)
        }
        k => word == HEADER_WORD_ARR_ANY && masked_word(k),
    };
    sources(*flags).is_some_and(|ks| ks.iter().all(|k| tests_flag(k)))
}
