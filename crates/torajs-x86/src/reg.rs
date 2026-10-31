//! Register names, SIB scales and condition codes.
//!
//! Operand width is not part of a register's type: the same [`Gpr`] names
//! `rax`, `eax`, `ax` or `al` depending on the encoder it is passed to,
//! and the encoder's name carries the width (`mov_rr` is 64-bit,
//! `mov32_rr` is 32-bit).

/// A general-purpose register, numbered by its hardware encoding
/// (Intel SDM Vol. 2A, Table 2-2; 8..=15 need a REX prefix bit).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Gpr {
    /// `rax` / `eax` / `ax` / `al`
    Rax = 0,
    /// `rcx` / `ecx` / `cx` / `cl`
    Rcx,
    /// `rdx` / `edx` / `dx` / `dl`
    Rdx,
    /// `rbx` / `ebx` / `bx` / `bl`
    Rbx,
    /// `rsp` / `esp` / `sp` / `spl`
    Rsp,
    /// `rbp` / `ebp` / `bp` / `bpl`
    Rbp,
    /// `rsi` / `esi` / `si` / `sil`
    Rsi,
    /// `rdi` / `edi` / `di` / `dil`
    Rdi,
    /// `r8` / `r8d` / `r8w` / `r8b`
    R8,
    /// `r9` / `r9d` / `r9w` / `r9b`
    R9,
    /// `r10` / `r10d` / `r10w` / `r10b`
    R10,
    /// `r11` / `r11d` / `r11w` / `r11b`
    R11,
    /// `r12` / `r12d` / `r12w` / `r12b`
    R12,
    /// `r13` / `r13d` / `r13w` / `r13b`
    R13,
    /// `r14` / `r14d` / `r14w` / `r14b`
    R14,
    /// `r15` / `r15d` / `r15w` / `r15b`
    R15,
}

impl Gpr {
    /// Every general-purpose register, in encoding order.
    pub const ALL: [Gpr; 16] = [
        Gpr::Rax,
        Gpr::Rcx,
        Gpr::Rdx,
        Gpr::Rbx,
        Gpr::Rsp,
        Gpr::Rbp,
        Gpr::Rsi,
        Gpr::Rdi,
        Gpr::R8,
        Gpr::R9,
        Gpr::R10,
        Gpr::R11,
        Gpr::R12,
        Gpr::R13,
        Gpr::R14,
        Gpr::R15,
    ];

    /// The 4-bit hardware encoding, `0..16`.
    pub const fn enc(self) -> u8 {
        self as u8
    }

    /// The low three bits of the encoding, the part that goes into a
    /// ModRM, SIB or opcode field.
    pub const fn low3(self) -> u8 {
        self as u8 & 7
    }

    /// Whether the encoding's fourth bit is set, carried by REX.R,
    /// REX.X or REX.B.
    pub const fn ext(self) -> bool {
        self as u8 >= 8
    }

    /// Whether the register, used as an 8-bit operand, needs a REX
    /// prefix to mean `spl` / `bpl` / `sil` / `dil` rather than
    /// `ah` / `ch` / `dh` / `bh` (Intel SDM Vol. 2A, §3.4.1.1).
    pub(crate) const fn byte_needs_rex(self) -> bool {
        matches!(self, Gpr::Rsp | Gpr::Rbp | Gpr::Rsi | Gpr::Rdi)
    }
}

/// An SSE register, numbered by its hardware encoding.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Xmm {
    /// `xmm0`
    Xmm0 = 0,
    /// `xmm1`
    Xmm1,
    /// `xmm2`
    Xmm2,
    /// `xmm3`
    Xmm3,
    /// `xmm4`
    Xmm4,
    /// `xmm5`
    Xmm5,
    /// `xmm6`
    Xmm6,
    /// `xmm7`
    Xmm7,
    /// `xmm8`
    Xmm8,
    /// `xmm9`
    Xmm9,
    /// `xmm10`
    Xmm10,
    /// `xmm11`
    Xmm11,
    /// `xmm12`
    Xmm12,
    /// `xmm13`
    Xmm13,
    /// `xmm14`
    Xmm14,
    /// `xmm15`
    Xmm15,
}

impl Xmm {
    /// Every SSE register, in encoding order.
    pub const ALL: [Xmm; 16] = [
        Xmm::Xmm0,
        Xmm::Xmm1,
        Xmm::Xmm2,
        Xmm::Xmm3,
        Xmm::Xmm4,
        Xmm::Xmm5,
        Xmm::Xmm6,
        Xmm::Xmm7,
        Xmm::Xmm8,
        Xmm::Xmm9,
        Xmm::Xmm10,
        Xmm::Xmm11,
        Xmm::Xmm12,
        Xmm::Xmm13,
        Xmm::Xmm14,
        Xmm::Xmm15,
    ];

