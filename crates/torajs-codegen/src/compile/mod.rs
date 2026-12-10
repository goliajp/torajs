//! Function-level compile driver.
//!
//! Allocates registers for one `torajs_core::ssa::Function`, plans
//! what its code needs (fusions, landing copies, pinned and throw
//! registers, sibling calls, inline sites) and hands the function to
//! the target's `Isa::emit_function` for the byte stream and its
//! `Reloc` descriptors; the AArch64 emitters live in `crate::isa::arm64`.
//!
//! S1 baseline test (`fn one_plus_two() -> i64 { 1 + 2 }`) lives here
//! in `mod tests` because it's a driver-level acceptance test, not
//! tied to any one InstKind family.

pub(crate) mod arr_push;
pub(crate) mod brfuse;
pub(crate) mod cell;
pub(crate) mod fusions;
pub(crate) mod global_access;
mod in_module;
pub(crate) mod inline_sites;
pub(crate) mod landing;
pub(crate) mod loop_ranges;
pub(crate) mod low32;
pub(crate) mod pin_reg;
pub(crate) mod sibcall;
mod sibcall_escape;
mod sibcall_pops;
mod sibcall_shape;
mod sibcall_slots;
pub(crate) mod str_append;
pub(crate) mod substr_drop;
pub(crate) mod terminator_plan;
mod throw_probe;
pub(crate) mod throw_reg;
mod throw_reg_lax;
pub(crate) mod throw_reg_zero;

#[cfg(test)]
mod pin_reg_tests;
#[cfg(test)]
pub(crate) mod test_fixtures;
#[cfg(test)]
mod throw_reg_tests;

use core::convert::Infallible;

use torajs_core::ssa::Function;

use crate::frame::FrameLayout;
use crate::isa::Isa;
use crate::regalloc::Assignment;
use crate::reloc::Reloc;

pub use cell::CellOps;
pub(crate) use in_module::ParamTypes;
#[cfg(test)]
pub(crate) use in_module::compile_function_at;
pub(crate) use in_module::compile_function_at_with_loops;
#[cfg(test)]
pub(crate) use in_module::compile_with_role;
pub use in_module::{ModuleFacts, WithLoops};
pub use inline_sites::{InlineSites, LOOKED_UP_BY_NAME};
pub(crate) use loop_ranges::EmittedBody;
pub use str_append::StrAppendLit;

/// Output of `compile_function` — raw aarch64 bytes + per-function
/// reloc table, ready to hand off to torajs-obj (#7).
#[derive(Debug, Clone)]
pub struct CompiledFunction<D = String, T = String> {
    pub name: D,
    pub bytes: Vec<u8>,
    pub relocs: Vec<Reloc<T>>,
    pub frame: FrameLayout,
    /// The link keeps this function whatever the program references,
    /// and a runtime reference to its name lands on it: a definition
    /// standing in for one of the runtime's own (a dispatch stub, the
    /// object allocator hooks), or one that exists only to keep what
    /// it calls linked. Every other function belongs to the program
    /// alone and lives only while the program reaches it.
    pub exported: bool,
}

pub type AsmFunction = CompiledFunction<String, crate::reloc::CodeRef>;

/// A compiled module function still carries its SSA identity and spelling.
#[derive(Debug, Clone)]
pub struct FnName {
    pub id: torajs_core::ssa::FuncId,
    pub name: String,
}

pub type ModuleFunction = CompiledFunction<FnName, crate::reloc::CodeRef>;

impl<D, T> CompiledFunction<D, T> {
    pub fn map_name<N>(self, map: impl FnOnce(D) -> N) -> CompiledFunction<N, T> {
        CompiledFunction {
            name: map(self.name),
            bytes: self.bytes,
            relocs: self.relocs,
            frame: self.frame,
            exported: self.exported,
        }
    }

    pub fn map_symbols<U>(self, mut map: impl FnMut(T) -> U) -> CompiledFunction<D, U> {
        CompiledFunction {
            name: self.name,
            bytes: self.bytes,
            relocs: self
                .relocs
                .into_iter()
                .map(|reloc| reloc.map_symbol(&mut map))
                .collect(),
            frame: self.frame,
            exported: self.exported,
        }
    }
}

/// Compile one SSA Function to aarch64 bytes — convenience wrapper
/// over [`compile_function_with`] that uses the Linear Scan
/// allocator (LS-4 cut-over from trivial).
///
/// Test convenience: callers without a module's cross-fn sig table
/// pass nothing. Production builds must use
/// [`compile_function_in`] so call sites can coerce f64 args
/// flowing into i64 params (substr / parseInt-with-fractional-radix
/// etc.); without that table, mismatched-type Calls silently send
/// the raw f64 bits into the int reg lane.
pub(crate) fn compile_function<I: Isa<Unsupported = Infallible>>(func: &Function) -> AsmFunction {
    compile_function_in::<I>(func, &ModuleFacts::default())
}

