//! Functions that release their own stack arguments
//! (compile/sibcall_pops.rs) as x86-64 code.
//!
//! Such a function taking `n` stack slots returns with `ret A`, `A` its
//! argument area: `8n` bytes rounded up to 16, so rsp stays aligned. A
//! direct call from the module carries an addend that takes it past the
//! C entry below to the body, and is followed by `sub rsp, A`, which
//! gives the calling frame back the outgoing area the `ret` released.
//!
//! Every other way in (a fn value, a boxed entry, a table row, an
//! exported name, the runtime) reaches the function's first byte, its
//! C entry: it builds a frame, copies the `n` stack arguments from its
//! own incoming slots into `A` bytes below rsp, calls the body, which
//! releases them, and returns as a C function does. A caller that
//! passed fewer arguments leaves whatever its frame holds there; the
//! copy only reads it.
//!
//! A call in tail position made by such a function, or to one, moves
//! the frame ([`move_frame`]): the callee's stack arguments go to the
//! top of the area this function's caller allocated and this function
//! releases, the return address just below them, rsp to it, and the
//! callee's `ret` lands its caller where its own `ret` would have. A
//! callee that releases nothing takes no stack argument then
//! (compile/sibcall.rs).

use torajs_x86::{
    Gpr as X, Insn, Mem, add_ri, call_rel32, jmp_rel32, mov_mr, mov_rm, mov_rr, patch_rel32, pop_r,
    push_r, ret, ret_imm16, sub_ri,
};

use super::call;
use super::frame::{in_slot_base, put, saved};
use super::operand::slot;
use super::regs::gpr;
use crate::compile::EmittedBody;
use crate::frame::FrameLayout;
use crate::reloc::{CallTarget, Reloc};
use torajs_core::ssa::FuncId;

/// Holds the return address while a frame moves.
const RA: X = X::Rax;

/// Copies a stack argument while a frame moves: no argument lane, and
/// not the fn pointer a `jmp` through one waits in (r11).
const COPY: X = X::R10;

/// The argument area of `n` stack slots.
pub(super) const fn area(n: u32) -> u32 {
    (8 * n + 15) & !15
}

/// `n` is at most `sibcall_pops::MAX_SLOTS`, whose area `ret imm16`
/// releases.
fn area_i32(n: u32) -> i32 {
    i32::try_from(area(n)).expect("an argument area below 2 GiB")
}

/// The instructions of the C entry of a function taking `n` stack
/// slots, the `call` to the body still to be patched.
fn c_entry_insns(n: u32) -> impl Iterator<Item = Insn> {
    let copies = (0..n as i32).flat_map(|j| {
        [
            mov_rm(RA, Mem::base_disp(X::Rbp, 16 + 8 * j)),
            mov_mr(Mem::base_disp(X::Rsp, 8 * j), RA),
        ]
    });
    [
        push_r(X::Rbp),
        mov_rr(X::Rbp, X::Rsp),
        sub_ri(X::Rsp, area_i32(n)),
    ]
    .into_iter()
    .chain(copies)
    .chain([call_rel32(), pop_r(X::Rbp), ret()])
}

/// The length of [`c_entry`]`(n)`.
pub(super) fn c_entry_len(n: u32) -> usize {
    c_entry_insns(n).map(|i| i.len()).sum()
}

/// The C entry of a function taking `n` stack slots, which its body
/// follows.
pub(super) fn c_entry(n: u32) -> Vec<u8> {
    let mut code = Vec::new();
    for insn in c_entry_insns(n) {
        put(&mut code, insn);
    }
    // the `call` is followed by `pop rbp; ret`, two bytes
    let body = code.len();
    patch_rel32(&mut code, body - 6, body);
    code
}

/// `code` with the C entry of a function taking `n` stack slots in
/// front, every offset moved past it.
pub(super) fn with_c_entry((code, relocs, loops): EmittedBody, n: u32) -> EmittedBody {
    let mut bytes = c_entry(n);
    let d = bytes.len() as u32;
    bytes.extend_from_slice(&code);
    let relocs = (relocs.into_iter())
        .map(|r| Reloc {
            byte_offset: r.byte_offset + d,
            ..r
        })
        .collect();
    let loops = loops.into_iter().map(|(s, e)| (s + d, e + d)).collect();
    (bytes, relocs, loops)
}

/// `insn`, a `call` or `jmp rel32`, to the body of `g`, which takes `n`
/// stack slots and releases them.
pub(super) fn rel32_to_body(
    code: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    insn: Insn,
    (g, n): (FuncId, u32),
) {
    let addend = insn.rel32_addend().expect("a rel32 field") + c_entry_len(n) as i32;
    call::rel32_to(code, relocs, insn, CallTarget::Func(g));
    let field = code.len() - 4;
    code[field..].copy_from_slice(&addend.to_le_bytes());
}

/// A direct call to `g`, which releases its `n` stack slots, and the
/// outgoing area given back after it.
pub(super) fn call_to(code: &mut Vec<u8>, relocs: &mut Vec<Reloc>, (g, n): (FuncId, u32)) {
    rel32_to_body(code, relocs, call_rel32(), (g, n));
    put(code, sub_ri(X::Rsp, area_i32(n)));
}

/// A direct `jmp` to `g`, which releases its `n` stack slots, or to
/// any other `g` when `n` is 0.
pub(super) fn jmp_to(code: &mut Vec<u8>, relocs: &mut Vec<Reloc>, (g, n): (FuncId, u32)) {
    if n > 0 {
        rel32_to_body(code, relocs, jmp_rel32(), (g, n));
    } else {
        call::rel32_to(code, relocs, jmp_rel32(), CallTarget::Func(g));
    }
}

/// The `ret` of a function with `frame`: releasing its stack arguments
/// when it takes them so.
pub(super) fn ret_of(frame: &FrameLayout) -> Insn {
    match frame.pops {
        0 => ret(),
        // a function with a larger area keeps the C convention
        // (sibcall_pops::MAX_SLOTS)
        n => ret_imm16(u16::try_from(area(n)).expect("an argument area below 64 KiB")),
    }
}

/// In place of the epilogue, for a callee taking `n` stack slots that
/// wait in this frame's outgoing area (the arguments in their
/// registers already): the saved registers restored, the slots copied
/// to the top of the area this function's caller allocated and this
/// function releases, the return address below them and rsp on it.
/// Every write lands above rsp, and none on a slot still to be read:
/// a slot moves up, at least past the saved rbp and the return address
/// (the outgoing area is no smaller than the callee's), and they go
/// from the last down.
pub(super) fn move_frame(code: &mut Vec<u8>, frame: &FrameLayout, n: u32) {
    let base = in_slot_base(frame) as i32;
    let args = base + area_i32(frame.pops) - area_i32(n);
    put(code, mov_rm(RA, slot((base - 8) as u32)));
    if !frame.is_trivial() {
        let size = frame.frame_size() as i32;
        for (k, g) in (0..).zip(saved(frame)) {
            put(
                code,
                mov_rm(gpr(g), Mem::base_disp(X::Rsp, size - 8 * (k + 1))),
            );
        }
        put(code, mov_rm(X::Rbp, Mem::base_disp(X::Rsp, size)));
    }
    for j in (0..n as i32).rev() {
        put(code, mov_rm(COPY, slot(8 * j as u32)));
        put(code, mov_mr(Mem::base_disp(X::Rsp, args + 8 * j), COPY));
    }
    put(code, mov_mr(Mem::base_disp(X::Rsp, args - 8), RA));
    put(code, add_ri(X::Rsp, args - 8));
}
