//! `_start` of a static x86-64 Linux executable. The kernel enters it
//! as the System V x86-64 psABI §3.4.1 writes the initial process
//! stack: `argc` at `rsp`, `argv` right after, `envp` after argv's
//! null, the auxiliary vector after envp's, rsp 16-byte aligned, and
//! no thread pointer. It does what the AArch64 one does
//! ([`super::start`]): it ends the frame-pointer chain the runtime
//! walks, keeps the auxiliary vector's address where the runtime's
//! `getauxval` reads it, points `fs` at the thread control block the
//! link laid out right after the main thread's thread-local block
//! (TLS variant II; the block's first word holds its own address, the
//! word a `mov reg, fs:0` reads), calls every constructor in list
//! order, hands argc/argv/envp to the entry function and leaves
//! through `exit_group` with what it returned. Every address it loads
//! is below 4 GiB, so a 32-bit `mov` holds it.
//!
//! ```text
//!   xor  ebp, ebp
//!   mov  r12, [rsp]              ; argc
//!   lea  r13, [rsp+8]            ; argv
//!   lea  r14, [r13+r12*8+8]      ; envp
//!   mov  rax, r14
//! 1:mov  rcx, [rax]
//!   add  rax, 8
//!   test rcx, rcx
//!   jne  1b                      ; rax: the auxiliary vector
//!   mov  ecx, auxv_word
//!   mov  [rcx], rax
//!   mov  esi, tcb
//!   mov  [rsi], rsi
//!   mov  edi, 0x1002             ; ARCH_SET_FS
//!   mov  eax, 158                ; arch_prctl
//!   syscall
//!   and  rsp, -16
//!   mov  ebx, ctors_start
//!   mov  r15d, ctors_end
//! 2:cmp  rbx, r15
//!   jae  3f
//!   mov  rax, [rbx]
//!   add  rbx, 8
//!   call rax
//!   jmp  2b
//! 3:mov  rdi, r12
//!   mov  rsi, r13
//!   mov  rdx, r14
//!   call <entry>
//!   mov  edi, eax
//!   mov  eax, 231                ; exit_group
//!   syscall
//! ```

use torajs_x86::Gpr::{R12, R13, R14, R15, Rax, Rbp, Rbx, Rcx, Rdi, Rdx, Rsi, Rsp};
use torajs_x86::{
    Cond, Index, Insn, Mem, Scale, add_ri, and_ri, call_r, call_rel32, cmp_rr, jcc_rel8, jmp_rel8,
    lea_rm, mov_mr, mov_rm, mov_rr, mov32_ri, mov32_rr, patch_rel32, syscall, test_rr, xor32_rr,
};

use super::start::StartAt;

/// `arch_prctl(2)`'s code that sets the `fs` base.
const ARCH_SET_FS: u32 = 0x1002;
/// `arch_prctl(2)` on x86-64 Linux.
const SYS_ARCH_PRCTL: u32 = 158;
/// `exit_group(2)` on x86-64 Linux.
const SYS_EXIT_GROUP: u32 = 231;

/// Byte size of the bytes [`start_bytes`] returns.
pub const START_SIZE: u64 = 113;

/// `a`, an address of the executable, as a 32-bit immediate.
fn low(a: u64) -> u32 {
    u32::try_from(a).expect("a static executable sits below 4 GiB")
}

/// The instructions of `_start` at `at.start`.
pub fn start_bytes(at: StartAt) -> Vec<u8> {
    let mut code = Vec::with_capacity(START_SIZE as usize);
    let c = &mut code;
    let argc_x8 = Index::new(R12).expect("r12 can index");
    put(c, xor32_rr(Rbp, Rbp));
    put(c, mov_rm(R12, Mem::base(Rsp)));
    put(c, lea_rm(R13, Mem::base_disp(Rsp, 8)));
    put(c, lea_rm(R14, Mem::base_index(R13, argc_x8, Scale::X8, 8)));
    let scan = put(c, mov_rr(Rax, R14));
    put(c, mov_rm(Rcx, Mem::base(Rax)));
    put(c, add_ri(Rax, 8));
    let jne = put(c, test_rr(Rcx, Rcx));
    put(c, jcc_rel8(Cond::Ne, back(scan, jne)));
    put(c, mov32_ri(Rcx, low(at.auxv)));
    put(c, mov_mr(Mem::base(Rcx), Rax));
    put(c, mov32_ri(Rsi, low(at.tcb)));
    put(c, mov_mr(Mem::base(Rsi), Rsi));
    put(c, mov32_ri(Rdi, ARCH_SET_FS));
    put(c, mov32_ri(Rax, SYS_ARCH_PRCTL));
    put(c, syscall());
    put(c, and_ri(Rsp, -16));
    put(c, mov32_ri(Rbx, low(at.ctors.0)));
    let top = put(c, mov32_ri(R15, low(at.ctors.1)));
    put(c, cmp_rr(Rbx, R15));
    let body = [mov_rm(Rax, Mem::base(Rbx)), add_ri(Rbx, 8), call_r(Rax)];
    // the body and the 2-byte jump back
    let skip = body.iter().map(Insn::len).sum::<usize>() + 2;
    put(c, jcc_rel8(Cond::Ae, skip as i8));
    let mut jmp = 0;
    for i in body {
        jmp = put(c, i);
    }
    put(c, jmp_rel8(back(top, jmp)));
    put(c, mov_rr(Rdi, R12));
    put(c, mov_rr(Rsi, R13));
    put(c, mov_rr(Rdx, R14));
    let call_end = put(c, call_rel32());
    put(c, mov32_rr(Rdi, Rax));
    put(c, mov32_ri(Rax, SYS_EXIT_GROUP));
    put(c, syscall());
    // the call's field holds -4: resolved against the entry's offset
    // from `_start`, it counts from the call's end
    let entry = usize::try_from(at.entry - at.start).expect("the entry follows _start");
    patch_rel32(&mut code, call_end - 4, entry);
    debug_assert_eq!(code.len() as u64, START_SIZE);
    code
}

