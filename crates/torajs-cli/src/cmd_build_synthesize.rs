//! Hand-rolled entry-point + intrinsic stubs emitted by `tr build`
//! directly as machine code, for intrinsics that have no SSA-level
//! body. Kept apart from `cmd_build.rs` so that file stays under 500
//! lines.
//!
//! Three intrinsics live here:
//!
//! - `synthesize_main_argv_wrapper` — `_main` wrapper that selects
//!   default-NaN mode and calls `___torajs_argv_init` before user
//!   main; `entry_site` lets the link swap in the wrapper without
//!   that call when nothing reads what it captures.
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
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::arm64::enc::{
    add_imm, b_imm26, bl_imm26, ldp_post_index, mrs_fpcr, msr_fpcr, orr_imm_bit, ret as enc_ret,
    stp_pre_index,
};
use torajs_codegen::reg::Gpr;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_link::format::{ObjectFormat, names_macho, respell_all};
use torajs_link::link_config::{ElidableSite, Guard, SiteShape};

/// Mach-O `MH_EXECUTE` entry-point symbol. ld64 / dyld both look up
/// `_main` (with the Apple Silicon underscore prefix); ssa_lower
/// emits the synthesized top-level wrapper as `"main"` so we rename
/// after compile to land at the right name in `LinkConfig.entry`.
pub(crate) const ENTRY_SYM: &str = "_main";

/// Renamed user-main sym — the `__torajs_main_entry` wrapper below
/// occupies the real `_main` symbol so it can run argv-init before
/// jumping to the user main body: a `__torajs_argv_init(argc,
/// argv, envp)` call ahead of the user `main`'s entry block.
pub(crate) const USER_MAIN_SYM: &str = "_main_user";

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

/// The readers of what `__torajs_argv_init` captures, in Mach-O's
/// spelling: `process.argv`, `process.env.NAME`, the runtime's own
/// raw lookup (the Date local-time accessors read `TZ` through it,
/// reachable by dynamic dispatch with no call in the user code to
/// show it) and the census dump of the entry clock. Each is a
/// torajs-process entry the other crates reach by symbol, and the
/// captured statics are read nowhere else.
const CAPTURE_READERS: [&str; 4] = [
    "___torajs_process_argv",
    "___torajs_process_getenv",
    "___torajs_env_lookup_raw",
    "___torajs_process_census_dump",
];

/// The `_main` the link judges: the capturing wrapper stays exactly
/// when a reader of the capture is live with the capture assumed
/// away; otherwise the plain wrapper takes its place, so a program
/// that never reads its environment runs no instruction for it.
/// `None` when a user fn calls a reader itself: the capture stays,
/// and the judgment needs no round to find that out.
pub(crate) fn entry_site(p: &str, funcs: &[CompiledFunction]) -> Option<ElidableSite> {
    let mut readers = CAPTURE_READERS.to_vec();
    if cfg!(torajs_census) {
        // the census dump may be inlined into the exit every program ends in
        readers.push("___torajs_process_exit");
    }
    let called = |f: &CompiledFunction| {
        f.relocs.iter().any(|r| match &r.kind {
            RelocKind::CallSite {
                target: CallTarget::Extern(name),
            } => names_macho(p, name, &readers),
            _ => false,
        })
    };
    if funcs.iter().filter(|f| !f.bytes.is_empty()).any(called) {
        return None;
    }
    let plain = synthesize_main_plain_wrapper();
    Some(ElidableSite {
        func: ENTRY_SYM.to_string(),
        guard: Guard::Symbols(respell_all(p, &readers)),
        shape: SiteShape::Body {
            bytes: plain.bytes,
            relocs: plain.relocs,
        },
    })
}

