//! The NaN-box encoding of a constant whose `AnySlotTag` is known at
//! compile time: what every instruction set's `BoxAny` emitter loads
//! for a constant operand, in place of a call to
//! `__torajs_anyv_box_from_pair`.

use torajs_abi::nanbox::{VALUE_NULL, VALUE_UNDEFINED, box_bool, box_double};
use torajs_core::ssa::Operand;

pub(crate) const TAG_BOOL: i64 = torajs_abi::AnySlotTag::Bool as i64;
pub(crate) const TAG_INT: i64 = torajs_abi::AnySlotTag::I64 as i64;
pub(crate) const TAG_DOUBLE: i64 = torajs_abi::AnySlotTag::F64 as i64;
pub(crate) const TAG_HEAP: i64 = torajs_abi::AnySlotTag::Heap as i64;

/// `__torajs_anyv_box_from_pair(tag, bits)`, arm for arm.
pub(crate) fn encode_const(tag: i64, bits: i64) -> u64 {
    match tag {
        TAG_BOOL => box_bool(bits != 0),
        TAG_INT => torajs_abi::nanbox::box_i64(bits),
        TAG_DOUBLE => box_double(f64::from_bits(bits as u64)),
        TAG_HEAP if bits != 0 => bits as u64,
        5 => VALUE_UNDEFINED,
        _ => VALUE_NULL,
    }
}

/// The payload bits of a constant operand; `None` for a value.
pub(crate) fn const_payload(op: &Operand) -> Option<i64> {
    match op {
        Operand::ConstI64(c) => Some(*c),
        Operand::ConstI32(c) => Some(*c as i64),
        Operand::ConstBool(b) => Some(*b as i64),
        Operand::ConstPtrNull => Some(0),
        Operand::ConstF64(f) => Some(f.to_bits() as i64),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_abi::nanbox::TAG_TYPE_NUMBER;

    #[test]
    fn constants_encode_like_the_runtime_table() {
        assert_eq!(encode_const(TAG_INT, 7), TAG_TYPE_NUMBER | 7);
        assert_eq!(encode_const(TAG_INT, -1), TAG_TYPE_NUMBER | 0xFFFF_FFFF);
        assert_eq!(
            encode_const(TAG_INT, 1 << 40),
            box_double((1u64 << 40) as f64)
        );
        assert_eq!(encode_const(TAG_HEAP, 0), VALUE_NULL);
        assert_eq!(encode_const(TAG_BOOL, 2), box_bool(true));
        assert_eq!(encode_const(5, 99), VALUE_UNDEFINED);
    }
}
