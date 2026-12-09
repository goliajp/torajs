//! The Microsoft x64 prologues as unwind tables see them, against the
//! code LLVM MC (`llvm-mc --triple=x86_64-pc-windows-msvc`, Intel
//! syntax) assembles for the same prologue written with `.seh_*`
//! directives; the `UNWIND_INFO` bytes it writes are checked where the
//! link encodes them.
//! A `call` to the stack probe carries -4 in its rel32 field, the
//! addend its relocation is recorded with.

use super::X86_64Win64 as W;
use super::frame::prologue;
use super::pop::{c_entry, c_entry_len};
use crate::frame::FrameLayout;
use crate::reg::{Fpr, Gpr};
use crate::reloc::{AsmCallTarget as CallTarget, AsmReloc as Reloc, AsmRelocKind as RelocKind};
use crate::unwind::{Prologue, Step};

fn frame(alloca: u32, gprs: &[Gpr], fprs: &[Fpr], pops: u32) -> FrameLayout {
    FrameLayout {
        alloca_bytes: alloca,
        callee_saved_gpr_mask: gprs.iter().fold(0, |m, g| m | 1 << g.number()),
        callee_saved_fpr_mask: fprs.iter().fold(0, |m, f| m | 1 << f.number()),
        fpr_save_bytes: 16,
        uses_calls: true,
        zeroed: None,
        in_slots: 0,
        pops,
    }
}

fn unhex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn prologue_bytes(f: &FrameLayout) -> Vec<u8> {
    prologue_and_relocs(f).0
}

fn prologue_and_relocs(f: &FrameLayout) -> (Vec<u8>, Vec<Reloc>) {
    let (mut code, mut relocs) = (Vec::new(), Vec::new());
    prologue::<W>(f, &mut code, &mut relocs);
    (code, relocs)
}

/// The byte offsets of `relocs`, each of which must be a call of the
/// stack probe.
fn probes(relocs: &[Reloc]) -> Vec<u32> {
    (relocs.iter())
        .map(|r| match &r.kind {
            RelocKind::CallSite {
                target:
                    CallTarget::Extern(crate::reloc::CodeRef::Helper(
                        crate::reloc::CodegenHelper::Chkstk,
                    )),
            } => r.byte_offset,
            other => panic!("not a probe call: {other:?}"),
        })
        .collect()
}

fn one(begin: u32, end: u32, len: u32, steps: &[(u32, Step)]) -> Prologue {
    Prologue {
        begin,
        end,
        len,
        steps: steps.to_vec(),
    }
}

const RBP: u8 = 5;

#[test]
fn a_leaf_has_no_prologue() {
    assert!(W::prologues(&FrameLayout::leaf_no_spill(), 9).is_empty());
}

#[test]
fn a_calling_frame_pushes_rbp_only() {
    // push rbp; .seh_pushreg rbp; .seh_endprologue; mov rbp, rsp
    let f = frame(0, &[], &[], 0);
    assert_eq!(prologue_bytes(&f), unhex("55 4889e5"));
    let want = one(0, 6, 1, &[(1, Step::Push(RBP))]);
    assert_eq!(W::prologues(&f, 6), [want]);
}

#[test]
fn saved_xmm_registers_are_described_from_rsp() {
    // push rbp; mov rbp, rsp; push rsi; sub rsp, 72;
    // movaps [rsp + 32], xmm6; movaps [rsp + 48], xmm7
    let f = frame(32, &[Gpr::RSI], &[Fpr::XMM6, Fpr::XMM7], 0);
    let code = "55 4889e5 56 4883ec48 0f29742420 0f297c2430";
    assert_eq!(prologue_bytes(&f), unhex(code));
    let steps = [
        (1, Step::Push(RBP)),
        (5, Step::Push(6)),
        (9, Step::Alloc(72)),
        (14, Step::SaveVector(6, 32)),
        (19, Step::SaveVector(7, 48)),
    ];
    assert_eq!(W::prologues(&f, 40), [one(0, 40, 19, &steps)]);
}

#[test]
fn a_frame_below_a_page_takes_no_probe() {
    // push rbp; mov rbp, rsp; push r12; sub rsp, 4088
    let f = frame(4080, &[Gpr::R12], &[], 0);
    let (code, relocs) = prologue_and_relocs(&f);
    assert_eq!(code, unhex("55 4889e5 4154 4881ecf80f0000"));
    assert!(relocs.is_empty());
}

