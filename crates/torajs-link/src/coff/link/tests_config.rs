//! A program's link config linked through [`Pe::link_for_exit`] against
//! a runtime image, the executable read back from its headers: the
//! start code is the entry and calls the program's `main`, a frame of a
//! page calls the synthesized `__chkstk`, and the program's unwind data
//! is the image's exception directory.

use crate::symbol::lt::CallTarget;
use torajs_codegen::frame::FrameLayout;
use torajs_pe::{
    IMAGE_DIRECTORY_ENTRY_EXCEPTION, OptionalHeader64, SectionHeader, coff_header_offset,
};

use super::*;
use crate::coff::read::image::build_pe_image;
use crate::coff::write::layout::{IMAGE_BASE, SECTION_ALIGNMENT};
use crate::coff::write::program::tests::{call, config_in, func};
use crate::format::{ObjectFormat, Pe, respell_macho};

const KERNEL32: &[u8] = include_bytes!("testdata/kernel32.lib");

/// mov eax, 0x1a5e07c8; ret: bytes no synthesized function holds
const MAIN: [u8; 6] = [0xb8, 0xc8, 0x07, 0x5e, 0x1a, 0xc3];

/// push rbp; mov rbp, rsp; mov eax, 4096; call __chkstk; sub rsp, rax;
/// mov rsp, rbp; pop rbp; ret
const BIG: [u8; 22] = [
    0x55, 0x48, 0x89, 0xe5, 0xb8, 0x00, 0x10, 0x00, 0x00, 0xe8, 0xfc, 0xff, 0xff, 0xff, 0x48, 0x29,
    0xc4, 0x48, 0x89, 0xec, 0x5d, 0xc3,
];

struct Exe {
    bytes: Vec<u8>,
    opt: OptionalHeader64,
    sections: Vec<SectionHeader>,
}

impl Exe {
    fn read(bytes: Vec<u8>) -> Exe {
        let at = coff_header_offset(&bytes).unwrap();
        let opt = OptionalHeader64::parse(&bytes[at + 20..]).unwrap();
        let first = at + 20 + OptionalHeader64::SIZE;
        let count = u16::from_le_bytes([bytes[at + 2], bytes[at + 3]]) as usize;
        let sections = (0..count)
            .map(|i| SectionHeader::parse(&bytes[first + SectionHeader::SIZE * i..]).unwrap())
            .collect();
        Exe {
            bytes,
            opt,
            sections,
        }
    }

    fn section(&self, name: &str) -> &SectionHeader {
        let mut want = [0; 8];
        want[..name.len()].copy_from_slice(name.as_bytes());
        self.sections.iter().find(|h| h.name == want).unwrap()
    }

    fn at(&self, rva: u32, len: usize) -> &[u8] {
        let h = (self.sections.iter())
            .find(|h| (h.virtual_address..h.virtual_address + h.virtual_size).contains(&rva))
            .unwrap();
        &self.bytes[(h.pointer_to_raw_data + rva - h.virtual_address) as usize..][..len]
    }

    /// Where the rel32 field at `rva` points.
    fn rel32(&self, rva: u32) -> u32 {
        let field = i32::from_le_bytes(self.at(rva, 4).try_into().unwrap());
        (rva + 4).wrapping_add_signed(field)
    }

    /// The RVA of `code` in `.text`, which holds it once.
    fn find_text(&self, code: &[u8]) -> u32 {
        let h = self.section(".text");
        let text = self.at(h.virtual_address, h.virtual_size as usize);
        let mut hits = (0..text.len()).filter(|&i| text[i..].starts_with(code));
        let i = hits.next().unwrap();
        assert_eq!(hits.next(), None);
        h.virtual_address + i as u32
    }

    /// Synthesized function `name` is at `rva`, its bytes outside its
    /// rel32 fields as written.
    fn has_crt(&self, name: &str, rva: u32) {
        let (code, relocs) = crt::code_of(name);
        let mut image = self.at(rva, code.len()).to_vec();
        let mut want = code.to_vec();
        for &(site, _) in &relocs {
            image[site as usize..][..4].fill(0);
            want[site as usize..][..4].fill(0);
        }
        assert_eq!(image, want, "{name}");
    }
}

fn link() -> Exe {
    let chkstk = respell_macho(Pe::SYMBOL_PREFIX, "___chkstk");
    let probe = call(10, CallTarget::Extern(crate::symbol::test_symbol(&chkstk)));
    let mut funcs = vec![
        func("main", &MAIN, Vec::new()),
        func("big", &BIG, vec![probe]),
    ];
    funcs[1].frame = FrameLayout::from_alloca_bytes(4096, true);
    let mut cfg = config_in(Pe, funcs);
    cfg.image = build_pe_image(&[KERNEL32]).unwrap().into();
    Exe::read(Pe::link_for_exit(cfg).unwrap())
}

#[test]
fn pe_constants_are_the_image_writers() {
    assert_eq!(Pe::IMAGE_BASE, IMAGE_BASE);
    assert_eq!(Pe::PAGE, u64::from(SECTION_ALIGNMENT));
    assert_eq!(Pe::SYMBOL_PREFIX, "");
    assert_eq!(Pe.isa(), torajs_target::Isa::X86_64);
}

#[test]
fn the_codegen_stack_probe_reads_as_the_crt_one() {
    assert_eq!(respell_macho(Pe::SYMBOL_PREFIX, "___chkstk"), "__chkstk");
}

#[test]
fn the_start_code_enters_and_calls_the_programs_main() {
    let exe = link();
    assert_eq!(exe.opt.image_base, IMAGE_BASE);
    let entry = exe.opt.address_of_entry_point;
    exe.has_crt("mainCRTStartup", entry);
    let (_, relocs) = crt::code_of("mainCRTStartup");
    let (site, _) = relocs.iter().find(|r| r.1 == "main").unwrap();
    let main = exe.rel32(entry + site);
    assert_eq!(main, exe.find_text(&MAIN));
}

#[test]
fn a_page_frame_calls_the_synthesized_chkstk() {
    let exe = link();
    let big = exe.find_text(&BIG[..9]);
    assert_eq!(exe.at(big + 14, 8), &BIG[14..]);
    exe.has_crt("__chkstk", exe.rel32(big + 10));
}

#[test]
fn the_programs_unwind_data_is_the_exception_directory() {
    let exe = link();
    let pdata = exe.section(".pdata");
    let dir = exe.opt.data_directories[IMAGE_DIRECTORY_ENTRY_EXCEPTION];
    assert_eq!(dir.virtual_address, pdata.virtual_address);
    let (functions, _) = (exe.at(dir.virtual_address, dir.size as usize)).as_chunks::<12>();
    let begins: Vec<u32> = (functions.iter())
        .map(|f| u32::from_le_bytes(f[..4].try_into().unwrap()))
        .collect();
    // `main`, a leaf that moves no register, needs no entry
    assert!(!begins.contains(&exe.find_text(&MAIN)));
    assert!(begins.contains(&exe.find_text(&BIG[..9])));
}

#[test]
fn a_function_for_another_instruction_set_is_refused() {
    let page = crate::symbol::lt::Reloc {
        byte_offset: 0,
        kind: crate::symbol::lt::RelocKind::Page21 {
            target_sym: crate::symbol::test_symbol("x"),
        },
    };
    let cfg = config_in(Pe, vec![func("main", &MAIN, vec![page])]);
    assert!(matches!(
        Pe::link_for_exit(cfg),
        Err(PeLinkError::ForeignReloc(_))
    ));
}
