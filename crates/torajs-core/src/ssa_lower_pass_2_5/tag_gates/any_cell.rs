//! The tag test of a slot that holds any heap cell: the class tag
//! alone does not tell a struct, since another kind of cell keeps
//! other data in that word, so the header's type tag (the low half of
//! the word at +4) is read with it.

use crate::ssa::{BinOp, BlockId, Function, IPred, InstKind, Operand, Terminator, Type};
use crate::ssa::{GlobalTarget, RuntimeStatic};
use crate::ssa_lower::OBJ_CLASS_TAG_OFF;
use crate::ssa_lower_emit_drop_value::class_drop_cells::{emit_is_undef, emit_tag_in_set};

use super::outline::successors;

/// The tag test of a release fn (`class_drop::emit_release`), in
/// `blk`, for a sid whose slots hold anything: behind the header's
/// type tag, its miss leg releasing the cell by what its header says.
/// Where the undefined test leads straight into `blk`, the type tag is
/// asked first and the class tag only of a struct; otherwise the two
/// are tested together.
pub(super) fn harden(f: &mut Function, blk: BlockId, by_header: crate::ssa::Kernel) {
    let b = &f.blocks[blk.0 as usize];
    let (
        Some(InstKind::Load(_, cell, OBJ_CLASS_TAG_OFF)),
        Terminator::CondBr { cond, else_blk, .. },
    ) = (b.insts.first().map(|i| &i.kind), &b.term)
    else {
        unreachable!("a release fn's tag test loads the tag and branches on it");
    };
    let (cell, hit, miss) = (*cell, *cond, else_blk.0 as usize);
    if !type_tag_first(f, blk, cell, BlockId(miss as u32)) {
        retest(f, blk, |f| and_is_struct(f, blk, cell, hit));
    }
    if let Some(InstKind::Call(fid, _)) = f.blocks[miss].insts.first_mut().map(|i| &mut i.kind) {
        *fid = by_header.into();
    }
}

/// Turn the undefined test that is the only way into the tag test
/// `blk` into a test of the header's type tag: a struct goes on to
/// `blk`, any other cell to a new block, which skips the undefined cell
/// and sends the rest to `miss`. The undefined cell's header is 8 bytes
/// with a type tag that is not a struct's, so reading +4 first stays in
/// bounds and never takes it for a struct. Changes nothing and answers
/// false when `blk` has no single predecessor that is that test.
fn type_tag_first(f: &mut Function, blk: BlockId, cell: Operand, miss: BlockId) -> bool {
    let at = blk.0 as usize;
    let mut into =
        (0..f.blocks.len()).filter(|&i| successors(&f.blocks[i].term).contains(&Some(at)));
    let (Some(u), None) = (into.next(), into.next()) else {
        return false;
    };
    let b = &f.blocks[u];
    let (
        [g, e],
        Terminator::CondBr {
            cond: Operand::Value(c),
            then_blk,
            else_blk,
        },
    ) = (&b.insts[..], &b.term)
    else {
        return false;
    };
    let undef = matches!(
        g.kind,
        InstKind::GlobalRef(GlobalTarget::Runtime(RuntimeStatic::UndefCell))
    );
    let same = matches!(&e.kind, InstKind::ICmp(IPred::Eq, p, Operand::Value(x)) if *p == cell && g.result == Some(*x));
    if !(undef && same && e.result == Some(*c) && *else_blk == blk) {
        return false;
    }
    let (skip, undef_blk) = (*then_blk, BlockId(u as u32));
    f.blocks[u].insts.clear();
    f.blocks[u].term = Terminator::Unreachable;
    let word = f.append_inst(
        undef_blk,
        InstKind::Load(Type::I32, cell, 4),
        Type::I32,
        None,
    );
    let tag = InstKind::BinOp(BinOp::And, Operand::Value(word), Operand::ConstI32(0xFFFF));
    let tag = f.append_inst(undef_blk, tag, Type::I32, None);
    let is = InstKind::ICmp(
        IPred::Eq,
        Operand::Value(tag),
        Operand::ConstI32(torajs_abi::Tag::Obj as i32),
    );
    let is = Operand::Value(f.append_inst(undef_blk, is, Type::Bool, None));
    let other = f.add_block();
    f.set_term(
        undef_blk,
        Terminator::CondBr {
            cond: is,
            then_blk: blk,
            else_blk: other,
        },
    );
    let gone = emit_is_undef(f, other, cell);
    f.set_term(
        other,
        Terminator::CondBr {
            cond: gone,
            then_blk: skip,
            else_blk: miss,
        },
    );
    true
}

/// Branch the test `blk` ends with on what `test` appends to it. The
/// block is reopened meanwhile: appending is refused into a block whose
/// terminator is set.
pub(super) fn retest(f: &mut Function, blk: BlockId, test: impl FnOnce(&mut Function) -> Operand) {
    let at = blk.0 as usize;
    let mut term = std::mem::replace(&mut f.blocks[at].term, Terminator::Unreachable);
    let hit = test(f);
    if let Terminator::CondBr { cond, .. } = &mut term {
        *cond = hit;
    }
    f.blocks[at].term = term;
}

/// The class tag is one of `own` and the cell a struct. With one tag,
/// its difference from the class tag and the type tag's from a
/// struct's are tested as one value against zero.
pub(super) fn emit_own_struct(
    f: &mut Function,
    blk: BlockId,
    cell: Operand,
    own: &[u32],
) -> Operand {
    let &[only] = own else {
        let hit = emit_tag_in_set(f, blk, cell, own);
        return and_is_struct(f, blk, cell, hit);
    };
    let word =
        |f: &mut Function, k: InstKind| Operand::Value(f.append_inst(blk, k, Type::I32, None));
    let off = |x: Operand, by: u32| InstKind::BinOp(BinOp::Sub, x, Operand::ConstI32(by as i32));
    let tag = word(f, InstKind::Load(Type::I32, cell, OBJ_CLASS_TAG_OFF));
    let tag = word(f, off(tag, only));
    let kind = word(f, InstKind::Load(Type::I32, cell, 4));
    let kind = word(
        f,
        InstKind::BinOp(BinOp::And, kind, Operand::ConstI32(0xFFFF)),
    );
    let kind = word(f, off(kind, torajs_abi::Tag::Obj as u32));
    let either = word(f, InstKind::BinOp(BinOp::Or, tag, kind));
    let none = InstKind::ICmp(IPred::Eq, either, Operand::ConstI32(0));
    Operand::Value(f.append_inst(blk, none, Type::Bool, None))
}

/// `hit`, and the header's type tag (the low half of the word at +4)
/// says a struct cell.
fn and_is_struct(f: &mut Function, blk: BlockId, cell: Operand, hit: Operand) -> Operand {
    let word = f.append_inst(blk, InstKind::Load(Type::I32, cell, 4), Type::I32, None);
    let low = Operand::ConstI32(0xFFFF);
    let tag = InstKind::BinOp(BinOp::And, Operand::Value(word), low);
    let tag = f.append_inst(blk, tag, Type::I32, None);
    let obj = Operand::ConstI32(torajs_abi::Tag::Obj as i32);
    let is = InstKind::ICmp(IPred::Eq, Operand::Value(tag), obj);
    let is = f.append_inst(blk, is, Type::Bool, None);
    let both = InstKind::BinOp(BinOp::And, Operand::Value(is), hit);
    Operand::Value(f.append_inst(blk, both, Type::Bool, None))
}
