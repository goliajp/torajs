//! [`Glue`] for x86-64 under the Microsoft x64 calling convention: the
//! first four integer arguments in rcx, rdx, r8 and r9, the rest on the
//! stack above a 32-byte home area every caller reserves, and rsp
//! 16-byte aligned at each call. The calls and jumps are `rel32`, as
//! under System V.

use torajs_codegen::isa::X86_64Win64;
use torajs_x86::Gpr::{R10, Rbp, Rsp};
use torajs_x86::{
    Mem, add_ri, call_rel32, jmp_rel32, mov_mi32, mov_mr, mov_rm, mov_rr, pop_r, push_r, ret,
    sub_ri,
};

use crate::cmd_build_glue::{Code, Glue};
use crate::cmd_build_glue_x86::{put, put_to};

/// The home area a caller reserves below the stack arguments.
const HOME: i32 = 32;

/// The frame a reject stub opens: the home area, the pad's fifth to
/// eighth arguments, and the 8 bytes that realign rsp.
const REJECT_FRAME: i32 = HOME + 4 * 8 + 8;

impl Glue for X86_64Win64 {
    /// A frame-pointer frame with a home area around one `call` per
    /// callee:
    ///
    /// ```text
    ///   push rbp
    ///   mov  rbp, rsp
    ///   sub  rsp, 32
    ///   call <callee>             ; once per callee
    ///   add  rsp, 32
    ///   pop  rbp
    ///   ret
    /// ```
    ///
    /// The start code calls the entry with rsp 16-byte aligned, so the
    /// push and the home area leave it aligned for each call; rcx, rdx
    /// and r8 (argc, argv, envp) are untouched.
    fn entry_wrapper(callees: &[String]) -> Code {
        let mut bytes = Vec::with_capacity(14 + 5 * callees.len());
        let mut relocs = Vec::with_capacity(callees.len());
        put(&mut bytes, push_r(Rbp));
        put(&mut bytes, mov_rr(Rbp, Rsp));
        put(&mut bytes, sub_ri(Rsp, HOME));
        for callee in callees {
            put_to(&mut bytes, &mut relocs, call_rel32(), callee);
        }
        put(&mut bytes, add_ri(Rsp, HOME));
        put(&mut bytes, pop_r(Rbp));
        put(&mut bytes, ret());
        (bytes, relocs)
    }

    /// `jmp <target>`.
    fn tail_jump(target: String) -> Code {
        let (mut bytes, mut relocs) = (Vec::with_capacity(5), Vec::with_capacity(1));
        put_to(&mut bytes, &mut relocs, jmp_rel32(), &target);
        (bytes, relocs)
    }

    /// The fifth and later integer arguments travel on the stack above
    /// the home area, so the stub opens a frame, copies the fifth and
    /// sixth from its caller's frame into its own, stores the family as
    /// the eighth and calls the pad:
    ///
    /// ```text
    ///   sub  rsp, 72
    ///   mov  r10, [rsp+112]       ; the caller's fifth argument
    ///   mov  [rsp+32], r10
    ///   mov  r10, [rsp+120]       ; the caller's sixth argument
    ///   mov  [rsp+40], r10
    ///   mov  qword [rsp+56], fam
    ///   call <pad>
    ///   add  rsp, 72
    ///   ret
    /// ```
    ///
    /// The stub is entered with rsp 8 past a 16-byte boundary, so the
    /// pad is called aligned; rcx, rdx, r8 and r9 pass through, and r10
    /// is volatile and carries no argument. The seventh slot,
    /// `[rsp+48]`, is one the pad never reads.
    fn reject_stub(fam: u32, pad: &str) -> Code {
        let fam = i32::try_from(fam).expect("a family id fits an imm32");
        // the caller's stack arguments, past this frame and the return
        // address
        let caller = REJECT_FRAME + 8 + HOME;
        let (mut bytes, mut relocs) = (Vec::with_capacity(48), Vec::with_capacity(1));
        put(&mut bytes, sub_ri(Rsp, REJECT_FRAME));
        for i in 0..2 {
            put(&mut bytes, mov_rm(R10, Mem::base_disp(Rsp, caller + 8 * i)));
            put(&mut bytes, mov_mr(Mem::base_disp(Rsp, HOME + 8 * i), R10));
        }
        put(&mut bytes, mov_mi32(Mem::base_disp(Rsp, HOME + 3 * 8), fam));
        put_to(&mut bytes, &mut relocs, call_rel32(), pad);
        put(&mut bytes, add_ri(Rsp, REJECT_FRAME));
        put(&mut bytes, ret());
        (bytes, relocs)
    }

