//! [`Glue`] for x86-64 under the System V AMD64 calling convention
//! (psABI §3.2): every call and jump is a `rel32` whose field the link
//! resolves as it does a call site in compiled code.

use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::X86_64;
use torajs_link::symbol::Symbol;
use torajs_link::symbol::lt::Reloc;
use torajs_x86::Gpr::{Rbp, Rsp};
use torajs_x86::{
    Insn, Mem, add_ri, call_rel32, jmp_rel32, mov_mi32, mov_rr, pop_r, push_r, ret, sub_ri,
};

use super::glue::{Code, Glue, call_to};

pub(crate) fn put(bytes: &mut Vec<u8>, insn: Insn) {
    bytes.extend_from_slice(insn.as_bytes());
}

/// `insn`, a `call rel32` or `jmp rel32`, to `target`.
pub(crate) fn put_to(bytes: &mut Vec<u8>, relocs: &mut Vec<Reloc>, insn: Insn, target: &Symbol) {
    let field = bytes.len() + usize::from(insn.rel32_at().expect("a rel32 field"));
    relocs.push(call_to(field, target));
    put(bytes, insn);
}

/// The frame a reject stub opens: two argument slots below a 16-byte
/// aligned stack pointer, and the 8 bytes that realign it.
const REJECT_CARVE: i32 = 24;

impl Glue for X86_64 {
    /// A frame-pointer frame around one `call` per callee:
    ///
    /// ```text
    ///   push rbp
    ///   mov  rbp, rsp
    ///   call <callee>             ; once per callee
    ///   pop  rbp
    ///   ret
    /// ```
    ///
    /// `_start` calls the entry with the stack 16-byte aligned, so the
    /// push realigns it for each call; rdi, rsi and rdx are untouched.
    ///
    /// Nothing here matches the arm64 entry's FPCR.DN: SSE has no
    /// default-NaN mode, and nothing needs one. The F64 `undefined`
    /// sentinel is a signaling NaN, which SSE arithmetic quiets like
    /// any other target's, so a result never reads back as the
    /// sentinel; and this target's facts say `fp_default_nan: false`,
    /// so no pass takes a NaN result to be the one default NaN.
    fn entry_wrapper(callees: &[Symbol]) -> Code {
        let mut bytes = Vec::with_capacity(6 + 5 * callees.len());
        let mut relocs = Vec::with_capacity(callees.len());
        put(&mut bytes, push_r(Rbp));
        put(&mut bytes, mov_rr(Rbp, Rsp));
        for callee in callees {
            put_to(&mut bytes, &mut relocs, call_rel32(), callee);
        }
        put(&mut bytes, pop_r(Rbp));
        put(&mut bytes, ret());
        (bytes, relocs)
    }

    /// `jmp <target>`.
    fn tail_jump(target: Symbol) -> Code {
        let (mut bytes, mut relocs) = (Vec::with_capacity(5), Vec::with_capacity(1));
        put_to(&mut bytes, &mut relocs, jmp_rel32(), &target);
        (bytes, relocs)
    }

    /// The eighth integer argument travels on the stack (§3.2.3), in the
    /// second slot above the return address, so the stub calls the pad
    /// instead of jumping to it:
    ///
    /// ```text
    ///   sub  rsp, 24
    ///   mov  qword [rsp+8], fam
    ///   call <pad>
    ///   add  rsp, 24
    ///   ret
    /// ```
    ///
    /// The stub is entered with rsp 8 past a 16-byte boundary, so the
    /// pad is too; the seventh slot, `[rsp]`, is one the pad never
    /// reads.
    fn reject_stub(fam: u32, pad: &Symbol) -> Code {
        let fam = i32::try_from(fam).expect("a family id fits an imm32");
        let (mut bytes, mut relocs) = (Vec::with_capacity(23), Vec::with_capacity(1));
        put(&mut bytes, sub_ri(Rsp, REJECT_CARVE));
        put(&mut bytes, mov_mi32(Mem::base_disp(Rsp, 8), fam));
        put_to(&mut bytes, &mut relocs, call_rel32(), pad);
        put(&mut bytes, add_ri(Rsp, REJECT_CARVE));
        put(&mut bytes, ret());
        (bytes, relocs)
    }

    /// ELF builds no unwind table from a frame layout.
    const ENTRY_FRAME: FrameLayout = FrameLayout::leaf_no_spill();
    const REJECT_FRAME: FrameLayout = FrameLayout::leaf_no_spill();

    /// `xor eax, eax` + `ret`.
    const ANSWER_ZERO: &'static [u8] = &[0x31, 0xC0, 0xC3];

    /// `ret`.
    const RETURN: &'static [u8] = &[0xC3];
}

#[cfg(test)]
mod tests {
    use torajs_link::symbol::lt::{CallTarget, RelocKind};
    use torajs_x86::Gpr::Rax;
    use torajs_x86::xor32_rr;

    use super::*;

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

    // the expected bytes are what GNU as (`as --64`, Intel syntax)
    // assembles the listed text into
    #[test]
    fn the_entry_calls_each_callee_in_a_frame() {
        let (bytes, relocs) = X86_64::entry_wrapper(&[
            torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("a"),
            torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>("b"),
        ]);
        #[rustfmt::skip]
        let want = [
            0x55,                                // push rbp
            0x48, 0x89, 0xE5,                    // mov rbp, rsp
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,        // call a
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,        // call b
            0x5D,                                // pop rbp
            0xC3,                                // ret
        ];
        assert_eq!(bytes, want);
        assert_eq!(calls(&relocs), [(5, "a"), (10, "b")]);
        let (plain, relocs) = X86_64::entry_wrapper(&[torajs_link::symbol::c_symbol::<
            torajs_link::format::Elf64,
        >("b")]);
        assert_eq!(plain.len(), want.len() - 5);
        assert_eq!(calls(&relocs), [(5, "b")]);
    }

    #[test]
    fn a_tail_jump_is_one_jmp_rel32() {
        let (bytes, relocs) = X86_64::tail_jump(torajs_link::symbol::c_symbol::<
            torajs_link::format::Elf64,
        >("__torajs_free"));
        assert_eq!(bytes, [0xE9, 0xFC, 0xFF, 0xFF, 0xFF]);
        assert_eq!(calls(&relocs), [(1, "__torajs_free")]);
    }

    #[test]
    fn a_reject_stub_passes_its_family_in_the_eighth_slot() {
        let (bytes, relocs) = X86_64::reject_stub(
            65,
            &torajs_link::symbol::c_symbol::<torajs_link::format::Elf64>(
                "__torajs_dispatch_stub_reject",
            ),
        );
        #[rustfmt::skip]
        let want = [
            0x48, 0x83, 0xEC, 0x18,                         // sub rsp, 24
            0x48, 0xC7, 0x44, 0x24, 0x08, 0x41, 0, 0, 0,    // mov qword [rsp+8], 65
            0xE8, 0xFC, 0xFF, 0xFF, 0xFF,                   // call pad
            0x48, 0x83, 0xC4, 0x18,                         // add rsp, 24
            0xC3,                                           // ret
        ];
        assert_eq!(bytes, want);
        assert_eq!(calls(&relocs), [(14, "__torajs_dispatch_stub_reject")]);
    }

    #[test]
    fn the_answer_zero_and_return_bodies() {
        let zero = [xor32_rr(Rax, Rax).as_bytes(), ret().as_bytes()].concat();
        assert_eq!(X86_64::ANSWER_ZERO, zero);
        assert_eq!(X86_64::RETURN, ret().as_bytes());
    }
}
