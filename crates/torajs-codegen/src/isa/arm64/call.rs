//! Call lowering — emit BL with a CallSite reloc and arrange args /
//! return value per AAPCS64.
//!
//! S4-A scope: `InstKind::Call(FuncId, args)` with int-shaped args
//! only (each loaded into x0..x7 by simple MOV reg-reg). The BL
//! instruction is emitted with byte_offset=0; torajs-link (#8) patches
//! the real displacement after symbol resolution.
//!
//! S4-C adds `InstKind::CallIndirect(SigId, fn_ptr, args)`: the fn
//! pointer Operand materializes into a GPR scratch (or comes from
//! an SSA Value's assigned register), and the call uses BLR Xn
//! instead of BL. No reloc is needed — the address is dynamic.
//!
//! Limitations still pending S4-D / S5+:
//!   - FP args (need v0..v7 via FMOV).
//!   - > 8 int args (stack-pass per AAPCS64 §5.4.2).
//!   - Caller-saved registers live across a call (need spill+reload).

use torajs_core::ssa::{FuncId, Inst, Operand, SigId, Type};

use super::call_args::pass_args;
use super::operand::materialize_operand_gpr;
use super::{OP_SCRATCH_LHS, write_u32};
use crate::isa::arm64::enc::{bl_imm26, blr_reg, mov_d_reg, mov_x_reg};
use crate::isa::{Arm64, Isa};
use crate::reg::{Fpr, Gpr, Reg};
use crate::regalloc::Assignment;
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};

/// Emit a direct call: arg setup + `BL #0` + post-call ret-register
/// move (if the allocator placed the result somewhere other than x0).
///
/// Records a `Reloc::CallSite { target_func }` so torajs-link can
/// fix up the 26-bit branch displacement after symbol resolution.
/// `pops` is the stack slots the callee releases itself
/// (isa/arm64/pop.rs): the `BL` then goes past its C entry, and is
/// followed by taking the area back.
pub fn emit_call(
    bytes: &mut Vec<u8>,
    relocs: &mut Vec<Reloc>,
    inst: &Inst,
    target_func: FuncId,
    args: &[Operand],
    alloc: &Assignment,
    (param_types, pops): (Option<&[Type]>, u32),
) {
    pass_args(bytes, (args, 0), alloc, param_types);

    // Record reloc for the BL site, then emit BL with displacement=0.
    let bl_byte_offset = bytes.len() as u32;
    relocs.push(Reloc {
        byte_offset: bl_byte_offset,
        kind: RelocKind::CallSite {
            target: CallTarget::Func(target_func),
        },
    });
    // past the C entry of a callee that releases its own
    if pops > 0 {
        write_u32(bytes, bl_imm26(super::pop::to_body(pops)));
        // before anything addresses this frame off sp
        super::pop::give_back(bytes, pops);
    } else {
        write_u32(bytes, bl_imm26(0));
    }

    // After BL, the AAPCS64 ret value is in X0 (int / ptr) or V0 (f64).
    // If the allocator placed the Call's result elsewhere, MOV/FMOV
    // it across — see `route_call_ret`.
    if let Some(result_vid) = inst.result {
        route_call_ret(bytes, alloc, result_vid);
    }
}

/// Emit an indirect call: arg setup + `BLR Xn` + post-call ret-
/// register move. No reloc — the target address is in `Xn` at
/// runtime, not a link-time-resolved symbol.
///
/// `_sig_id` is reserved for the future ABI-by-signature dispatch
/// (e.g. fp args via v0..v7); S4-C only handles int args via x0..x7
/// like `emit_call`.
pub fn emit_call_indirect(
    bytes: &mut Vec<u8>,
    inst: &Inst,
    _sig_id: SigId,
    fn_ptr: &Operand,
    args: &[Operand],
    alloc: &Assignment,
) {
    // Arg setup first so the fn_ptr scratch isn't overwritten by an
    // arg materialization. The fn_ptr is materialized last and
    // therefore lives in OP_SCRATCH_LHS or its assigned register.
    //
    // SigId-driven param-type coercion is not yet threaded for
    // CallIndirect (param_types: None below) — the surface S4-C
    // exercises (closure dispatch in typed form) hasn't surfaced an
    // f64-into-i64 mismatch yet. When it does, plumb `module.sigs[
    // sig_id.0]` here the same way `ModuleFacts` carries fn_sigs
    // for direct Calls.
    // A fn pointer living in an argument register would be overwritten
    // by the argument setup: park it first.
    let parked = match fn_ptr {
        Operand::Value(v) if alloc.contains(*v) => match alloc.of(*v) {
            Reg::Gpr(g) if Arm64::ARG.contains(&g) => {
                write_u32(bytes, mov_x_reg(Gpr::X12, g));
                Some(Gpr::X12)
            }
            _ => None,
        },
        _ => None,
    };
    pass_args(bytes, (args, 0), alloc, None);

    let fn_ptr_reg =
        parked.unwrap_or_else(|| materialize_operand_gpr(bytes, fn_ptr, OP_SCRATCH_LHS, alloc));
    write_u32(bytes, blr_reg(fn_ptr_reg));

    if let Some(result_vid) = inst.result {
        route_call_ret(bytes, alloc, result_vid);
    }
}

