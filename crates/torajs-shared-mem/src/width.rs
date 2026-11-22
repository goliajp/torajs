//! Access widths and the arithmetic of the read-modify-write
//! operations, shared by the shared and the unshared branch.

/// The width of one access in bytes: 1, 2, 4 or 8.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Width {
    W1,
    W2,
    W4,
    W8,
}

impl Width {
    /// The width in bytes.
    #[inline]
    pub const fn bytes(self) -> usize {
        match self {
            Width::W1 => 1,
            Width::W2 => 2,
            Width::W4 => 4,
            Width::W8 => 8,
        }
    }

    /// The bits a value of this width occupies in a `u64`.
    #[inline]
    pub const fn mask(self) -> u64 {
        match self {
            Width::W1 => 0xFF,
            Width::W2 => 0xFFFF,
            Width::W4 => 0xFFFF_FFFF,
            Width::W8 => u64::MAX,
        }
    }
}

/// The read-modify-write operations of `Atomics`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RmwOp {
    Add,
    Sub,
    And,
    Or,
    Xor,
    Exchange,
}

/// `bits` cut to `w`: the value a store of that width leaves in memory.
#[inline]
pub const fn truncate(bits: u64, w: Width) -> u64 {
    bits & w.mask()
}

/// The new value `op` computes from the old value and the operand.
/// Addition and subtraction wrap modulo `2^(8w)`; the result is
/// zero-extended.
#[inline]
pub const fn apply(op: RmwOp, old: u64, operand: u64, w: Width) -> u64 {
    let new = match op {
        RmwOp::Add => old.wrapping_add(operand),
        RmwOp::Sub => old.wrapping_sub(operand),
        RmwOp::And => old & operand,
        RmwOp::Or => old | operand,
        RmwOp::Xor => old ^ operand,
        RmwOp::Exchange => operand,
    };
    truncate(new, w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn add_and_sub_wrap_at_each_width() {
        assert_eq!(apply(RmwOp::Add, 0xFF, 1, Width::W1), 0);
        assert_eq!(apply(RmwOp::Sub, 0, 1, Width::W1), 0xFF);
        assert_eq!(apply(RmwOp::Add, 0xFFFF, 1, Width::W2), 0);
        assert_eq!(apply(RmwOp::Sub, 0, 1, Width::W2), 0xFFFF);
        assert_eq!(apply(RmwOp::Add, 0xFFFF_FFFF, 1, Width::W4), 0);
        assert_eq!(apply(RmwOp::Sub, 0, 1, Width::W4), 0xFFFF_FFFF);
        assert_eq!(apply(RmwOp::Add, u64::MAX, 1, Width::W8), 0);
        assert_eq!(apply(RmwOp::Sub, 0, 1, Width::W8), u64::MAX);
    }

    #[test]
    fn bitwise_and_exchange() {
        assert_eq!(apply(RmwOp::And, 0b1100, 0b1010, Width::W1), 0b1000);
        assert_eq!(apply(RmwOp::Or, 0b1100, 0b1010, Width::W1), 0b1110);
        assert_eq!(apply(RmwOp::Xor, 0b1100, 0b1010, Width::W1), 0b0110);
        assert_eq!(apply(RmwOp::Exchange, 0x12, 0x34, Width::W1), 0x34);
        assert_eq!(
            apply(RmwOp::Exchange, 0, 0x1122_3344_5566_7788, Width::W8),
            0x1122_3344_5566_7788
        );
    }

    #[test]
    fn narrow_operands_lose_their_high_bits() {
        assert_eq!(apply(RmwOp::Exchange, 0, 0x1234, Width::W1), 0x34);
        assert_eq!(apply(RmwOp::Or, 0, 0xABCD_1234, Width::W2), 0x1234);
        assert_eq!(apply(RmwOp::Xor, 0, 0x1_0000_0001, Width::W4), 1);
        assert_eq!(apply(RmwOp::Add, 1, 0x100, Width::W1), 1);
        assert_eq!(truncate(u64::MAX, Width::W2), 0xFFFF);
        assert_eq!(truncate(u64::MAX, Width::W8), u64::MAX);
    }

    #[test]
    fn widths_in_bytes() {
        assert_eq!(Width::W1.bytes(), 1);
        assert_eq!(Width::W2.bytes(), 2);
        assert_eq!(Width::W4.bytes(), 4);
        assert_eq!(Width::W8.bytes(), 8);
    }
}