#[test]
fn a_page_sized_frame_and_high_registers() {
    // push rbp; mov rbp, rsp; push r15; push r12;
    // mov eax, 4096; call __chkstk; sub rsp, rax;
    // movaps [rsp + 4064], xmm8; movaps [rsp + 4080], xmm15
    let f = frame(4064, &[Gpr::R12, Gpr::R15], &[Fpr::XMM8, Fpr::XMM15], 0);
    let code = "55 4889e5 4157 4154 b800100000 e8fcffffff 4829c4 \
                440f298424e00f0000 440f29bc24f00f0000";
    let (bytes, relocs) = prologue_and_relocs(&f);
    assert_eq!(bytes, unhex(code));
    assert_eq!(probes(&relocs), [14]);
    let steps = [
        (1, Step::Push(RBP)),
        (6, Step::Push(15)),
        (8, Step::Push(12)),
        (21, Step::Alloc(4096)),
        (30, Step::SaveVector(8, 4064)),
        (39, Step::SaveVector(15, 4080)),
    ];
    assert_eq!(W::prologues(&f, 64), [one(0, 64, 39, &steps)]);
}

#[test]
fn a_frame_past_a_mebibyte() {
    // push rbp; mov rbp, rsp; mov eax, 1048592; call __chkstk;
    // sub rsp, rax; movaps [rsp + 1048576], xmm6
    let f = frame(1 << 20, &[], &[Fpr::XMM6], 0);
    let code = "55 4889e5 b810001000 e8fcffffff 4829c4 0f29b42400001000";
    let (bytes, relocs) = prologue_and_relocs(&f);
    assert_eq!(bytes, unhex(code));
    assert_eq!(probes(&relocs), [10]);
    let steps = [
        (1, Step::Push(RBP)),
        (17, Step::Alloc(1048592)),
        (25, Step::SaveVector(6, 1 << 20)),
    ];
    assert_eq!(W::prologues(&f, 32), [one(0, 32, 25, &steps)]);
}

#[test]
fn a_c_entry_moving_rsp_a_page_takes_the_probe() {
    // 600 stack slots: area (32 + 4800 + 15) & !15 = 4832, plus the
    // home area of the call to the body; push rbp; mov rbp, rsp;
    // mov eax, 4864; call __chkstk; sub rsp, rax
    let (entry, relocs) = c_entry::<W>(600);
    assert_eq!(entry[..17], unhex("55 4889e5 b800130000 e8fcffffff 4829c4"));
    assert_eq!(probes(&relocs), [10]);
    assert_eq!(entry.len(), c_entry_len::<W>(600));
    let at = c_entry_len::<W>(600) as u32;
    let mut leaf = FrameLayout::leaf_no_spill();
    leaf.pops = 600;
    let c = one(0, at, 17, &[(1, Step::Push(RBP)), (17, Step::Alloc(4864))]);
    assert_eq!(W::prologues(&leaf, at + 4), [c]);
    assert!(c_entry::<W>(2).1.is_empty());
}

#[test]
fn a_releasing_function_has_its_c_entry_and_its_body() {
    // C entry: push rbp; mov rbp, rsp; sub rsp, 80; ...; call body;
    // lea rsp, [rbp]; pop rbp; ret
    let (entry, _) = c_entry::<W>(2);
    assert_eq!(entry[..8], unhex("55 4889e5 4883ec50"));
    assert_eq!(entry[entry.len() - 6..], unhex("488d6500 5d c3"));
    let at = c_entry_len::<W>(2) as u32;
    let c = one(0, at, 8, &[(1, Step::Push(RBP)), (8, Step::Alloc(80))]);
    // a trivial body is a leaf
    let mut leaf = FrameLayout::leaf_no_spill();
    leaf.pops = 2;
    assert_eq!(W::prologues(&leaf, at + 4), std::slice::from_ref(&c));
    let f = frame(16, &[Gpr::RSI], &[], 2);
    let body = one(
        at,
        at + 30,
        9,
        &[
            (1, Step::Push(RBP)),
            (5, Step::Push(6)),
            (9, Step::Alloc(24)),
        ],
    );
    assert_eq!(W::prologues(&f, at + 30), [c, body]);
}