/// Route the post-call return value to wherever the allocator placed
/// the SSA result. Per AAPCS64 §6.4.1 int / ptr returns live in X0,
/// f64 returns in V0 (D0):
///
///   - `Reg::Gpr(X0)`: no-op.
///   - `Reg::Gpr(other)`: MOV other, X0.
///   - `Reg::SpillGpr(off)`: STR X0, [SP, #off].
///   - `Reg::Fpr(V0)`: no-op.
///   - `Reg::Fpr(other)`: FMOV other, V0 (D-form).
///   - `Reg::SpillFpr(off)`: STR D0, [SP, #off].
///
/// X0 / V0 are the AAPCS64 caller-saved ret slots so a direct
/// STR from them needs no scratch detour.
fn route_call_ret(bytes: &mut Vec<u8>, alloc: &Assignment, result_vid: torajs_core::ssa::ValueId) {
    match alloc.of(result_vid) {
        Reg::Gpr(Gpr::X0) => {}
        Reg::Gpr(dst) => write_u32(bytes, mov_x_reg(dst, Gpr::X0)),
        Reg::SpillGpr(off) => super::slot::sp_str_x(bytes, Gpr::X0, off),
        Reg::Fpr(Fpr::V0) => {}
        Reg::Fpr(dst) => write_u32(bytes, mov_d_reg(dst, Fpr::V0)),
        Reg::SpillFpr(off) => super::slot::sp_str_d(bytes, Fpr::V0, off),
    }
}

#[cfg(test)]
mod tests {
    use super::super::compile_function;
    use super::super::test_fixtures::words_to_le_bytes;
    use crate::isa::Arm64;
    use crate::isa::arm64::enc;
    use crate::reg::Gpr;
    use crate::reloc::{CallTarget, RelocKind};
    use crate::test_support::{call_through, call_to};
    use torajs_core::ssa::{
        Block, BlockId, FuncId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId,
        ValueInfo,
    };

    /// S4-A acceptance — minimal call shape:
    ///
    /// ```text
    /// fn caller() -> i64 {
    ///     foo()
    /// }
    /// ```
    ///
    /// Allocator gives v0 (Call result, also ret) → x0, so no post-
    /// call MOV is needed. FrameLayout sees `has_calls=true` with
    /// `alloca_bytes=0`, so the prologue is STP+MOV (no SUB) and the
    /// epilogue is LDP (no ADD).
    ///
    /// Expected 6-instruction sequence:
    ///
    /// ```text
    ///   prologue:
    ///     STP x29, x30, [SP, #-16]!
    ///     MOV x29, sp
    ///   body:
    ///     BL #0                    (with CallSite reloc at offset 8)
    ///   epilogue:
    ///     LDP x29, x30, [SP], #16
    ///     RET
    /// ```
    #[test]
    fn caller_calls_foo_byte_equal_and_records_reloc() {
        let v0 = ValueId(0);
        let foo_id = FuncId(42);
        let func = Function {
            name: "caller".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            }],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![Inst {
                    result: Some(v0),
                    kind: call_to(foo_id, Vec::new()),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v0))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let compiled = compile_function::<Arm64>(&func);

