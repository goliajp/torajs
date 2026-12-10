//! The function table against the `.xdata` LLVM MC
//! (`llvm-mc --triple=x86_64-pc-windows-msvc`) writes for the same
//! prologues spelled with `.seh_*` directives, the prologues being
//! those the Microsoft x64 code generator describes.

use torajs_codegen::frame::FrameLayout;
use torajs_codegen::isa::X86_64Win64;
use torajs_codegen::unwind::{Prologue, Step};

use super::unwind::{Entry, FunctionTable, unwind_info};
use super::write::object::Target;

fn unhex(s: &str) -> Vec<u8> {
    let s: String = s.split_whitespace().collect();
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&s[i..i + 2], 16).expect("hex"))
        .collect()
}

fn one(len: u32, steps: &[(u32, Step)]) -> Prologue {
    Prologue {
        begin: 0,
        end: 64,
        len,
        steps: steps.to_vec(),
    }
}

const RBP: u8 = 5;

#[test]
fn a_calling_frame() {
    // push rbp; .seh_pushreg rbp; .seh_endprologue
    let p = one(1, &[(1, Step::Push(RBP))]);
    assert_eq!(unwind_info(&p), unhex("01010100 01500000"));
}

#[test]
fn pushes_an_allocation_and_xmm_saves() {
    // push rbp; mov rbp, rsp; push rsi; sub rsp, 72;
    // movaps [rsp + 32], xmm6; movaps [rsp + 48], xmm7
    let p = one(
        19,
        &[
            (1, Step::Push(RBP)),
            (5, Step::Push(6)),
            (9, Step::Alloc(72)),
            (14, Step::SaveVector(6, 32)),
            (19, Step::SaveVector(7, 48)),
        ],
    );
    let want = "01130700 13780300 0e680200 09820560 01500000";
    assert_eq!(unwind_info(&p), unhex(want));
}

#[test]
fn a_page_sized_frame_takes_the_large_allocation() {
    // push rbp; mov rbp, rsp; push r15; push r12; sub rsp, 4096;
    // movaps [rsp + 4064], xmm8; movaps [rsp + 4080], xmm15
    let p = one(
        33,
        &[
            (1, Step::Push(RBP)),
            (6, Step::Push(15)),
            (8, Step::Push(12)),
            (15, Step::Alloc(4096)),
            (24, Step::SaveVector(8, 4064)),
            (33, Step::SaveVector(15, 4080)),
        ],
    );
    let want = "01210900 21f8ff00 1888fe00 0f010002 08c006f0 01500000";
    assert_eq!(unwind_info(&p), unhex(want));
}

#[test]
fn a_frame_past_a_mebibyte_takes_the_far_forms() {
    // push rbp; mov rbp, rsp; sub rsp, 1048592;
    // movaps [rsp + 1048576], xmm6
    let p = one(
        19,
        &[
            (1, Step::Push(RBP)),
            (11, Step::Alloc(1048592)),
            (19, Step::SaveVector(6, 1 << 20)),
        ],
    );
    let want = "01130700 13690000 10000b11 10001000 01500000";
    assert_eq!(unwind_info(&p), unhex(want));
}

#[test]
fn a_c_entry_and_its_body_get_one_entry_each() {
    // C entry: push rbp; mov rbp, rsp; sub rsp, 80
    let mut f = FrameLayout::from_alloca_bytes(16, true);
    f.pops = 2;
    let ps = X86_64Win64::prologues(&f, 200);
    assert_eq!(unwind_info(&ps[0]), unhex("01080200 08920150"));
    // a function 0x40 bytes into the section of row 3
    let text = Target::Row(3);
    let mut t = FunctionTable::default();
    t.add(&text, 0x40, &ps);
    let body = ps[1].begin;
    assert_eq!(
        t.entries,
        [
            Entry {
                func: text.clone(),
                begin: 0x40,
                end: 0x40 + body,
                xdata: 0,
            },
            Entry {
                func: text,
                begin: 0x40 + body,
                end: 0x40 + 200,
                xdata: 8,
            },
        ]
    );
}

#[test]
fn each_distinct_unwind_info_is_written_once() {
    let calls = FrameLayout::from_alloca_bytes(0, true);
    let spills = FrameLayout::from_alloca_bytes(32, true);
    let name =
        |n: &str| Target::named(crate::symbol::RowName::Ours(&crate::symbol::test_symbol(n)));
    let mut t = FunctionTable::default();
    t.add(&name("a"), 0, &X86_64Win64::prologues(&calls, 10));
    t.add(
        &name("leaf"),
        0,
        &X86_64Win64::prologues(&FrameLayout::leaf_no_spill(), 3),
    );
    t.add(&name("b"), 0, &X86_64Win64::prologues(&spills, 20));
    t.add(&name("c"), 0, &X86_64Win64::prologues(&calls, 30));
    let at: Vec<(Target, u32)> = (t.entries.iter())
        .map(|e| (e.func.clone(), e.xdata))
        .collect();
    assert_eq!(at, [(name("a"), 0), (name("b"), 8), (name("c"), 0)]);
    assert_eq!(t.xdata, unhex("01010100 01500000 01080200 08320150"));
}
