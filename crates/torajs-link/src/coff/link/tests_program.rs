//! The program object linked with a runtime archive: the image enters
//! at the program's entry, its calls reach its own functions and the
//! runtime's, and a runtime member's reference to a name the program
//! also uses for a data global reaches the runtime's definition.

use crate::symbol::lt::CallTarget;
use torajs_codegen::frame::FrameLayout;
use torajs_core::ssa::FuncId;
use torajs_pe::{IMAGE_REL_AMD64_REL32, IMAGE_SCN_MEM_EXECUTE};

use super::tests_keep::lib;
use super::*;
use crate::coff::write::object::{Object, TEXT, Target};
use crate::coff::write::program::tests::{call, config, func, global, pc32};
use crate::coff::write::program::write_program_object;

/// A member defining the function `name` as `code`, with a `REL32` at
/// `site` to `to` if any.
fn member(name: &str, code: &[u8], call: Option<(u32, &str)>) -> Vec<u8> {
    let mut o = Object::default();
    let s = o.section(".text", TEXT, 16, code.to_vec());
    o.define(
        crate::symbol::RowName::Ours(&crate::symbol::test_symbol(name)),
        s,
        0,
        true,
        true,
    );
    if let Some((site, to)) = call {
        o.reloc(
            s,
            site,
            IMAGE_REL_AMD64_REL32,
            Target::named(crate::symbol::RowName::Ours(&crate::symbol::test_symbol(
                to,
            ))),
        );
    }
    o.bytes()
}

struct Image(PeLinked);

impl Image {
    /// The image section holding `va`.
    fn section(&self, va: u64) -> usize {
        let l = &self.0.layout;
        (0..l.shape.sections.len())
            .rev()
            .find(|&i| l.section_va(i).unwrap() <= va)
            .unwrap()
    }

    fn bytes(&self, va: u64, len: usize) -> &[u8] {
        let i = self.section(va);
        let at = (va - self.0.layout.section_va(i).unwrap()) as usize;
        &self.0.sections[i][at..][..len]
    }

    /// Where the rel32 field at `va` points.
    fn rel32(&self, va: u64) -> u64 {
        let field = i32::from_le_bytes(self.bytes(va, 4).try_into().unwrap());
        (va + 4).wrapping_add(field as i64 as u64)
    }

    fn executable(&self, va: u64) -> bool {
        let s = &self.0.layout.shape.sections[self.section(va)];
        s.characteristics & IMAGE_SCN_MEM_EXECUTE != 0
    }
}

#[test]
fn a_program_object_links_and_a_member_reaches_the_runtime_pow() {
    // call helper; call __torajs_rt; lea rax, [pow]; ret
    let main = [
        0xe8, 0xfc, 0xff, 0xff, 0xff, 0xe8, 0xfc, 0xff, 0xff, 0xff, 0x48, 0x8d, 0x05, 0xfc, 0xff,
        0xff, 0xff, 0xc3,
    ];
    let relocs = vec![
        call(1, CallTarget::Func(FuncId(1))),
        call(
            6,
            CallTarget::Extern(crate::symbol::test_symbol("__torajs_rt")),
        ),
        pc32(13, "pow"),
    ];
    let mut funcs = vec![
        func("main", &main, relocs),
        func("helper", &[0x31, 0xc0, 0xc3], Vec::new()),
    ];
    funcs[0].frame = FrameLayout::from_alloca_bytes(16, true);
    let mut cfg = config(funcs);
    cfg.data_globals = vec![global("pow")];
    let program = write_program_object(&cfg);
    let pow_code = [0xb8, 0x2a, 0, 0, 0, 0xc3];
    let runtime = lib(&[
        &member("__torajs_rt", &[0xe8, 0, 0, 0, 0, 0xc3], Some((1, "pow"))),
        &member("pow", &pow_code, None),
    ]);
    let input = PeLinkInput {
        objects: vec![("program.obj", program.as_slice())],
        libs: PeLibs::Archives(vec![runtime.as_slice()]),
        entry: "main",
        crt_start: false,
    };
    let image = Image(link_pe(&input).unwrap());
    let entry = image.0.entry_va;
    assert_eq!(image.bytes(entry, 1), [0xe8]);
    assert_eq!(image.bytes(entry + 10, 3), [0x48, 0x8d, 0x05]);
    assert_eq!(image.bytes(entry + 17, 1), [0xc3]);
    let helper = image.rel32(entry + 1);
    assert_eq!(image.bytes(helper, 3), [0x31, 0xc0, 0xc3]);
    let rt = image.rel32(entry + 6);
    assert_eq!(image.bytes(rt, 1), [0xe8]);
    // the member's `pow` is the runtime's function, the program's
    // data global another place
    let pow_fn = image.rel32(rt + 1);
    assert_eq!(image.bytes(pow_fn, 6), pow_code);
    let pow_data = image.rel32(entry + 13);
    assert_ne!(pow_data, pow_fn);
    assert!(image.executable(pow_fn));
    assert!(!image.executable(pow_data));
    // the program's unwind data reached the image
    assert!(image.0.layout.shape.exception.is_some());
    image.0.write().unwrap();
}