    /// `xor eax, eax` + `ret`.
    const ANSWER_ZERO: &'static [u8] = &[0x31, 0xC0, 0xC3];

    /// `ret`.
    const RETURN: &'static [u8] = &[0xC3];
}

#[cfg(test)]
mod tests {
    use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};

    use super::*;

    fn calls(relocs: &[Reloc]) -> Vec<(u32, &str)> {
        (relocs.iter())
            .map(|r| match &r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Extern(n),
                } => (r.byte_offset, n.as_str()),
                k => panic!("the glue only calls by name, not {k:?}"),
            })
            .collect()
    }

    // the expected bytes are what GNU as (`as --64`, Intel syntax)
    // assembles the listed text into
    #[test]
    fn the_entry_calls_each_callee_above_a_home_area() {
        let (bytes, relocs) = X86_64Win64::entry_wrapper(&["a".into(), "b".into()]);
        #[rustfmt::skip]
        let want = [
            0x55,                                // push rbp
            0x48, 0x89, 0xE5,                    // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x20,              // sub rsp, 32
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,        // call a
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,        // call b
            0x48, 0x83, 0xC4, 0x20,              // add rsp, 32
            0x5D,                                // pop rbp
            0xC3,                                // ret
        ];
        assert_eq!(bytes, want);
        assert_eq!(calls(&relocs), [(9, "a"), (14, "b")]);
    }

    #[test]
    fn a_tail_jump_is_one_jmp_rel32() {
        let (bytes, relocs) = X86_64Win64::tail_jump("__torajs_free".into());
        assert_eq!(bytes, [0xE9, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!(calls(&relocs), [(1, "__torajs_free")]);
    }

    #[test]
    fn a_reject_stub_copies_the_stack_arguments_and_passes_its_family_eighth() {
        let (bytes, relocs) = X86_64Win64::reject_stub(65, "__torajs_dispatch_stub_reject");
        #[rustfmt::skip]
        let want = [
            0x48, 0x83, 0xEC, 0x48,                         // sub rsp, 72
            0x4C, 0x8B, 0x54, 0x24, 0x70,                   // mov r10, [rsp+112]
            0x4C, 0x89, 0x54, 0x24, 0x20,                   // mov [rsp+32], r10
            0x4C, 0x8B, 0x54, 0x24, 0x78,                   // mov r10, [rsp+120]
            0x4C, 0x89, 0x54, 0x24, 0x28,                   // mov [rsp+40], r10
            0x48, 0xC7, 0x44, 0x24, 0x38, 0x41, 0, 0, 0,    // mov qword [rsp+56], 65
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,                   // call pad
            0x48, 0x83, 0xC4, 0x48,                         // add rsp, 72
            0xC3,                                           // ret
        ];
        assert_eq!(bytes, want);
        assert_eq!(calls(&relocs), [(34, "__torajs_dispatch_stub_reject")]);
    }

    /// At the pad's entry the eighth argument is at [rsp+64], past the
    /// return address, the home area and three argument slots; the
    /// stub's frame keeps rsp 16-byte aligned at the call.
    #[test]
    fn the_reject_frame_keeps_the_call_aligned() {
        assert_eq!((REJECT_FRAME + 8) % 16, 0);
        assert_eq!(8 + HOME + 3 * 8, 64);
    }
}
