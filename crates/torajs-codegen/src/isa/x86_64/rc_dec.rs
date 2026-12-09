//! Inline refcount release: `InstKind::RcDecAny`.
//!
//! `__torajs_anyv_rc_dec`: release a cell's reference through
//! `__torajs_value_drop_heap`, leave immediates alone. The count is
//! decremented in place only where that call would do nothing more:
//!
//! ```text
//!     mov   rcx, p ; shr rcx, 48 ; jnz done    ; numbers, ShortStr
//!     bt    p, 1 ; jc done ; test p, p ; jz done   ; sentinels, null
//!     mov   rcx, [p]
//!     bt    rcx, STATIC_BIT ; jc static
//!     cmp   ecx, 1 ; jbe slow                  ; last reference
//!     bt    rcx, BUFFERED_BIT ; jc dec         ; already a cycle root
//!     movzx edx, word [p + 4] ; test edx, edx ; jnz slow   ; may need buffering
//!     bt    rcx, SUBSTR_INLINE_BIT ; jc slow   ; releases its parent
//! dec:
//!     sub   dword [p], 1 ; jmp done
//! static:                                      ; only a Str is inert
//!     movzx edx, word [p + 4] ; test edx, edx ; jz done
//! slow:
//!     <store the caller-saved values live across this site>
//!     mov   rdi, p ; call __torajs_value_drop_heap
//!     <reload them>
//! done:
//! ```
//!
//! The branches take their two-byte form unless one of them cannot
//! reach its label (many saves on the slow arm), and then all take
//! the rel32 form. The frame of a function with a release is never
//! trivial (it is a call site), so rsp is 16-byte aligned at the call.

use torajs_abi::Tag;
use torajs_core::ssa::Operand;
use torajs_x86::{
    Cond, Gpr as X, Mem, bt_ri, cmp32_ri, jcc_rel8, jcc_rel32, jmp_rel8, jmp_rel32, mov_rm, mov_rr,
    movzx16_rm, patch_rel32, shr_ri, sub32_mi, test_rr, test32_rr,
};

use super::call::{call_to, reload_saves, store_saves};
use super::frame::put;
use super::operand::{LHS, RHS, TMP, gpr_in, mov_if};
use super::rc::{
    BUFFERED_BIT, NON_CELL_TOP_SHIFT, STATIC_BIT, SUBSTR_INLINE_BIT, TAG_BIT_TYPE_OTHER_BIT,
    TYPE_TAG,
};
use super::regs::gpr;
use crate::isa::Isa;
use crate::reg::Reg;
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc};

// a zero type tag is the one cell the fast arm may decrement
const _: () = assert!(Tag::Str as u16 == 0);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Label {
    Done,
    Static,
    Slow,
    Dec,
}

/// Forward branches, each resolved when its label is bound.
struct Jumps {
    wide: bool,
    open: Vec<(usize, Label)>,
    reached: bool,
}

impl Jumps {
    fn to(&mut self, code: &mut Vec<u8>, cond: Option<Cond>, label: Label) {
        let insn = match (cond, self.wide) {
            (None, false) => jmp_rel8(0),
            (Some(c), false) => jcc_rel8(c, 0),
            (None, true) => jmp_rel32(),
            (Some(c), true) => jcc_rel32(c),
        };
        let field = code.len() + insn.rel32_at().map_or(1, usize::from);
        put(code, insn);
        self.open.push((field, label));
    }

    fn bind(&mut self, code: &mut [u8], label: Label) {
        let target = code.len();
        for &(field, _) in self.open.iter().filter(|&&(_, l)| l == label) {
            if self.wide {
                patch_rel32(code, field, target);
                continue;
            }
            match i8::try_from(target as i64 - (field as i64 + 1)) {
                Ok(rel) => code[field] = rel as u8,
                Err(_) => self.reached = false,
            }
        }
        self.open.retain(|&(_, l)| l != label);
    }
}

/// `rc_dec_any v`; `saves` are the allocator's call saves for this
/// site: they belong to the call, so only the slow arm pays them.
pub(super) fn dec_any<C: Isa>(
    (code, relocs): (&mut Vec<u8>, &mut Vec<Reloc>),
    v: &Operand,
    alloc: &Assignment,
    saves: &[(Reg, u32)],
) {
    let Operand::Value(_) = v else {
        // constants are immediates or null: nothing to release
        return;
    };
    let p = gpr_in(code, v, LHS, alloc);
    let (start, from) = (code.len(), relocs.len());
    for wide in [false, true] {
        if release::<C>(code, relocs, p, saves, wide) {
            return;
        }
        code.truncate(start);
        relocs.truncate(from);
    }
    unreachable!("a rel32 branch reaches any label of one release");
}

/// The sequence with `p` the operand; `false` when a short branch
/// missed its label.
fn release<C: Isa>(
    code: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    p: X,
    saves: &[(Reg, u32)],
    wide: bool,
) -> bool {
    let mut j = Jumps {
        wide,
        open: Vec::new(),
        reached: true,
    };
    let tag = Mem::base_disp(p, TYPE_TAG);
    put(code, mov_rr(RHS, p));
    put(code, shr_ri(RHS, NON_CELL_TOP_SHIFT));
    j.to(code, Some(Cond::Ne), Label::Done);
    put(code, bt_ri(p, TAG_BIT_TYPE_OTHER_BIT));
    j.to(code, Some(Cond::B), Label::Done);
    put(code, test_rr(p, p));
    j.to(code, Some(Cond::E), Label::Done);
    put(code, mov_rm(RHS, Mem::base(p)));
    put(code, bt_ri(RHS, STATIC_BIT));
    j.to(code, Some(Cond::B), Label::Static);
    put(code, cmp32_ri(RHS, 1));
    j.to(code, Some(Cond::Be), Label::Slow);
    put(code, bt_ri(RHS, BUFFERED_BIT));
    j.to(code, Some(Cond::B), Label::Dec);
    put(code, movzx16_rm(TMP, tag));
    put(code, test32_rr(TMP, TMP));
    j.to(code, Some(Cond::Ne), Label::Slow);
    put(code, bt_ri(RHS, SUBSTR_INLINE_BIT));
    j.to(code, Some(Cond::B), Label::Slow);

    j.bind(code, Label::Dec);
    put(code, sub32_mi(Mem::base(p), 1));
    j.to(code, None, Label::Done);

    j.bind(code, Label::Static);
    put(code, movzx16_rm(TMP, tag));
    put(code, test32_rr(TMP, TMP));
    j.to(code, Some(Cond::E), Label::Done);

    j.bind(code, Label::Slow);
    store_saves(code, saves);
    mov_if(code, gpr(C::ARG[0]), p);
    call_to(
        code,
        relocs,
        CallTarget::Extern(crate::reloc::CodeRef::Helper(
            crate::reloc::CodegenHelper::Drop,
        )),
    );
    reload_saves(code, saves);

    j.bind(code, Label::Done);
    j.reached
}