/// SD-4c gap2 — wrapper that occupies `_main` and forwards the
/// kernel-supplied `(argc=x0, argv=x1, envp=x2)` triple to
/// `__torajs_argv_init` before invoking the user main body, which
/// takes no arguments. AAPCS64 §6.4 keeps sp 16-byte aligned.
/// Emitted at the raw ARM64 level.
///
/// ARM64 body (9 inst × 4 = 36 bytes):
///   mrs  x16, fpcr               ; default-NaN mode, once per
///   orr  x16, x16, #1<<25        ; program (see FPCR_DN_BIT)
///   msr  fpcr, x16
///   stp  x29, x30, [sp, #-16]!
///   mov  x29, sp
///   bl   ___torajs_argv_init     ; argc/argv/envp already in x0..2
///   bl   __main_user             ; user main(), returns i32 in x0
///   ldp  x29, x30, [sp], #16
///   ret
pub(crate) fn synthesize_main_argv_wrapper<F: ObjectFormat>() -> CompiledFunction {
    let mut bytes = Vec::with_capacity(36);
    push_fpcr_default_nan(&mut bytes);
    bytes.extend_from_slice(&stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16).to_le_bytes());
    bytes.extend_from_slice(&add_imm(Gpr::X29, Gpr::SP, 0).to_le_bytes());
    let argv_init_bl_off = bytes.len() as u32;
    bytes.extend_from_slice(&bl_imm26(0).to_le_bytes());
    let user_main_bl_off = bytes.len() as u32;
    bytes.extend_from_slice(&bl_imm26(0).to_le_bytes());
    bytes.extend_from_slice(&ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16).to_le_bytes());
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

/// The `_main` wrapper without the capture: just the AAPCS64 frame
/// around the user-main BL, still behind the default-NaN prelude
/// (8 inst × 4 = 32 bytes):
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
    bytes.extend_from_slice(&stp_pre_index(Gpr::X29, Gpr::X30, Gpr::SP, -16).to_le_bytes());
    bytes.extend_from_slice(&add_imm(Gpr::X29, Gpr::SP, 0).to_le_bytes());
    let user_main_bl_off = bytes.len() as u32;
    bytes.extend_from_slice(&bl_imm26(0).to_le_bytes());
    bytes.extend_from_slice(&ldp_post_index(Gpr::X29, Gpr::X30, Gpr::SP, 16).to_le_bytes());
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
        // Same hand-built frame rationale as the capturing shape above.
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

#[cfg(test)]
mod tests {
    use super::*;
    use torajs_link::format::MachO;

    fn calls(f: &CompiledFunction) -> Vec<&str> {
        f.relocs
            .iter()
            .map(|r| match &r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Extern(n),
                } => n.as_str(),
                _ => panic!("the wrappers only call by name"),
            })
            .collect()
    }

    #[test]
    fn the_entry_site_swaps_in_the_plain_wrapper() {
        let argv = synthesize_main_argv_wrapper::<MachO>();
        assert_eq!(argv.bytes.len(), 36);
        assert_eq!(calls(&argv), ["___torajs_argv_init", USER_MAIN_SYM]);
        let user = CompiledFunction {
            name: USER_MAIN_SYM.into(),
            bytes: vec![0; 4],
            relocs: vec![Reloc {
                byte_offset: 0,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern("___torajs_print_i64".into()),
                },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        let site = entry_site("_", &[user.clone(), argv.clone()]).expect("offered");
        assert_eq!(site.func, ENTRY_SYM);
        assert_eq!(
            site.guard.to_string(),
            "syms:___torajs_process_argv|___torajs_process_getenv|\
             ___torajs_env_lookup_raw|___torajs_process_census_dump"
        );
        let SiteShape::Body { bytes, relocs } = &site.shape else {
            panic!("the entry site is a body");
        };
        assert_eq!(bytes.len(), 32);
        assert_eq!(bytes[..20], argv.bytes[..20], "same prelude and frame");
        assert_eq!(relocs.len(), 1);
        assert_eq!(relocs[0].byte_offset, 20);
        let elf = entry_site("", &[user.clone()]).expect("offered");
        assert!(
            elf.guard
                .to_string()
                .starts_with("syms:__torajs_process_argv|")
        );
        // a user fn that reads argv itself keeps the capture unjudged
        let mut reader = user;
        reader.relocs[0].kind = RelocKind::CallSite {
            target: CallTarget::Extern("___torajs_process_argv".into()),
        };
        assert!(entry_site("_", &[reader.clone()]).is_none());
        reader.bytes.clear();
        assert!(
            entry_site("_", &[reader]).is_some(),
            "a stripped fn calls nothing"
        );
    }
}
