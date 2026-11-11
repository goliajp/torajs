//! The prologues of a function compiled for Microsoft x64, for its
//! unwind tables (`.pdata` / `.xdata`).
//!
//! The frame is described from rsp, without a frame register: the
//! prologue sets rbp right after pushing it, so the xmm save slots,
//! carved below the later pushes, sit below rbp, and an unwind code's
//! offset from a frame register cannot be negative. rsp does not move
//! between the prologue and an epilogue at any instruction a `call`
//! returns to, which is what unwinding from a callee needs; the
//! `sub rsp` after a call to a function releasing its stack arguments
//! is no epilogue, so the unwinder undoes the prologue from the rsp
//! of the call.
//!
//! A trivial frame keeps the return address at rsp and needs no entry
//! (a leaf). A function releasing its own stack arguments has two
//! ranges: its C entry, and the body after it.

use super::frame::prologue_steps;
use super::pop::{c_entry_len, c_entry_prologue};
use super::win64::X86_64Win64;
use crate::frame::FrameLayout;
use crate::unwind::{Prologue, Step};
use torajs_x86::Insn;

impl X86_64Win64 {
    /// The prologues of a function `len` bytes long compiled with
    /// `frame`, in address order.
    pub fn prologues(frame: &FrameLayout, len: u32) -> Vec<Prologue> {
        type W = X86_64Win64;
        let mut out = Vec::new();
        let mut body = 0;
        if frame.pops > 0 {
            body = c_entry_len::<W>(frame.pops) as u32;
            out.push(described(0, body, c_entry_prologue::<W>(frame.pops)));
        }
        if !frame.is_trivial() {
            out.push(described(body, len, prologue_steps::<W>(frame)));
        }
        out
    }
}

/// The prologue made of `insns` at the start of `begin..end`.
fn described(
    begin: u32,
    end: u32,
    insns: impl IntoIterator<Item = (Insn, Option<Step>)>,
) -> Prologue {
    let mut at = 0;
    let mut len = 0;
    let mut steps = Vec::new();
    for (insn, step) in insns {
        at += insn.len() as u32;
        if let Some(s) = step {
            steps.push((at, s));
            len = at;
        }
    }
    Prologue {
        begin,
        end,
        len,
        steps,
    }
}
