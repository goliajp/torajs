//! Functions that release their own stack arguments
//! (compile/sibcall_pops.rs) as x86-64 code.
//!
//! Such a function taking `n` stack slots returns with `ret A`, `A` its
//! argument area: the convention's home area and `8n` bytes, rounded up
//! to 16, so rsp stays aligned. A
//! direct call from the module carries an addend that takes it past the
//! C entry below to the body, and is followed by `sub rsp, A`, which
//! gives the calling frame back the outgoing area the `ret` released.
//!
//! Under a convention with a home area, a body is entered with that
//! many bytes of scratch above its argument area, which no one reads
//! once it returns: the caller's outgoing area reserves them
//! (linear_scan_calls.rs), the C entry carves them. A callee this body
//! jumps to that releases nothing finds its return address at the top
//! of the area, so its home area is that scratch.
//!
//! Every other way in (a fn value, a boxed entry, a table row, an
//! exported name, the runtime) reaches the function's first byte, its
//! C entry: it builds a frame, copies the `n` stack arguments from its
//! own incoming slots into `A` bytes below rsp, calls the body, which
//! releases them, and returns as a C function does; its prologue is
//! one of its own ([`c_entry_prologue`]). A caller that passed fewer
//! arguments leaves whatever its frame holds there; the copy only
//! reads it.
//!
//! A call in tail position made by such a function, or to one, moves
//! the frame ([`move_frame`]): the callee's stack arguments go to the
//! top of the area this function's caller allocated and this function
//! releases, the return address just below them, rsp to it, and the
//! callee's `ret` lands its caller where its own `ret` would have. A
//! callee that releases nothing takes no stack argument then
//! (compile/sibcall.rs).

use torajs_x86::{
    Gpr as X, Insn, Mem, add_ri, call_rel32, jmp_rel32, lea_rm, mov_mr, mov_rm, mov_rr,
    patch_rel32, pop_r, push_r, ret, ret_imm16, sub_ri,
};

use super::call;
use super::frame::{alloc_steps, in_slot_base, put, put_prologue, restore_xmm, saved};
use super::operand::slot;
use super::regs::gpr;
use crate::compile::{EmittedBody, loop_ranges};
use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::reg::Gpr;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc};
use crate::unwind::Step;
use torajs_core::ssa::FuncId;

/// Holds the return address while a frame moves.
const RA: X = X::Rax;

/// Copies a stack argument while a frame moves: no argument lane, and
/// not the fn pointer a `jmp` through one waits in (r11).
const COPY: X = X::R10;

/// The argument area of `n` stack slots, above the home area.
pub(super) const fn area<C: Isa>(n: u32) -> u32 {
    (C::SHADOW_BYTES + 8 * n + 15) & !15
}

/// `n` is at most `sibcall_pops::max_slots`, whose area `ret imm16`
/// releases.
fn area_i32<C: Isa>(n: u32) -> i32 {
    i32::try_from(area::<C>(n)).expect("an argument area below 2 GiB")
}

/// The bytes the `ret` of a function releasing `n` stack slots frees:
/// none when it releases none, the home area included.
fn released<C: Isa>(n: u32) -> i32 {
    if n == 0 { 0 } else { area_i32::<C>(n) }
}

/// The prologue of the C entry of a function taking `n` stack slots,
/// each instruction with what an unwinder undoes of it.
pub(super) fn c_entry_prologue<C: Isa>(n: u32) -> impl Iterator<Item = (Insn, Option<Step>)> {
    let home = C::SHADOW_BYTES as i32;
    let alloc = area_i32::<C>(n) + home;
    [
        (push_r(X::Rbp), Some(Step::Push(Gpr::RBP.number()))),
        (mov_rr(X::Rbp, X::Rsp), None),
    ]
    .into_iter()
    .chain(alloc_steps::<C>(alloc as u32))
}

/// What follows the `call` to the body in the C entry: under a
/// convention with a home area, the body has left that scratch above
/// rsp, so rsp comes back from rbp. That `lea` is the first
/// instruction of an epilogue as the Microsoft x64 unwinder reads one,
/// and it does not depend on rsp: unwinding from the return address
/// while the body runs, rsp sits where it was before the `call`, not
/// where the body's `ret` leaves it.
fn c_entry_tail<C: Isa>() -> impl Iterator<Item = Insn> {
    let back = (C::SHADOW_BYTES > 0).then(|| lea_rm(X::Rsp, Mem::base_disp(X::Rbp, 0)));
    back.into_iter().chain([pop_r(X::Rbp), ret()])
}

/// The instructions of the C entry of a function taking `n` stack
/// slots after its prologue, the `call` to the body still to be
/// patched.
fn c_entry_rest<C: Isa>(n: u32) -> impl Iterator<Item = Insn> {
    let home = C::SHADOW_BYTES as i32;
    let copies = (0..n as i32).flat_map(move |j| {
        [
            mov_rm(RA, Mem::base_disp(X::Rbp, 16 + home + 8 * j)),
            mov_mr(Mem::base_disp(X::Rsp, home + 8 * j), RA),
        ]
    });
    copies.chain([call_rel32()]).chain(c_entry_tail::<C>())
}