        let expected = words_to_le_bytes(&[
            enc::stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
            enc::add_imm(Gpr::X29, Gpr::SP, 0),
            enc::bl_imm26(0),
            enc::ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16),
            enc::ret(Gpr::X30),
        ]);
        assert_eq!(
            compiled.bytes, expected,
            "caller_calls_foo: expected {expected:02X?}, got {:02X?}",
            compiled.bytes
        );
        assert_eq!(compiled.bytes.len(), 20, "5 inst × 4 bytes");

        // BL site lives immediately after the 2-inst prologue at byte
        // offset 8.
        assert_eq!(compiled.relocs.len(), 1, "exactly one CallSite reloc");
        let reloc = &compiled.relocs[0];
        assert_eq!(reloc.byte_offset, 8);
        match &reloc.kind {
            RelocKind::CallSite {
                target: CallTarget::Func(target_func),
            } => {
                assert_eq!(*target_func, foo_id);
            }
            other => panic!("expected CallSite/Func, got {other:?}"),
        }

        // Frame: uses_calls=true, alloca_bytes=0 → not trivial.
        assert!(!compiled.frame.is_trivial());
        assert_eq!(compiled.frame.alloca_bytes, 0);
        assert!(compiled.frame.uses_calls);
    }

    /// S4-C acceptance — `fn caller() -> i64 { (*foo_ptr)() }` via
    /// CallIndirect. Allocator gives v0 (GlobalRef result, Ptr) → X13
    /// scratch; v1 (CallIndirect result, I64 ret) → X0.
    ///
    /// Expected sequence:
    ///
    /// ```text
    ///   STP x29, x30, [SP, #-16]!
    ///   MOV x29, sp
    ///   ADRP x13, page(foo_ptr)     (Page21 reloc at 8)
    ///   ADD  x13, x13, #pageoff(.)  (PageOff12 reloc at 12)
    ///   BLR  x13                    (indirect call)
    ///   LDP x29, x30, [SP], #16
    ///   RET
    /// ```
    #[test]
    fn caller_calls_indirect_via_globalref_byte_equal() {
        use torajs_core::ssa::SigId;

        let v0 = ValueId(0); // GlobalRef("foo_ptr") result → X13
        let v1 = ValueId(1); // CallIndirect result, ret → X0
        let func = Function {
            name: "caller_indirect".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![
                ValueInfo {
                    ty: Type::Ptr,
                    name: Some("v0".into()),
                },
                ValueInfo {
                    ty: Type::I64,
                    name: Some("v1".into()),
                },
            ],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![
                    Inst {
                        result: Some(v0),
                        kind: InstKind::GlobalRef(torajs_core::ssa::GlobalTarget::Data(
                            "foo_ptr".to_string(),
                        )),
                        origin: None,
                    },
                    Inst {
                        result: Some(v1),
                        kind: call_through(SigId(0), Operand::Value(v0), Vec::new()),
                        origin: None,
                    },
                ],
                term: Terminator::Ret(Some(Operand::Value(v1))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let compiled = compile_function::<Arm64>(&func);

        let expected = words_to_le_bytes(&[
            enc::stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16),
            enc::add_imm(Gpr::X29, Gpr::SP, 0),
            enc::adrp(Gpr::X13, 0),
            enc::add_imm(Gpr::X13, Gpr::X13, 0),
            enc::blr_reg(Gpr::X13),
            enc::ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16),
            enc::ret(Gpr::X30),
        ]);
        assert_eq!(
            compiled.bytes, expected,
            "caller_indirect: expected {expected:02X?}, got {:02X?}",
            compiled.bytes
        );
        assert_eq!(compiled.bytes.len(), 28, "7 inst × 4 bytes");

        // Two relocs (Page21 + PageOff12) from the GlobalRef; the BLR
        // itself doesn't reloc.
        assert_eq!(compiled.relocs.len(), 2);
        match &compiled.relocs[0].kind {
            RelocKind::Page21 { target_sym } => assert_eq!(target_sym.legacy_name(), "foo_ptr"),
            other => panic!("expected Page21, got {other:?}"),
        }
        match &compiled.relocs[1].kind {
            RelocKind::PageOff12 { target_sym } => assert_eq!(target_sym.legacy_name(), "foo_ptr"),
            other => panic!("expected PageOff12, got {other:?}"),
        }

        // Frame: uses_calls (BLR sets x30 too).
        assert!(!compiled.frame.is_trivial());
        assert!(compiled.frame.uses_calls);
    }
}
