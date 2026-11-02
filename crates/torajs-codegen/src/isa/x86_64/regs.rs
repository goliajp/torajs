//! x86-64 register names over the target-neutral register numbers,
//! which are the hardware encodings.

use crate::reg::{Fpr, Gpr};

impl Gpr {
    pub const RAX: Gpr = Gpr::new(0);
    pub const RCX: Gpr = Gpr::new(1);
    pub const RDX: Gpr = Gpr::new(2);
    pub const RBX: Gpr = Gpr::new(3);
    pub const RSP: Gpr = Gpr::new(4);
    /// The frame pointer: every non-trivial frame keeps one, so a
    /// backtrace can walk the chain of saved rbp values.
    pub const RBP: Gpr = Gpr::new(5);
    pub const RSI: Gpr = Gpr::new(6);
    pub const RDI: Gpr = Gpr::new(7);
    pub const R8: Gpr = Gpr::new(8);
    pub const R9: Gpr = Gpr::new(9);
    pub const R10: Gpr = Gpr::new(10);
    pub const R11: Gpr = Gpr::new(11);
    pub const R12: Gpr = Gpr::new(12);
    pub const R13: Gpr = Gpr::new(13);
    pub const R14: Gpr = Gpr::new(14);
    pub const R15: Gpr = Gpr::new(15);
}

impl Fpr {
    pub const XMM0: Fpr = Fpr::new(0);
    pub const XMM1: Fpr = Fpr::new(1);
    pub const XMM2: Fpr = Fpr::new(2);
    pub const XMM3: Fpr = Fpr::new(3);
    pub const XMM4: Fpr = Fpr::new(4);
    pub const XMM5: Fpr = Fpr::new(5);
    pub const XMM6: Fpr = Fpr::new(6);
    pub const XMM7: Fpr = Fpr::new(7);
    pub const XMM8: Fpr = Fpr::new(8);
    pub const XMM9: Fpr = Fpr::new(9);
    pub const XMM10: Fpr = Fpr::new(10);
    pub const XMM11: Fpr = Fpr::new(11);
    pub const XMM12: Fpr = Fpr::new(12);
    pub const XMM13: Fpr = Fpr::new(13);
    pub const XMM14: Fpr = Fpr::new(14);
    pub const XMM15: Fpr = Fpr::new(15);
}

/// The encoder's name for `g`.
pub(super) const fn gpr(g: Gpr) -> torajs_x86::Gpr {
    torajs_x86::Gpr::ALL[g.number() as usize]
}

/// The encoder's name for `f`.
pub(super) const fn xmm(f: Fpr) -> torajs_x86::Xmm {
    torajs_x86::Xmm::ALL[f.number() as usize]
}
