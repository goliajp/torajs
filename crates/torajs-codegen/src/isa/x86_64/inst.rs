//! One SSA instruction that neither calls nor takes a symbol's address
//! to its x86-64 emitter (those are in call.rs and refs.rs). Vectors
//! and the pin machinery are not covered: [`emit`] answers `false` for
//! them and writes nothing.

use torajs_core::ssa::{BinOp, Function, Inst, InstKind, Operand, Type};
use torajs_x86::Scale;

use super::{box_any, cast, cmp, int, mem, operand, rc};
use crate::isa::Isa;
use crate::regalloc::Assignment;

/// Emits `inst`; `false`, with nothing written, when it is not covered.
pub(super) fn emit<C: Isa>(
    code: &mut Vec<u8>,
    func: &Function,
    inst: &Inst,
    alloc: &Assignment,
) -> bool {
    let r = || {
        inst.result
            .expect("a value-producing instruction has a result")
    };
    match &inst.kind {
        InstKind::BinOp(op @ (BinOp::FAdd | BinOp::FSub | BinOp::FMul | BinOp::FDiv), a, b) => {
            cmp::fp_binop::<C>(code, *op, r(), (a, b), alloc)
        }
        InstKind::BinOp(op, a, b) => int::binop(code, *op, r(), (a, b), alloc),
        InstKind::ICmp(p, a, b) => cmp::icmp(code, *p, r(), (a, b), alloc),
        InstKind::FCmp(p, a, b) => cmp::fcmp::<C>(code, *p, r(), (a, b), alloc),
        InstKind::Select(Type::Vec(_), ..) => return false,
        InstKind::Select(ty, c, a, b) => cmp::select::<C>(code, *ty, r(), (c, a, b), alloc),
        InstKind::Neg(op) => int::neg(code, r(), op, alloc),
        InstKind::Ctpop(op) => int::ctpop(code, r(), op, alloc),
        InstKind::Cttz(op) => int::cttz(code, r(), op, alloc),
        InstKind::Copy(Type::Vec(_), _) => return false,
        InstKind::Copy(Type::F64, op) => operand::move_xmm::<C>(code, r(), op, alloc),
        InstKind::Copy(_, op) | InstKind::PtrToInt(op) | InstKind::IntToPtr(op) => {
            operand::move_gpr(code, r(), op, alloc)
        }
        InstKind::BitCastF64ToI64(op) => cast::f64_bits::<C>(code, r(), op, alloc),
        InstKind::BitCastI64ToF64(op) => cast::bits_f64::<C>(code, r(), op, alloc),
        InstKind::SiToFp(op) => cast::si_to_fp::<C>(code, r(), op, alloc),
        InstKind::FpToSi(op) => cast::fp_to_si::<C>(code, r(), op, alloc),
        InstKind::FpToInt32(op) => cast::fp_to_int32::<C>(code, r(), op, alloc),
        InstKind::ZExtBoolToI64(op) | InstKind::TruncI64ToBool(op) => {
            cast::low_bit(code, r(), op, alloc)
        }
        InstKind::ZExtI32ToI64(op) => cast::zext32(code, r(), op, alloc),
        InstKind::Alloca(_) | InstKind::AllocaBytes(_) => mem::alloca(code, r(), alloc),
        InstKind::Load(Type::Vec(_), ..) => return false,
        InstKind::Load(ty, ptr, off) => mem::load::<C>(code, (*ty, r()), ptr, *off, alloc),
        InstKind::Store(val, ptr, off) => {
            let w32 = match val {
                Operand::ConstI32(_) => true,
                Operand::Value(v) => match func.value_type(*v) {
                    Type::Vec(_) => return false,
                    ty => ty == Type::I32,
                },
                _ => false,
            };
            mem::store::<C>(code, val, (ptr, *off), w32, alloc)
        }
        InstKind::LoadDyn(Type::Vec(_), ..) | InstKind::LoadDynScaled8(Type::Vec(_), ..) => {
            return false;
        }
        InstKind::LoadDyn(ty, base, idx) => {
            mem::load_dyn::<C>(code, (*ty, r()), (base, idx), Scale::X1, alloc)
        }
        InstKind::LoadDynScaled8(ty, base, idx) => {
            mem::load_dyn::<C>(code, (*ty, r()), (base, idx), Scale::X8, alloc)
        }
        InstKind::StoreDyn(val, base, idx) => {
            mem::store_dyn::<C>(code, val, (base, idx), Scale::X1, alloc)
        }
        InstKind::StoreDynScaled8(val, base, idx) => {
            mem::store_dyn::<C>(code, val, (base, idx), Scale::X8, alloc)
        }
        InstKind::LoadU8Dyn(base, idx) => mem::load_narrow(code, r(), (base, idx), false, alloc),
        InstKind::LoadU16Dyn(base, idx) => mem::load_narrow(code, r(), (base, idx), true, alloc),
        InstKind::RcInc(ptr) => rc::inc(code, ptr, alloc),
        InstKind::RcIncAny(v) => rc::inc_any(code, v, alloc),
        InstKind::BoxAny(tag, v) => box_any::emit::<C>(code, func, r(), (*tag, v), alloc),
        // marks the propagating return that ends its block; no code
        InstKind::ThrowSignal => {}
        _ => return false,
    }
    true
}
