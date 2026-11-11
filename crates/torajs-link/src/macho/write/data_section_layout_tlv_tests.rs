//! The thread-local sections in [`compute_data_section_layouts`]: the
//! TLV descriptor tables and the per-thread template.

use torajs_macho::{
    CPU_TYPE_ARM64, S_REGULAR, S_THREAD_LOCAL_REGULAR, S_THREAD_LOCAL_VARIABLES,
    S_THREAD_LOCAL_ZEROFILL, S_ZEROFILL,
};

use crate::archives_merge::merge_archive_indexes;
use crate::macho::read::test_obj::{Sect, archive, object};
use crate::macho::write::data_section_layout::{
    DataSectionLayoutResult, MergedDataSection, compute_data_section_layouts,
};

fn sect(name: &'static str, flags: u32, align: u32, size: usize) -> Sect {
    Sect {
        seg: "__DATA",
        name,
        addr: 0,
        align,
        flags,
        bytes: vec![0; size],
        relocs: Vec::new(),
    }
}

/// A member of `__thread_data` (8 B, align 3), `__data` (4 B),
/// `__thread_bss` (16 B, align 4) and `__bss` (8 B, align 3), laid out
/// from a vaddr that is 8 mod 16.
fn lay_out() -> DataSectionLayoutResult {
    let obj = object(
        CPU_TYPE_ARM64,
        &[
            sect("__thread_data", S_THREAD_LOCAL_REGULAR, 3, 8),
            sect("__data", S_REGULAR, 0, 4),
            sect("__thread_bss", S_THREAD_LOCAL_ZEROFILL, 4, 16),
            sect("__bss", S_ZEROFILL, 3, 8),
        ],
        &[],
    );
    let image = torajs_rtimage::image::build(&[archive(&obj).as_slice()]).unwrap();
    let merged = merge_archive_indexes(&image).unwrap();
    compute_data_section_layouts(&merged, &[(0, 0)], 0x8008, 0x1_0000_8008).unwrap()
}

fn named<'r>(res: &'r DataSectionLayoutResult, name: &str) -> &'r MergedDataSection {
    (res.merged.iter())
        .find(|s| s.sectname.starts_with(name.as_bytes()) && s.sectname[name.len()] == 0)
        .unwrap()
}

/// Both template sections take the larger alignment, so the template's
/// start is 16-aligned and the 16-aligned `__thread_bss` variable stays
/// 16-aligned in a 16-aligned thread block.
#[test]
fn thread_template_sections_share_the_largest_alignment() {
    let res = lay_out();
    let data = named(&res, "__thread_data");
    let bss = named(&res, "__thread_bss");
    assert_eq!((data.align, bss.align), (4, 4));
    let start = data.vaddr.min(bss.vaddr);
    assert_eq!(start % 16, 0);
    assert_eq!((bss.vaddr - start) % 16, 0);
}

/// The template is one span: `__thread_data` after every other file
/// section, `__thread_bss` right after it, before every other zerofill
/// section; nothing but alignment padding lies between the two.
#[test]
fn thread_template_is_one_span_between_file_and_zerofill() {
    let res = lay_out();
    let names: Vec<&[u8]> = (res.merged.iter())
        .map(|s| &s.sectname[..s.sectname.iter().position(|&b| b == 0).unwrap()])
        .collect();
    let want: [&[u8]; 4] = [b"__data", b"__thread_data", b"__thread_bss", b"__bss"];
    assert_eq!(names, want);
    let data = named(&res, "__thread_data");
    let bss = named(&res, "__thread_bss");
    assert_eq!(bss.vaddr, (data.vaddr + data.size).next_multiple_of(16));
}

/// LLVM emits `__thread_vars` with alignment 2^0. A 4-byte and an
/// 8-byte `__data` leave the cursor 4 mod 8; each descriptor table
/// still starts on a pointer boundary, since dyld and the rtlinked
/// loader write its words.
#[test]
fn tlv_descriptor_tables_start_on_a_pointer_boundary() {
    let member = |data: usize| {
        object(
            CPU_TYPE_ARM64,
            &[
                sect("__data", S_REGULAR, 0, data),
                sect("__thread_vars", S_THREAD_LOCAL_VARIABLES, 0, 24),
            ],
            &[],
        )
    };
    let (a, b) = (member(4), member(8));
    let image =
        torajs_rtimage::image::build(&[archive(&a).as_slice(), archive(&b).as_slice()]).unwrap();
    let merged = merge_archive_indexes(&image).unwrap();
    let res =
        compute_data_section_layouts(&merged, &[(0, 0), (1, 0)], 0x8000, 0x1_0000_8000).unwrap();
    let vars: Vec<u64> = (res.per_member.iter().flatten())
        .filter(|s| s.sectname.starts_with(b"__thread_vars\0"))
        .map(|s| s.final_vaddr)
        .collect();
    assert_eq!(vars.len(), 2);
    assert!(vars.iter().all(|v| v % 8 == 0), "{vars:#x?}");
    assert_eq!(named(&res, "__thread_vars").align, 3);
}
