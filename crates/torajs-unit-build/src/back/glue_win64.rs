//! [`Glue`] for x86-64 under the Microsoft x64 calling convention: the
//! first four integer arguments in rcx, rdx, r8 and r9, the rest on the
//! stack above a 32-byte home area every caller reserves, and rsp
//! 16-byte aligned at each call. The calls and jumps are `rel32`, as
//! under System V.
//!
//! Every function that moves rsp needs an unwind entry here, and the
//! entry is built from a [`FrameLayout`]; so a glue body that calls
//! opens exactly the frame the compiled code opens for that layout
//! (`push rbp`, `mov rbp, rsp`, `sub rsp, n`) and leaves it by an
//! epilogue the unwinder recognises (`add rsp, n`, `pop rbp`, `ret`).
//! The bodies that do not call leave rsp alone and are leaves.

use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::X86_64Win64;
use torajs_link::symbol::Symbol;
use torajs_x86::Gpr::{R10, Rbp, Rsp};
use torajs_x86::{
    Mem, add_ri, call_rel32, jmp_rel32, mov_mi32, mov_mr, mov_rm, mov_rr, pop_r, push_r, ret,
    sub_ri,
};

use super::glue::{Code, Glue};
use super::glue_x86::{put, put_to};

/// The home area a caller reserves below the stack arguments.
const HOME: u32 = 32;

/// A frame of `carve` bytes below the saved rbp, as the compiled code
/// lays one out under this convention, whose saved xmm registers take
/// 16 bytes each.
const fn framed(carve: u32) -> FrameLayout {
    FrameLayout {
        fpr_save_bytes: 16,
        ..FrameLayout::from_alloca_bytes(carve, true)
    }
}

/// The bytes `frame` carves below the saved rbp.
fn carve(frame: &FrameLayout) -> i32 {
    i32::try_from(frame.frame_size()).expect("a glue frame below 2 GiB")
}

/// `push rbp`, `mov rbp, rsp`, `sub rsp, n`: the prologue of `frame`.
fn open(bytes: &mut Vec<u8>, frame: &FrameLayout) {
    put(bytes, push_r(Rbp));
    put(bytes, mov_rr(Rbp, Rsp));
    put(bytes, sub_ri(Rsp, carve(frame)));
}

/// `add rsp, n`, `pop rbp`, `ret`: the epilogue of `frame`.
fn close(bytes: &mut Vec<u8>, frame: &FrameLayout) {
    put(bytes, add_ri(Rsp, carve(frame)));
    put(bytes, pop_r(Rbp));
    put(bytes, ret());
}

impl Glue for X86_64Win64 {
    /// [`Glue::ENTRY_FRAME`]'s frame, a home area, around one `call`
    /// per callee:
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
    fn entry_wrapper(callees: &[Symbol]) -> Code {
        let mut bytes = Vec::with_capacity(14 + 5 * callees.len());
        let mut relocs = Vec::with_capacity(callees.len());
        open(&mut bytes, &Self::ENTRY_FRAME);
        for callee in callees {
            put_to(&mut bytes, &mut relocs, call_rel32(), callee);
        }
        close(&mut bytes, &Self::ENTRY_FRAME);
        (bytes, relocs)
    }

    /// `jmp <target>`.
    fn tail_jump(target: Symbol) -> Code {
        let (mut bytes, mut relocs) = (Vec::with_capacity(5), Vec::with_capacity(1));
        put_to(&mut bytes, &mut relocs, jmp_rel32(), &target);
        (bytes, relocs)
    }

    /// The fifth and later integer arguments travel on the stack above
    /// the home area, so the stub opens [`Glue::REJECT_FRAME`]'s frame,
    /// copies the fifth and sixth from its caller's frame into its own,
    /// stores the family as the eighth and calls the pad:
    ///
    /// ```text
    ///   push rbp
    ///   mov  rbp, rsp
    ///   sub  rsp, 64
    ///   mov  r10, [rsp+112]       ; the caller's fifth argument
    ///   mov  [rsp+32], r10
    ///   mov  r10, [rsp+120]       ; the caller's sixth argument
    ///   mov  [rsp+40], r10
    ///   mov  qword [rsp+56], fam
    ///   call <pad>
    ///   add  rsp, 64
    ///   pop  rbp
    ///   ret
    /// ```
    ///
    /// The stub is entered with rsp 8 past a 16-byte boundary, so the
    /// push realigns it and the pad is called aligned; rcx, rdx, r8 and
    /// r9 pass through, and r10 is volatile and carries no argument. The
    /// seventh slot, `[rsp+48]`, is one the pad never reads.
    fn reject_stub(fam: u32, pad: &Symbol) -> Code {
        let fam = i32::try_from(fam).expect("a family id fits an imm32");
        let frame = Self::REJECT_FRAME;
        // the caller's stack arguments, past this frame, the saved rbp,
        // the return address and the caller's home area
        let caller = carve(&frame) + 16 + HOME as i32;
        let (mut bytes, mut relocs) = (Vec::with_capacity(52), Vec::with_capacity(1));
        open(&mut bytes, &frame);
        for i in 0..2 {
            put(&mut bytes, mov_rm(R10, Mem::base_disp(Rsp, caller + 8 * i)));
            put(
                &mut bytes,
                mov_mr(Mem::base_disp(Rsp, HOME as i32 + 8 * i), R10),
            );
        }
        put(
            &mut bytes,
            mov_mi32(Mem::base_disp(Rsp, HOME as i32 + 3 * 8), fam),
        );
        put_to(&mut bytes, &mut relocs, call_rel32(), pad);
        close(&mut bytes, &frame);
        (bytes, relocs)
    }

    /// The home area.
    const ENTRY_FRAME: FrameLayout = framed(HOME);