/// Append `i`; answers the offset just past it.
fn put(code: &mut Vec<u8>, i: Insn) -> usize {
    code.extend_from_slice(i.as_bytes());
    code.len()
}

/// The rel8 from the end of a 2-byte jump at `jump` back to `target`.
fn back(target: usize, jump: usize) -> i8 {
    i8::try_from(target as i64 - (jump as i64 + 2)).expect("a short backward jump")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_runs_the_constructors_then_the_entry_and_exits() {
        let b = start_bytes(StartAt {
            start: 0x40_0200,
            entry: 0x40_1000,
            tcb: 0x41_0010,
            auxv: 0x41_0800,
            ctors: (0x40_8000, 0x40_8010),
        });
        // each instruction at its offset from _start (0x400200)
        let want: [(usize, &[u8]); 30] = [
            (0x00, &[0x31, 0xed]),                         // xor ebp, ebp
            (0x02, &[0x4c, 0x8b, 0x24, 0x24]),             // mov r12, [rsp]
            (0x06, &[0x4c, 0x8d, 0x6c, 0x24, 0x08]),       // lea r13, [rsp+0x8]
            (0x0b, &[0x4f, 0x8d, 0x74, 0xe5, 0x08]),       // lea r14, [r13+r12*8+0x8]
            (0x10, &[0x4c, 0x89, 0xf0]),                   // mov rax, r14
            (0x13, &[0x48, 0x8b, 0x08]),                   // mov rcx, [rax]
            (0x16, &[0x48, 0x83, 0xc0, 0x08]),             // add rax, 0x8
            (0x1a, &[0x48, 0x85, 0xc9]),                   // test rcx, rcx
            (0x1d, &[0x75, 0xf4]),                         // jne 0x400213
            (0x1f, &[0xb9, 0x00, 0x08, 0x41, 0x00]),       // mov ecx, 0x410800
            (0x24, &[0x48, 0x89, 0x01]),                   // mov [rcx], rax
            (0x27, &[0xbe, 0x10, 0x00, 0x41, 0x00]),       // mov esi, 0x410010
            (0x2c, &[0x48, 0x89, 0x36]),                   // mov [rsi], rsi
            (0x2f, &[0xbf, 0x02, 0x10, 0x00, 0x00]),       // mov edi, 0x1002
            (0x34, &[0xb8, 0x9e, 0x00, 0x00, 0x00]),       // mov eax, 0x9e
            (0x39, &[0x0f, 0x05]),                         // syscall
            (0x3b, &[0x48, 0x83, 0xe4, 0xf0]),             // and rsp, -16
            (0x3f, &[0xbb, 0x00, 0x80, 0x40, 0x00]),       // mov ebx, 0x408000
            (0x44, &[0x41, 0xbf, 0x10, 0x80, 0x40, 0x00]), // mov r15d, 0x408010
            (0x4a, &[0x4c, 0x39, 0xfb]),                   // cmp rbx, r15
            (0x4d, &[0x73, 0x0b]),                         // jae 0x40025a
            (0x4f, &[0x48, 0x8b, 0x03]),                   // mov rax, [rbx]
            (0x52, &[0x48, 0x83, 0xc3, 0x08]),             // add rbx, 0x8
            (0x56, &[0xff, 0xd0]),                         // call rax
            (0x58, &[0xeb, 0xf0]),                         // jmp 0x40024a
            (0x5a, &[0x4c, 0x89, 0xe7]),                   // mov rdi, r12
            (0x5d, &[0x4c, 0x89, 0xee]),                   // mov rsi, r13
            (0x60, &[0x4c, 0x89, 0xf2]),                   // mov rdx, r14
            (0x63, &[0xe8, 0x98, 0x0d, 0x00, 0x00]),       // call 0x401000
            (0x68, &[0x89, 0xc7]),                         // mov edi, eax
        ];
        for (at, bytes) in want {
            assert_eq!(&b[at..at + bytes.len()], bytes, "at +{at:#x}");
        }
        // mov eax, 0xe7 (exit_group); syscall
        assert_eq!(&b[0x6a..], [0xb8, 0xe7, 0x00, 0x00, 0x00, 0x0f, 0x05]);
        assert_eq!(b.len() as u64, START_SIZE);
    }
}
