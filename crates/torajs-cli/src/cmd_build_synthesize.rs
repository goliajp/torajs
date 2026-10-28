//! Hand-rolled entry-point + intrinsic stubs emitted by `tr build` when
//! the NEW pipeline (no LLVM IR backend) needs intrinsics that the
//! LLVM-era pipeline used to inline-emit from `ssa_inkwell` /
//! `obj_builders`. Extracted from `cmd_build.rs` to keep that file under
//! the 500-prod-LOC file-size hard limit (`rules/common/file-size.md`).
//!
//! Three intrinsics live here:
//!
//! - `synthesize_main_argv_wrapper` — `_main` wrapper that selects
//!   default-NaN mode and calls `___torajs_argv_init` before user
//!   main.
//! - `synthesize_obj_drop_sized` — `___torajs_obj_drop_sized` tail-call
//!   to `___torajs_free`.
//! - `synthesize_obj_alloc` — `___torajs_obj_alloc` tail-call to
//!   `___torajs_malloc`.
//!
//! The two entry symbol names (`_main` / `_main_user`) also live here
//! since they identify the entry pair this module emits. `cmd_build`
//! re-imports them via `pub(crate)` for `LinkConfig.entry` and the
//! user-main rename pass.

use torajs_codegen::CompiledFunction;
use torajs_codegen::enc::{
    add_imm, b_imm26, bl_imm26, mrs_fpcr, msr_fpcr, orr_imm_bit, ret as enc_ret, str_x_imm12,
};
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::reg::Gpr;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_link::format::ObjectFormat;

/// Mach-O `MH_EXECUTE` entry-point symbol. ld64 / dyld both look up
/// `_main` (with the Apple Silicon underscore prefix); ssa_lower
/// emits the synthesized top-level wrapper as `"main"` so we rename
/// after compile to land at the right name in `LinkConfig.entry`.
pub(crate) const ENTRY_SYM: &str = "_main";

/// Renamed user-main sym — the `__torajs_main_entry` wrapper below
/// occupies the real `_main` symbol so it can run argv-init before
/// jumping to the user main body. Mirrors the LLVM-era
/// `ssa_inkwell::lower.rs` inserting a `__torajs_argv_init(argc,
/// argv, envp)` call at the top of `main`'s entry block.
pub(crate) const USER_MAIN_SYM: &str = "_main_user";

/// FPCR.DN (bit 25) — "default NaN" mode. With it clear, an AArch64
/// FP operation with a NaN operand returns *that operand's payload*
/// (ARM ARM A1.4.5), which is how the F64 `undefined` sentinel
/// (`ssa_lower_undef_f64_source::F64_UNDEF_SENTINEL_BITS`, a quiet NaN
/// with a chosen payload) came back out of `xs[oob] * 2` bit-for-bit
/// intact and made a plain `NaN` answer `undefined`.
///
/// The whole sentinel design rests on "no arithmetic ever produces
/// these bits". This bit is what makes that true instead of assumed:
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

/// `mrs x16, fpcr` / `orr x16, x16, #1<<25` / `msr fpcr, x16` — the
/// [`FPCR_DN_BIT`] prelude, emitted at the very top of `_main`
/// before the frame is built. X16 (IP0) is dead at kernel entry (only
/// x0..x2 carry argc/argv/envp) and the window holds no branch, so
/// the linker-veneer hazard that keeps IP0 out of the allocator
/// cannot apply here.
fn push_fpcr_default_nan(bytes: &mut Vec<u8>) {
    bytes.extend_from_slice(&mrs_fpcr(Gpr::X16).to_le_bytes());
    bytes.extend_from_slice(&orr_imm_bit(Gpr::X16, Gpr::X16, FPCR_DN_BIT).to_le_bytes());
    bytes.extend_from_slice(&msr_fpcr(Gpr::X16).to_le_bytes());
}

