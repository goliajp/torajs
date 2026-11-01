//! The code of the pinned registers ([`super::pin_reg`]): an entry's
//! loads after its prologue, and a `pin_set` into a scalar's register.

use torajs_arr::layout::{ARR_DATA_PTR_OFF, ARR_LEN_OFF};
use torajs_core::ssa::{Operand, PinWord};

use super::operand::materialize_operand_gpr;
use super::pin_reg::{PinRole, home};
use super::write_u32;
use crate::isa::arm64::enc::{ldr_x_imm12, mov_x_reg};
use crate::isa::{Arm64, Isa};
use crate::reg::Gpr;
use crate::regalloc::Assignment;

impl PinRole {
    /// An entry's loads, after the prologue: the field into x28, then
    /// its length into x27 and its data pointer over the field.
    pub(crate) fn emit_entry_loads(self, bytes: &mut Vec<u8>) {
        if let PinRole::Entry(off, _) = self {
            write_u32(bytes, ldr_x_imm12(Arm64::PIN_DATA, Gpr::X0, off));
            write_u32(
                bytes,
                ldr_x_imm12(Arm64::PIN_LEN, Arm64::PIN_DATA, ARR_LEN_OFF as u32),
            );
            write_u32(
                bytes,
                ldr_x_imm12(Arm64::PIN_DATA, Arm64::PIN_DATA, ARR_DATA_PTR_OFF as u32),
            );
        }
    }
}

/// `pin_set <word>, %v`: the value into the scalar's register.
pub(crate) fn emit_pin_set(bytes: &mut Vec<u8>, word: PinWord, v: &Operand, alloc: &Assignment) {
    let home = home::<Arm64>(word);
    let src = materialize_operand_gpr(bytes, v, home, alloc);
    if src != home {
        write_u32(bytes, mov_x_reg(home, src));
    }
}