    /// The home area and the pad's fifth to eighth arguments.
    const REJECT_FRAME: FrameLayout = framed(HOME + 4 * 8);

    /// `xor eax, eax` + `ret`.
    const ANSWER_ZERO: &'static [u8] = &[0x31, 0xC0, 0xC3];

    /// `ret`.
    const RETURN: &'static [u8] = &[0xC3];
}

#[cfg(test)]
mod tests {
    use torajs_codegen::unwind::{Prologue, Step};
    use torajs_link::symbol::lt::{CallTarget, Reloc, RelocKind};

    use super::*;

    /// rbp's hardware register number, as an unwind code names it.
    const RBP: u8 = 5;

    fn calls(relocs: &[Reloc]) -> Vec<(u32, &str)> {
        (relocs.iter())
            .map(|r| match &r.kind {
                RelocKind::CallSite {
                    target: CallTarget::Extern(n),
                } => (r.byte_offset, n.spelled()),
                k => panic!("the glue only calls by name, not {k:?}"),
            })
            .collect()
    }

    /// The glue body `bytes` opens `frame` the way the unwind entry
    /// built from `frame` describes: one prologue over the whole body,
    /// `push rbp` (1 byte), `mov rbp, rsp` (3) and `sub rsp, alloc` (4,
    /// alloc below 128). llvm-readobj reads the same from the
    /// `UNWIND_INFO` LLVM MC writes for that text with
    /// `.seh_pushreg rbp` / `.seh_stackalloc`: prolog size 8,
    /// `ALLOC_SMALL` at 8, `PUSH_NONVOL rbp` at 1.
    fn assert_described(bytes: &[u8], frame: &FrameLayout, alloc: u32) {
        let len = u32::try_from(bytes.len()).expect("a short body");
        let want = Prologue {
            begin: 0,
            end: len,
            len: 8,
            steps: vec![(1, Step::Push(RBP)), (8, Step::Alloc(alloc))],
        };
        assert_eq!(X86_64Win64::prologues(frame, len), [want]);
        assert_eq!(
            bytes[..8],
            [0x55, 0x48, 0x89, 0xE5, 0x48, 0x83, 0xEC, alloc as u8]
        );
    }

    // the expected bytes are what LLVM MC 23.1.5
    // (`llvm-mc --triple=x86_64-pc-windows-msvc --show-encoding`, Intel
    // syntax) assembles the listed text into, but for the rel32 fields,
    // which hold -4, the addend each call's relocation is recorded with
    #[test]
    fn the_entry_calls_each_callee_above_a_home_area() {
        let (bytes, relocs) = X86_64Win64::entry_wrapper(&[
            torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("a"),
            torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("b"),
        ]);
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
        assert_described(&bytes, &X86_64Win64::ENTRY_FRAME, 32);
        // the link may swap in the one-call wrapper under the entry's
        // frame, so it opens that frame too
        let (plain, _) = X86_64Win64::entry_wrapper(&[torajs_link::symbol::c_symbol::<
            torajs_link::format::Elf64,
        >("b")]);
        assert_described(&plain, &X86_64Win64::ENTRY_FRAME, 32);
    }

    #[test]
    fn a_tail_jump_is_one_jmp_rel32() {
        let (bytes, relocs) = X86_64Win64::tail_jump(torajs_link::symbol::c_symbol::<
            torajs_link::format::Elf64,
        >("__torajs_free"));
        assert_eq!(bytes, [0xE9, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!(calls(&relocs), [(1, "__torajs_free")]);
    }

    #[test]
    fn a_reject_stub_copies_the_stack_arguments_and_passes_its_family_eighth() {
        let (bytes, relocs) = X86_64Win64::reject_stub(
            65,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(
                "__torajs_dispatch_stub_reject",
            ),
        );
        #[rustfmt::skip]
        let want = [
            0x55,                                           // push rbp
            0x48, 0x89, 0xE5,                               // mov rbp, rsp
            0x48, 0x83, 0xEC, 0x40,                         // sub rsp, 64
            0x4C, 0x8B, 0x54, 0x24, 0x70,                   // mov r10, [rsp+112]
            0x4C, 0x89, 0x54, 0x24, 0x20,                   // mov [rsp+32], r10
            0x4C, 0x8B, 0x54, 0x24, 0x78,                   // mov r10, [rsp+120]
            0x4C, 0x89, 0x54, 0x24, 0x28,                   // mov [rsp+40], r10
            0x48, 0xC7, 0x44, 0x24, 0x38, 0x41, 0, 0, 0,    // mov qword [rsp+56], 65
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,                   // call pad
            0x48, 0x83, 0xC4, 0x40,                         // add rsp, 64
            0x5D,                                           // pop rbp
            0xC3,                                           // ret
        ];
        assert_eq!(bytes, want);
        assert_eq!(calls(&relocs), [(38, "__torajs_dispatch_stub_reject")]);
        assert_described(&bytes, &X86_64Win64::REJECT_FRAME, 64);
    }

    /// The stub is entered 8 past a 16-byte boundary, and the saved rbp
    /// and its frame keep rsp 16-byte aligned at the call. At the pad's
    /// entry the eighth argument is at [rsp+64], past the return
    /// address, the home area and three argument slots, which is the
    /// stub's [rsp+56]; the caller's fifth argument sits past the
    /// stub's frame, the saved rbp, the return address and the home
    /// area, at [rsp+112].
    #[test]
    fn the_reject_frame_keeps_the_call_aligned() {
        let carve = X86_64Win64::REJECT_FRAME.frame_size();
        assert_eq!((8 + 8 + carve) % 16, 0);
        assert_eq!(8 + HOME + 3 * 8, 64);
        assert_eq!(carve + 16 + HOME, 112);
    }
}
