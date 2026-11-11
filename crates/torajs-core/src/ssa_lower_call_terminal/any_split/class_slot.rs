//! The class slot of a split call (`super`): which cells it admits,
//! and their test.

use crate::ast::{Ast, Stmt};
use crate::ssa::{BinOp, BlockId, IPred, InstKind, Operand, StructId, Type, ValueId};
use crate::ssa_lower::LowerCtx;
use crate::ssa_lower_anyv_inline::{bin, branch, cmp_zero, emit_bits, inst};

/// The bytes 4..12 of a cell, `type_tag u16 | flags u16 | class tag
/// u32`, are one load at this offset; masked with [`HDR_WORD_MASK`],
/// it is `Tag::Obj | tag << 32` for an instance of the class `tag`
/// (`cell_slot_flow` reads the test back as a proof of layout).
pub(crate) const HDR_WORD_OFF: u64 = crate::ssa_lower::OBJ_CLASS_TAG_OFF - 4;
pub(crate) const HDR_WORD_MASK: i64 = 0xFFFF_FFFF_0000_FFFF_u64 as i64;

/// The bits a heap cell has clear: the top 16 and `TAG_BIT_TYPE_OTHER`
/// (every number, ShortStr and sentinel encoding sets one of them).
const CELL_MASK: i64 =
    (torajs_abi::nanbox::TOP_16_MASK | torajs_abi::nanbox::TAG_BIT_TYPE_OTHER) as i64;

/// The original annotation of each parameter the clone `clone` of
/// `base` spells otherwise, in order; `None` when one has none.
pub(super) fn widened_anns<'a>(
    ctx: &'a LowerCtx<'_>,
    base: &str,
    clone: &str,
) -> Option<Vec<&'a str>> {
    let ast: &'a Ast = ctx.ast;
    let decls = &ctx.proofs.decl_reads(ast).fn_decls;
    let params = |n: &str| match &ast.stmts[*decls.get(n)?] {
        Stmt::FnDecl { name, params, .. } if name == n => Some(params),
        _ => None,
    };
    let (orig, wide) = (params(base)?, params(clone)?);
    if orig.len() != wide.len() {
        return None;
    }
    (orig.iter().zip(wide))
        .filter(|(o, w)| o.type_ann != w.type_ann)
        .map(|(o, _)| o.type_ann.as_deref())
        .collect()
}

/// The class tags a slot of layout `sid` annotated `ann` admits, when
/// the annotation names a declared class of that layout whose tag
/// alone decides an instance of it. A value class has none: no `any`
/// holds one of its cells (`value_class_check`), so the test could
/// only ever fail.
pub(super) fn tags(ctx: &LowerCtx<'_>, ann: &str, sid: StructId) -> Option<Vec<u32>> {
    if ctx.proofs.is_value_class(sid) {
        return None;
    }
    let aliases = &ctx.proofs.decl_reads(ctx.ast).aliases;
    let name = crate::ssa_lower_boxed_entry::ann_class(ann, 0, aliases)?;
    if ctx.aliases.get(name) != Some(&Type::Obj(sid)) {
        return None;
    }
    crate::ssa_lower_instanceof::tags::class_tags_for_catch(ctx, name)
}

/// Leave for `wide_blk` unless `av` is a `Tag::Obj` cell wearing one
/// of the class tags `tags`; answer the cell as a borrowed `ty` in the
/// block that continues.
pub(super) fn emit_test(
    ctx: &mut LowerCtx<'_>,
    av: &Operand,
    ty: Type,
    tags: &[u32],
    wide_blk: BlockId,
) -> ValueId {
    let nonzero_blk = ctx.f.add_block();
    let hdr_blk = ctx.f.add_block();
    let next = ctx.f.add_block();
    let bits = emit_bits(ctx, av);
    // one exit per condition: a branch on their conjunction came out
    // as two `cset`s and an `and` ahead of it
    let tagged = inst(
        ctx,
        bin(BinOp::And, bits, Operand::ConstI64(CELL_MASK)),
        Type::I64,
    );
    let untagged = inst(ctx, cmp_zero(IPred::Eq, tagged), Type::Bool);
    branch(ctx, untagged, nonzero_blk, wide_blk);
    ctx.cur_block = nonzero_blk;
    let nonzero = inst(ctx, cmp_zero(IPred::Ne, bits), Type::Bool);
    branch(ctx, nonzero, hdr_blk, wide_blk);
    ctx.cur_block = hdr_blk;
    let p = inst(ctx, InstKind::IntToPtr(Operand::Value(bits)), Type::Ptr);
    let word = inst(
        ctx,
        InstKind::Load(Type::I64, Operand::Value(p), HDR_WORD_OFF),
        Type::I64,
    );
    let mask = Operand::ConstI64(HDR_WORD_MASK);
    let probe = inst(ctx, bin(BinOp::And, word, mask), Type::I64);
    let obj = torajs_abi::Tag::Obj as i64;
    let mut hit: Option<ValueId> = None;
    for &tag in tags {
        let want = Operand::ConstI64((i64::from(tag) << 32) | obj);
        let eq = inst(
            ctx,
            InstKind::ICmp(IPred::Eq, Operand::Value(probe), want),
            Type::Bool,
        );
        hit = Some(match hit {
            None => eq,
            Some(h) => inst(ctx, bin(BinOp::Or, h, Operand::Value(eq)), Type::Bool),
        });
    }
    branch(
        ctx,
        hit.expect("a class slot admits its own tag"),
        next,
        wide_blk,
    );
    ctx.cur_block = next;
    inst(ctx, InstKind::IntToPtr(Operand::Value(bits)), ty)
}