    /// The 4-bit hardware encoding, `0..16`.
    pub const fn enc(self) -> u8 {
        self as u8
    }

    /// The low three bits of the encoding.
    pub const fn low3(self) -> u8 {
        self as u8 & 7
    }

    /// Whether the encoding's fourth bit is set.
    pub const fn ext(self) -> bool {
        self as u8 >= 8
    }
}

/// A register that can be the index of a SIB byte: any general-purpose
/// register except rsp, whose index encoding means "no index"
/// (Intel SDM Vol. 2A, Table 2-3).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Index(Gpr);

impl Index {
    /// `g` as an index, or `None` for rsp.
    pub const fn new(g: Gpr) -> Option<Index> {
        match g {
            Gpr::Rsp => None,
            _ => Some(Index(g)),
        }
    }

    /// The register.
    pub const fn gpr(self) -> Gpr {
        self.0
    }
}

/// The scale a SIB byte multiplies the index by.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Scale {
    /// `* 1`
    X1 = 0,
    /// `* 2`
    X2 = 1,
    /// `* 4`
    X4 = 2,
    /// `* 8`
    X8 = 3,
}

/// A condition code, numbered by the `tttn` field that `Jcc`, `SETcc`
/// and `CMOVcc` share (Intel SDM Vol. 1, Appendix B).
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Cond {
    /// overflow (OF = 1)
    O = 0,
    /// no overflow (OF = 0)
    No,
    /// below, unsigned `<` (CF = 1)
    B,
    /// above or equal, unsigned `>=` (CF = 0)
    Ae,
    /// equal (ZF = 1)
    E,
    /// not equal (ZF = 0)
    Ne,
    /// below or equal, unsigned `<=` (CF = 1 or ZF = 1)
    Be,
    /// above, unsigned `>` (CF = 0 and ZF = 0)
    A,
    /// sign (SF = 1)
    S,
    /// no sign (SF = 0)
    Ns,
    /// parity even (PF = 1); after `ucomisd`, unordered
    P,
    /// parity odd (PF = 0); after `ucomisd`, ordered
    Np,
    /// less, signed `<` (SF != OF)
    L,
    /// greater or equal, signed `>=` (SF = OF)
    Ge,
    /// less or equal, signed `<=` (ZF = 1 or SF != OF)
    Le,
    /// greater, signed `>` (ZF = 0 and SF = OF)
    G,
}

impl Cond {
    /// The 4-bit `tttn` field.
    pub const fn code(self) -> u8 {
        self as u8
    }

    /// The condition that holds exactly when `self` does not: `tttn`
    /// with its low bit flipped.
    pub const fn negate(self) -> Cond {
        Cond::ALL[(self as u8 ^ 1) as usize]
    }

    /// Every condition, in `tttn` order.
    pub(crate) const ALL: [Cond; 16] = [
        Cond::O,
        Cond::No,
        Cond::B,
        Cond::Ae,
        Cond::E,
        Cond::Ne,
        Cond::Be,
        Cond::A,
        Cond::S,
        Cond::Ns,
        Cond::P,
        Cond::Np,
        Cond::L,
        Cond::Ge,
        Cond::Le,
        Cond::G,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodings_follow_declaration_order() {
        for (i, g) in Gpr::ALL.iter().enumerate() {
            assert_eq!(g.enc() as usize, i);
            assert_eq!(g.low3() as usize, i & 7);
            assert_eq!(g.ext(), i >= 8);
        }
        for (i, x) in Xmm::ALL.iter().enumerate() {
            assert_eq!(x.enc() as usize, i);
            assert_eq!(x.low3() as usize, i & 7);
            assert_eq!(x.ext(), i >= 8);
        }
    }

    #[test]
    fn rsp_is_the_only_register_that_cannot_index() {
        assert_eq!(Index::new(Gpr::Rsp), None);
        for g in Gpr::ALL {
            if g != Gpr::Rsp {
                assert_eq!(Index::new(g).map(Index::gpr), Some(g));
            }
        }
    }

    #[test]
    fn only_spl_bpl_sil_dil_need_rex_as_bytes() {
        let need: [bool; 16] = Gpr::ALL.map(Gpr::byte_needs_rex);
        assert_eq!(need.iter().filter(|&&b| b).count(), 4);
        assert!(need[4] && need[5] && need[6] && need[7]);
    }

    #[test]
    fn condition_codes_and_negation() {
        assert_eq!(Cond::E.code(), 0x4);
        assert_eq!(Cond::G.code(), 0xF);
        assert_eq!(Cond::E.negate(), Cond::Ne);
        assert_eq!(Cond::L.negate(), Cond::Ge);
        assert_eq!(Cond::P.negate(), Cond::Np);
        for c in Cond::ALL {
            assert_eq!(c.negate().negate(), c);
        }
    }
}