/// The length of [`c_entry`]`(n)`.
pub(super) fn c_entry_len<C: Isa>(n: u32) -> usize {
    let prologue: usize = c_entry_prologue::<C>(n).map(|(i, _)| i.len()).sum();
    prologue + c_entry_rest::<C>(n).map(|i| i.len()).sum::<usize>()
}

/// The C entry of a function taking `n` stack slots, which its body
/// follows, and its relocations (the stack probe's call, if any).
pub(super) fn c_entry<C: Isa>(n: u32) -> (Vec<u8>, Vec<Reloc>) {
    let mut code = Vec::new();
    let mut relocs = Vec::new();
    put_prologue(&mut code, &mut relocs, c_entry_prologue::<C>(n));
    for insn in c_entry_rest::<C>(n) {
        put(&mut code, insn);
    }
    let body = code.len();
    let tail: usize = c_entry_tail::<C>().map(|i| i.len()).sum();
    patch_rel32(&mut code, body - tail - 4, body);
    (code, relocs)
}

/// `body` with the C entry of a function taking `n` stack slots in
/// front.
pub(super) fn with_c_entry<C: Isa>(body: EmittedBody, n: u32) -> EmittedBody {
    let (entry, entry_relocs) = c_entry::<C>(n);
    let (code, mut relocs, loops) = loop_ranges::prepended(entry, body);
    relocs.splice(0..0, entry_relocs);
    (code, relocs, loops)
}

/// `insn`, a `call` or `jmp rel32`, to the body of `g`, which takes `n`
/// stack slots and releases them.
pub(super) fn rel32_to_body<C: Isa>(
    code: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    insn: Insn,
    (g, n): (FuncId, u32),
) {
    let addend = insn.rel32_addend().expect("a rel32 field") + c_entry_len::<C>(n) as i32;
    call::rel32_to(code, relocs, insn, CallTarget::Func(g));
    let field = code.len() - 4;
    code[field..].copy_from_slice(&addend.to_le_bytes());
}

/// A direct call to `g`, which releases its `n` stack slots, and the
/// outgoing area given back after it.
pub(super) fn call_to<C: Isa>(code: &mut Vec<u8>, relocs: &mut Vec<Reloc>, (g, n): (FuncId, u32)) {
    rel32_to_body::<C>(code, relocs, call_rel32(), (g, n));
    put(code, sub_ri(X::Rsp, area_i32::<C>(n)));
}

/// A direct `jmp` to `g`, which releases its `n` stack slots, or to
/// any other `g` when `n` is 0.
pub(super) fn jmp_to<C: Isa>(code: &mut Vec<u8>, relocs: &mut Vec<Reloc>, (g, n): (FuncId, u32)) {
    if n > 0 {
        rel32_to_body::<C>(code, relocs, jmp_rel32(), (g, n));
    } else {
        call::rel32_to(code, relocs, jmp_rel32(), CallTarget::Func(g));
    }
}

/// The `ret` of a function with `frame`: releasing its stack arguments
/// when it takes them so.
pub(super) fn ret_of<C: Isa>(frame: &FrameLayout) -> Insn {
    match frame.pops {
        0 => ret(),
        // a function with a larger area keeps the C convention
        // (sibcall_pops::max_slots)
        n => ret_imm16(u16::try_from(area::<C>(n)).expect("an argument area below 64 KiB")),
    }
}

/// In place of the epilogue, for a callee taking `n` stack slots that
/// wait in this frame's outgoing area (the arguments in their
/// registers already): the saved registers restored, the slots copied
/// to the top of the area this function releases (none when it
/// releases nothing), the return address below them and rsp on it.
/// Every write lands above rsp, and none on a slot still to be read:
/// a slot moves up, at least past the saved rbp and the return address
/// (the outgoing area is no smaller than the callee's), and they go
/// from the last down. The callee's area, home area included, goes to
/// the top of this function's.
pub(super) fn move_frame<C: Isa>(code: &mut Vec<u8>, frame: &FrameLayout, n: u32) {
    let home = C::SHADOW_BYTES as i32;
    let own = in_slot_base::<C>(frame) as i32 - home;
    let top = own + released::<C>(frame.pops) - released::<C>(n);
    put(code, mov_rm(RA, slot((own - 8) as u32)));
    restore_xmm::<C>(frame, code);
    if !frame.is_trivial() {
        let size = frame.frame_size() as i32;
        for (k, g) in (0..).zip(saved::<C>(frame)) {
            put(
                code,
                mov_rm(gpr(g), Mem::base_disp(X::Rsp, size - 8 * (k + 1))),
            );
        }
        put(code, mov_rm(X::Rbp, Mem::base_disp(X::Rsp, size)));
    }
    for j in (0..n as i32).rev() {
        put(code, mov_rm(COPY, slot((home + 8 * j) as u32)));
        let to = Mem::base_disp(X::Rsp, top + home + 8 * j);
        put(code, mov_mr(to, COPY));
    }
    put(code, mov_mr(Mem::base_disp(X::Rsp, top - 8), RA));
    put(code, add_ri(X::Rsp, top - 8));
}