/// SD-4c gap2 — wrapper that occupies `_main` and forwards the
/// kernel-supplied `(argc=x0, argv=x1, envp=x2)` triple to
/// `__torajs_argv_init` before invoking the user main body.
///
/// r498: `init_argv = false` (no user reloc touches the
/// `__torajs_process_*` family — the only readers of the captured
/// argc/argv/envp globals, and `process` is a compiler-resolved
/// namespace with no runtime object to reach them dynamically)
/// emits the wrapper without the init call, so the whole
/// torajs-process member (argv registry + its Mutex machinery)
/// drops out of the artifact. Mirrors
/// `ssa_inkwell::lower.rs`'s entry-block call insertion, but at the
/// raw ARM64 level since the NEW pipeline has no LLVM IR backend.
///
/// The wrapper preserves x0..x2 across the init call by storing
/// them on stack and restoring before the user-main BL. Strictly
/// speaking only argv (x1) + envp (x2) need preservation post-init
/// since user main takes no args; we save all three for symmetry
/// and future-proofing. AAPCS64 §6.4 requires 16-byte sp alignment,
/// so the frame is 48 bytes (3 × 16 = 48, holding x29/x30 + the
/// saved triple).
///
/// ARM64 body (12 inst × 4 = 48 bytes):
///   mrs  x16, fpcr               ; default-NaN mode, once per
///   orr  x16, x16, #1<<25        ; program (see FPCR_DN_BIT)
///   msr  fpcr, x16
///   stp  x29, x30, [sp, #-48]!   ; save fp/lr + alloca 48 bytes
///   mov  x29, sp
///   str  x0,        [sp, #16]    ; preserve argc + argv (unused
///   str  x1,        [sp, #24]    ; post-init, kept for clarity)
///   str  x2,        [sp, #32]    ; preserve envp (unused post-init)
///   bl   ___torajs_argv_init     ; argc/argv/envp already in x0..2
///   bl   __main_user             ; user main(), returns i32 in x0
///   ldp  x29, x30, [sp], #48     ; restore fp/lr + free frame
///   ret
pub(crate) fn synthesize_main_argv_wrapper<F: ObjectFormat>(init_argv: bool) -> CompiledFunction {
    if !init_argv {
        return synthesize_main_plain_wrapper();
    }
    let mut bytes = Vec::with_capacity(60);
    push_fpcr_default_nan(&mut bytes);
    // stp x29, x30, [sp, #-48]!  — pre-index frame allocation
    //   encoding: 0xA9BD7BFD = stp x29, x30, [sp, #-48]!
    //   immediate field = (-48 / 8) as 7-bit signed = -6 = 0x7A
    //   full word: 1010 1001 1011 1010 0111 1011 1111 1101 = 0xA9BA7BFD
    // Easier to hand-pick the matching pre-index pattern. Use enc::
    // stp_pre_index when available; otherwise inline the constant.
    bytes.extend_from_slice(
        &torajs_codegen::enc::stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -48).to_le_bytes(),
    );
    // mov x29, sp  =  add x29, sp, #0
    bytes.extend_from_slice(&add_imm(Gpr::X29, Gpr::SP, 0).to_le_bytes());
    // str x0, [sp, #16]  / str x1, [sp, #24]
    bytes.extend_from_slice(&str_x_imm12(Gpr::X0, Gpr::SP, 16).to_le_bytes());
    bytes.extend_from_slice(&str_x_imm12(Gpr::X1, Gpr::SP, 24).to_le_bytes());
    // str x2, [sp, #32]
    bytes.extend_from_slice(&str_x_imm12(Gpr::X2, Gpr::SP, 32).to_le_bytes());
    // bl __torajs_argv_init (args already in x0/x1/x2 from dyld)
    let argv_init_bl_off = bytes.len() as u32;
    bytes.extend_from_slice(&bl_imm26(0).to_le_bytes());
    // bl _main_user (no args; returns i32 in x0)
    let user_main_bl_off = bytes.len() as u32;
    bytes.extend_from_slice(&bl_imm26(0).to_le_bytes());
    // ldp x29, x30, [sp], #48  — post-index frame release
    bytes.extend_from_slice(
        &torajs_codegen::enc::ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 48).to_le_bytes(),
    );
    // ret x30
    bytes.extend_from_slice(&enc_ret(Gpr::X30).to_le_bytes());
    CompiledFunction {
        name: ENTRY_SYM.to_string(),
        bytes,
        relocs: vec![
            Reloc {
                byte_offset: argv_init_bl_off,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern([F::SYMBOL_PREFIX, "__torajs_argv_init"].concat()),
                },
            },
            Reloc {
                byte_offset: user_main_bl_off,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(USER_MAIN_SYM.into()),
                },
            },
        ],
        // The wrapper saves its own fp/lr inline; the frame layout is
        // a hand-built stp/ldp pair, not the standard leaf prologue.
        // Mark as `leaf_no_spill` so codegen's epilogue emit doesn't
        // try to wrap this fn — it's already complete.
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// The `init_argv = false` shape of the `_main` wrapper: no
/// argc/argv/envp preservation, no init call — just the AAPCS64
/// frame around the user-main BL, still behind the default-NaN
/// prelude (8 inst × 4 = 32 bytes):
///   mrs  x16, fpcr
///   orr  x16, x16, #1<<25
///   msr  fpcr, x16
///   stp  x29, x30, [sp, #-16]!
///   mov  x29, sp
///   bl   __main_user
///   ldp  x29, x30, [sp], #16
///   ret
fn synthesize_main_plain_wrapper() -> CompiledFunction {
    let mut bytes = Vec::with_capacity(32);
    push_fpcr_default_nan(&mut bytes);
    bytes.extend_from_slice(
        &torajs_codegen::enc::stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16).to_le_bytes(),
    );
    bytes.extend_from_slice(&add_imm(Gpr::X29, Gpr::SP, 0).to_le_bytes());
    let user_main_bl_off = bytes.len() as u32;
    bytes.extend_from_slice(&bl_imm26(0).to_le_bytes());
    bytes.extend_from_slice(
        &torajs_codegen::enc::ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16).to_le_bytes(),
    );
    bytes.extend_from_slice(&enc_ret(Gpr::X30).to_le_bytes());
    CompiledFunction {
        name: ENTRY_SYM.to_string(),
        bytes,
        relocs: vec![Reloc {
            byte_offset: user_main_bl_off,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(USER_MAIN_SYM.into()),
            },
        }],
        // Same hand-built frame rationale as the argv shape above.
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// `__torajs_obj_drop_sized(ptr, size) -> void` — the sized free of
/// an object cell. Every cell `___torajs_obj_alloc` hands out is a
/// bare mmalloc block (no size header in front of it), so the size
/// the lowering already carries as a constant is what the allocator
/// needs back; the runtime-side frees of the same cells recover it
/// from the class layout table or the cell's own tag.
///
/// ARM64 body:
///   `B ___torajs_free`   ; tail call — x0 = ptr, x1 = size are
///                         ; already in the right registers.
pub(crate) fn synthesize_obj_drop_sized<F: ObjectFormat>() -> CompiledFunction {
    let mut bytes = Vec::with_capacity(4);
    let reloc_offset = bytes.len() as u32;
    bytes.extend_from_slice(&b_imm26(0).to_le_bytes());
    CompiledFunction {
        name: [F::SYMBOL_PREFIX, "__torajs_obj_drop_sized"].concat(),
        bytes,
        relocs: vec![Reloc {
            byte_offset: reloc_offset,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern([F::SYMBOL_PREFIX, "__torajs_free"].concat()),
            },
        }],
        frame: FrameLayout::leaf_no_spill(),
        exported: true,
    }
}

/// `__torajs_obj_alloc(size) -> ptr` — the sized allocation of an
/// object cell: a bare mmalloc block of exactly `size` bytes, freed
/// back through `__torajs_obj_drop_sized` with the same constant.
///
/// ARM64 body:
///   `B ___torajs_malloc`  ; tail call — x0 = size is already in the
///                          ; right register, return ptr in x0 flows
///                          ; straight back to the caller.
pub(crate) fn synthesize_obj_alloc<F: ObjectFormat>() -> CompiledFunction {
    let mut bytes = Vec::with_capacity(4);
    let reloc_offset = bytes.len() as u32;
    bytes.extend_from_slice(&b_imm26(0).to_le_bytes());
    CompiledFunction {
        name: [F::SYMBOL_PREFIX, "__torajs_obj_alloc"].concat(),
        bytes,
        relocs: vec![Reloc {
            byte_offset: reloc_offset,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern([F::SYMBOL_PREFIX, "__torajs_malloc"].concat()),
            },
        }],
        frame: FrameLayout::leaf_no_spill(),
        exported: true,
    }
}