/// [`compile_function`] with the module's facts, for a function
/// outside the module's call graph (no throw register role).
pub(crate) fn compile_function_in<I: Isa<Unsupported = Infallible>>(
    func: &Function,
    facts: &ModuleFacts,
) -> AsmFunction {
    compile_function_with::<I>(
        func,
        crate::linear_scan::allocate_linear_scan_with::<I>(func, facts.inline),
        facts,
    )
}

/// Compile one SSA Function to aarch64 bytes using a pre-computed
/// register assignment.
pub(crate) fn compile_function_with<I: Isa<Unsupported = Infallible>>(
    func: &Function,
    alloc: Assignment,
    facts: &ModuleFacts,
) -> AsmFunction {
    let Ok((compiled, _)) =
        in_module::compile_with_role::<I>(func, alloc, facts, Default::default());
    compiled
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::isa::Arm64;
    use crate::reg::Gpr;
    use test_fixtures::{build_one_plus_two, words_to_le_bytes};

    /// S1 acceptance — `fn one_plus_two() -> i64 { 1 + 2 }` shape
    /// compiles end-to-end to the hand-encoded 12-byte reference
    /// (Round 5 popcount branch/const attack: the const RHS takes
    /// the ADD-imm12 form instead of a MOVZ + register ADD):
    ///
    /// ```text
    ///   MOVZ x9, #1       0xD2800029
    ///   ADD x0, x9, #2    0x91000920
    ///   RET               0xD65F03C0
    /// ```
    #[test]
    fn one_plus_two_byte_equal_reference() {
        let func = build_one_plus_two();
        let compiled = compile_function::<Arm64>(&func);

        let expected = words_to_le_bytes(&[0xD280_0029, 0x9100_0920, 0xD65F_03C0]);
        assert_eq!(
            compiled.bytes, expected,
            "byte stream mismatch — expected {expected:02X?}, got {:02X?}",
            compiled.bytes
        );
        assert_eq!(compiled.name, "one_plus_two");
        assert!(compiled.relocs.is_empty(), "S1 has no relocs");
        assert!(
            compiled.frame.is_trivial(),
            "leaf fn must have trivial frame"
        );
    }

    #[test]
    fn one_plus_two_emits_exactly_12_bytes() {
        let func = build_one_plus_two();
        let compiled = compile_function::<Arm64>(&func);
        assert_eq!(compiled.bytes.len(), 12, "3 instructions × 4 bytes");
    }

    // --- S5: terminator + multi-block branch layout ---

    /// `fn unreachable_fn() { unreachable }` — single block, single
    /// BRK #0xFD instruction. Trivial frame.
    #[test]
    fn unreachable_terminator_emits_brk() {
        use torajs_core::ssa::{Block, BlockId, Function, Terminator, Type};
        let func = Function {
            name: "unreachable_fn".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: Vec::new(),
            blocks: vec![Block {
                id: BlockId(0),
                insts: Vec::new(),
                term: Terminator::Unreachable,
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let compiled = compile_function::<Arm64>(&func);
        let expected = words_to_le_bytes(&[crate::isa::arm64::enc::brk_imm16(0xFD)]);
        assert_eq!(compiled.bytes, expected);
    }

    /// `fn br_to_block1() -> i64 { block0: B block1; block1: ret 1 }` —
    /// two blocks, B in block 0 forward-branches to block 1.
    #[test]
    fn br_forward_to_next_block_byte_equal() {
        use torajs_core::ssa::{
            Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
        };

        let v0 = ValueId(0);
        let func = Function {
            name: "br_to_block1".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            }],
            blocks: vec![
                Block {
                    id: BlockId(0),
                    insts: Vec::new(),
                    term: Terminator::Br(BlockId(1)),
                },
                Block {
                    id: BlockId(1),
                    insts: vec![Inst {
                        result: Some(v0),
                        kind: InstKind::ZExtBoolToI64(Operand::ConstBool(true)),
                        origin: None,
                    }],
                    term: Terminator::Ret(Some(Operand::Value(v0))),
                },
            ],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let compiled = compile_function::<Arm64>(&func);

        // block 0 @ 0:  (B elided — block 1 is the fall-through)
        // block 1 @ 0:  MOVZ x9, #1
        //               AND  x0, x9, #1
        //               RET
        let expected = words_to_le_bytes(&[
            crate::isa::arm64::enc::movz_imm(Gpr::X9, 1, 0),
            crate::isa::arm64::enc::and_imm_one(Gpr::X0, Gpr::X9),
            crate::isa::arm64::enc::ret(Gpr::X30),
        ]);
        assert_eq!(
            compiled.bytes, expected,
            "br_to_block1: expected {expected:02X?}, got {:02X?}",
            compiled.bytes
        );
    }

    /// `fn cond_branch() -> i64 { CondBr(true, then=block1, else=block2) ... }` —
    /// 3-block fixture verifying CondBr's CBNZ+B emit pair and the
    /// 2-fixup patching pass.
    #[test]
    fn cond_branch_three_block_byte_equal() {
        use torajs_core::ssa::{
            Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId, ValueInfo,
        };

        let v1 = ValueId(0);
        let v2 = ValueId(1);
        let func = Function {
            name: "cond_branch".into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![
                ValueInfo {
                    ty: Type::I64,
                    name: Some("v1".into()),
                },
                ValueInfo {
                    ty: Type::I64,
                    name: Some("v2".into()),
                },
            ],
            blocks: vec![
                Block {
                    id: BlockId(0),
                    insts: Vec::new(),
                    term: Terminator::CondBr {
                        cond: Operand::ConstBool(true),
                        then_blk: BlockId(1),
                        else_blk: BlockId(2),
                    },
                },
                Block {
                    id: BlockId(1),
                    insts: vec![Inst {
                        result: Some(v1),
                        kind: InstKind::ZExtBoolToI64(Operand::ConstBool(true)),
                        origin: None,
                    }],
                    term: Terminator::Ret(Some(Operand::Value(v1))),
                },
                Block {
                    id: BlockId(2),
                    insts: vec![Inst {
                        result: Some(v2),
                        kind: InstKind::ZExtBoolToI64(Operand::ConstBool(false)),
                        origin: None,
                    }],
                    term: Terminator::Ret(Some(Operand::Value(v2))),
                },
            ],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let compiled = compile_function::<Arm64>(&func);

        // block 0 @ 0:  MOVZ x9, #1            (materialize cond=true)
        //               CBZ  x9, +28           (layout flip: then is
        //                                       the fall-through, so
        //                                       branch the inverse to
        //                                       else=block2 @ 32)
        // block 1 @ 8:  MOVZ x9, #1
        //               AND  x0, x9, #1
        //               RET
        //         @ 20: NOP ×3                 (block 2 follows a RET:
        //                                       pad to a 16-byte boundary)
        // block 2 @ 32: MOVZ x9, #0
        //               AND  x0, x9, #1
        //               RET
        let expected = words_to_le_bytes(&[
            crate::isa::arm64::enc::movz_imm(Gpr::X9, 1, 0),
            crate::isa::arm64::enc::cbz_x(Gpr::X9, 28),
            crate::isa::arm64::enc::movz_imm(Gpr::X9, 1, 0),
            crate::isa::arm64::enc::and_imm_one(Gpr::X0, Gpr::X9),
            crate::isa::arm64::enc::ret(Gpr::X30),
            crate::isa::arm64::enc::nop(),
            crate::isa::arm64::enc::nop(),
            crate::isa::arm64::enc::nop(),
            crate::isa::arm64::enc::movz_imm(Gpr::X9, 0, 0),
            crate::isa::arm64::enc::and_imm_one(Gpr::X0, Gpr::X9),
            crate::isa::arm64::enc::ret(Gpr::X30),
        ]);
        assert_eq!(
            compiled.bytes, expected,
            "cond_branch: expected {expected:02X?}, got {:02X?}",
            compiled.bytes
        );
    }

    // ---- LS-3 end-to-end spill integration ----

    /// Compile a 12-live-values function under the Linear Scan
    /// allocator (NOT trivial — trivial would panic on pool
    /// exhaustion). The emitted byte stream must:
    ///   - prologue carves a frame ≥ 16 bytes for spill slots,
    ///   - contain at least one STR + at least one LDR against SP
    ///     (the spilled value's def write-back + its later use load),
    ///   - epilogue releases the same frame size,
    ///   - end with RET.
    ///
    /// This is the headline acceptance test for LS-3: it proves the
    /// def-side `def_gpr` + write_def_spill_gpr machinery and the
    /// operand-side LDR-from-spill machinery wire up correctly when
    /// the allocator actually issues a SpillGpr.
    #[test]
    fn ls_spill_end_to_end_byte_stream_has_str_and_ldr() {
        use crate::isa::arm64::enc;
        use crate::linear_scan::allocate_linear_scan;
        use crate::test_support::call_to;
        use torajs_core::ssa::{
            BinOp, Block, BlockId, FuncId, Function, Inst, InstKind, Operand, Terminator, Type,
            ValueId, ValueInfo,
        };

        let f0 = FuncId(0);
        let mut values = Vec::new();
        let mut insts = Vec::new();
        for i in 0..12 {
            values.push(ValueInfo {
                ty: Type::I64,
                name: Some(format!("v{i}")),
            });
            insts.push(Inst {
                result: Some(ValueId(i as u32)),
                kind: call_to(f0, Vec::new()),
                origin: None,
            });
        }
        let mut acc = Operand::Value(ValueId(0));
        for i in 1..12 {
            let nv = ValueId(12 + i as u32 - 1);
            values.push(ValueInfo {
                ty: Type::I64,
                name: Some(format!("a{i}")),
            });
            insts.push(Inst {
                result: Some(nv),
                kind: InstKind::BinOp(BinOp::Add, acc, Operand::Value(ValueId(i as u32))),
                origin: None,
            });
            acc = Operand::Value(nv);
        }
        let func = Function {
            name: "twelve_live_spill".into(),
            params: Vec::new(),
            ret: Type::I64,
            values,
            blocks: vec![Block {
                id: BlockId(0),
                insts,
                term: Terminator::Ret(Some(acc)),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        };
        let alloc = allocate_linear_scan::<Arm64>(&func);
        assert!(
            alloc.total_spill_bytes > 0,
            "fixture must overflow pool — got {} spill bytes",
            alloc.total_spill_bytes
        );

        let compiled = compile_function_with::<Arm64>(&func, alloc, &ModuleFacts::default());

        // Frame carves 16-rounded (alloca + spill) and saves FP/LR.
        assert!(
            !compiled.frame.is_trivial(),
            "spill must produce non-trivial frame"
        );
        assert!(compiled.frame.uses_calls);
        assert!(
            compiled.frame.alloca_bytes >= 16,
            "spill region must be ≥ 16 bytes (one 16-aligned slot pair)"
        );

        // Decode the byte stream, count STR/LDR against SP (imm12
        // variant). Each spilled SSA value contributes at least one
        // STR (def write-back) and one LDR (final-use read). For
        // OP_SCRATCH_RESULT_GPR (X12) writes/reads we expect Rn=SP.
        let mut str_to_sp = 0;
        let mut ldr_from_sp = 0;
        for chunk in compiled.bytes.as_chunks::<4>().0 {
            let w = u32::from_le_bytes(*chunk);
            if (w & 0xFFC0_03E0) == (enc::str_x_imm12(Gpr::X12, Gpr::SP, 0) & 0xFFC0_03E0)
                && ((w >> 5) & 0x1F) == 31
            {
                str_to_sp += 1;
            }
            if (w & 0xFFC0_03E0) == (enc::ldr_x_imm12(Gpr::X9, Gpr::SP, 0) & 0xFFC0_03E0)
                && ((w >> 5) & 0x1F) == 31
            {
                ldr_from_sp += 1;
            }
        }
        // Each STR also pattern-matches LDR (different opc bit) so
        // the masks need to be distinct. Use the raw base words:
        // STR Xn, [SP, #imm] base = 0xF900_0000 with Rn=31 → bits
        // 31..22 = 1111100100, Rn @ bits 9..5 = 11111. LDR same with
        // bit 22 set: base = 0xF940_0000.
        let mut strs = 0;
        let mut ldrs = 0;
        for chunk in compiled.bytes.as_chunks::<4>().0 {
            let w = u32::from_le_bytes(*chunk);
            let rn = (w >> 5) & 0x1F;
            if rn != 31 {
                continue;
            }
            if (w & 0xFFC0_0000) == 0xF900_0000 {
                strs += 1;
            }
            if (w & 0xFFC0_0000) == 0xF940_0000 {
                ldrs += 1;
            }
        }
        // Sanity: the brittle approximate counts above can stay as
        // debug aids but the substantive assertion uses the precise
        // base-word match.
        let _ = (str_to_sp, ldr_from_sp);
        assert!(strs >= 1, "spilled defs must emit STR [SP, #off]");
        assert!(ldrs >= 1, "spilled uses must emit LDR [SP, #off]");

        // Last word is RET.
        let last_word = u32::from_le_bytes(
            compiled.bytes[compiled.bytes.len() - 4..]
                .try_into()
                .unwrap(),
        );
        assert_eq!(last_word, enc::ret(Gpr::X30), "function must end with RET");
    }
}
