//! The machine code `tr build` writes by hand rather than compiles from
//! SSA, per instruction set: the program entry around the user main,
//! the tail jumps of the object allocator hooks, and the stubs that
//! stand in for a judged-away runtime entry. Each one's callers
//! (`cmd_build_synthesize`, `cmd_build_dispatch_stubs`,
//! `cmd_build_elide`) choose what it calls and under which name; the
//! instruction set chooses only the bytes and where their relocations
//! sit.

use torajs_codegen::isa::Arm64;
use torajs_codegen::isa::arm64::enc::{
    add_imm, b_imm26, bl_imm26, ldp_post_index, mrs_fpcr, msr_fpcr, orr_imm_bit, ret, stp_pre_index,
};
use torajs_codegen::reg::Gpr;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};

/// A body and the relocations in it.
pub(crate) type Code = (Vec<u8>, Vec<Reloc>);

/// The hand-written code of one instruction set.
pub(crate) trait Glue {
    /// The program entry: a frame around one call to each of `callees`
    /// in turn. The first finds the entry's own integer arguments
    /// (argc, argv, envp) unchanged, and the entry answers what the last
    /// one answers.
    fn entry_wrapper(callees: &[String]) -> Code;

    /// A jump to `target` that leaves the integer argument registers,
    /// the stack and the return address as the caller left them.
    fn tail_jump(target: String) -> Code;

    /// A stub that enters `pad` with its first six integer arguments
    /// unchanged and `fam` as its eighth, and answers what `pad`
    /// answers.
    fn reject_stub(fam: u32, pad: String) -> Code;

    /// A body that answers 0.
    const ANSWER_ZERO: &'static [u8];

    /// A body that returns at once.
    const RETURN: &'static [u8];
}

/// A call to the symbol `name` whose field is at `at`.
pub(crate) fn call_to(at: usize, name: &str) -> Reloc {
    Reloc {
        byte_offset: u32::try_from(at).expect("a stub below 4 GiB"),
        kind: RelocKind::CallSite {
            target: CallTarget::Extern(name.to_string()),
        },
    }
}

/// FPCR.DN (bit 25) — "default NaN" mode. With it clear, an AArch64
/// FP operation with a NaN operand returns *that operand's payload*
/// (ARM ARM A1.4.5), which is how the F64 `undefined` sentinel
/// (`ssa_lower_undef_f64_source::F64_UNDEF_SENTINEL_BITS`, once a quiet
/// NaN with a chosen payload) came back out of `xs[oob] * 2` bit-for-bit
/// intact and made a plain `NaN` answer `undefined`.
///
/// The whole sentinel design rests on "no arithmetic ever produces
/// these bits". The sentinel is now a signaling NaN, which arithmetic
/// on every target quiets; this bit is the AArch64 strengthening:
/// with DN set, every FP operation that returns a NaN returns the
/// default quiet NaN `0x7ff8_0000_0000_0000`, whatever its operands
/// wore. Measured on the target, not inferred — under DN, `s + 1.0`,
/// `s * 2.0`, `s - s`, `s / 2.0`, `sqrt(s)` and `fmod(s, 2.0)` all
/// hand back the default pattern; without it, all six return the
/// sentinel. FNEG and FABS are the two that still carry it through,
/// and ARM ARM C6.2.104/C6.2.106 say so: they are sign-bit writes,
/// not arithmetic.
///
/// Legal for the language: ECMAScript has one NaN value, and the bit
/// pattern is observable only through a TypedArray or DataView,
/// where the spec explicitly lets an implementation substitute any
/// NaN it likes (§6.1.6.1, SetValueInBuffer). V8 meets the same
/// hazard from the other side, canonicalising every double on the
/// way into a double-backed array; selecting the mode costs nothing
/// per operation instead of one instruction per store.
///
/// Set once here, at the single choke point both `tr build` and
/// `tr run` pass through, in the three instructions below. FPCR is
/// per-thread, so a future worker thread has to do the same on its
/// own entry.
const FPCR_DN_BIT: u32 = 25;

fn word(bytes: &mut Vec<u8>, w: u32) {
    bytes.extend_from_slice(&w.to_le_bytes());
}

impl Glue for Arm64 {
    /// The [`FPCR_DN_BIT`] prelude, then the AAPCS64 frame (§6.4 keeps
    /// sp 16-byte aligned) around one BL per callee:
    ///
    /// ```text
    ///   mrs  x16, fpcr
    ///   orr  x16, x16, #1<<25
    ///   msr  fpcr, x16
    ///   stp  x29, x30, [sp, #-16]!
    ///   mov  x29, sp
    ///   bl   <callee>             ; once per callee
    ///   ldp  x29, x30, [sp], #16
    ///   ret
    /// ```
    ///
    /// X16 (IP0) is dead at kernel entry (only x0..x2 carry argc / argv
    /// / envp) and the prelude holds no branch, so the linker-veneer
    /// hazard that keeps IP0 out of the allocator cannot apply there.
    fn entry_wrapper(callees: &[String]) -> Code {
        let mut bytes = Vec::with_capacity(28 + 4 * callees.len());
        word(&mut bytes, mrs_fpcr(Gpr::X16));
        word(&mut bytes, orr_imm_bit(Gpr::X16, Gpr::X16, FPCR_DN_BIT));
        word(&mut bytes, msr_fpcr(Gpr::X16));
        word(&mut bytes, stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16));
        word(&mut bytes, add_imm(Gpr::X29, Gpr::SP, 0));
        let mut relocs = Vec::with_capacity(callees.len());
        for callee in callees {
            relocs.push(call_to(bytes.len(), callee));
            word(&mut bytes, bl_imm26(0));
        }
        word(&mut bytes, ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16));
        word(&mut bytes, ret(Gpr::X30));
        (bytes, relocs)
    }

    /// `b <target>`.
    fn tail_jump(target: String) -> Code {
        (b_imm26(0).to_le_bytes().to_vec(), vec![call_to(0, &target)])
    }

    /// `movz x7, #fam` (the eighth C-ABI argument register) + a bare
    /// `b` whose BRANCH26 reloc the link patches into `pad`; x0-x5 pass
    /// through untouched.
    fn reject_stub(fam: u32, pad: String) -> Code {
        let movz: u32 = 0xD280_0000 | (fam << 5) | 7;
        let mut bytes = movz.to_le_bytes().to_vec();
        bytes.extend_from_slice(&[0x00, 0x00, 0x00, 0x14]);
        (bytes, vec![call_to(4, &pad)])
    }

    /// `movz x0, #0` + `ret`.
    const ANSWER_ZERO: &'static [u8] = &torajs_link::isa_arm64::ANSWER_ZERO_STUB;

    /// `ret` (x30).
    const RETURN: &'static [u8] = &[0xC0, 0x03, 0x5F, 0xD6];
}
