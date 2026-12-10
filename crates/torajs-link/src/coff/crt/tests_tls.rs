//! The TLS callback list of an input that brings its own `.CRT$XLA`
//! null, as the MSVC runtime's objects do.

use torajs_pe::IMAGE_REL_AMD64_ADDR64;

use super::TEXT;
use crate::coff::link::{PeLibs, PeLinkInput, PeLinked, link_pe};
use crate::coff::write::object::{Object, RDATA, Target};

/// `main` and `cb` (each a `ret`, 16 bytes apart) and the list
/// `.CRT$XLA` null, `.CRT$XLB` `cb`; `xla` defines `__xl_a` on the
/// null, as `tlssup.obj` does.
fn program(xla: bool) -> Vec<u8> {
    let mut o = Object::default();
    let mut code = vec![0xcc; 17];
    code[0] = 0xc3;
    code[16] = 0xc3;
    let text = o.section(".text", TEXT, 16, code);
    o.define(
        crate::symbol::RowName::Ours(&crate::symbol::test_symbol("main")),
        text,
        0,
        true,
        true,
    );
    o.define(
        crate::symbol::RowName::Ours(&crate::symbol::test_symbol("cb")),
        text,
        16,
        true,
        true,
    );
    let a = o.section(".CRT$XLA", RDATA, 8, vec![0; 8]);
    if xla {
        o.define(
            crate::symbol::RowName::Ours(&crate::symbol::test_symbol("__xl_a")),
            a,
            0,
            true,
            false,
        );
    }
    let b = o.section(".CRT$XLB", RDATA, 8, vec![0; 8]);
    o.reloc(
        b,
        0,
        IMAGE_REL_AMD64_ADDR64,
        Target::named(crate::symbol::RowName::Ours(&crate::symbol::test_symbol(
            "cb",
        ))),
    );
    o.bytes()
}

fn u64_at(out: &PeLinked, s: usize, off: u32) -> u64 {
    let b = &out.sections[s][off as usize..][..8];
    u64::from_le_bytes(b.try_into().unwrap())
}

#[test]
fn an_inputs_list_null_does_not_hide_its_callbacks() {
    for xla in [false, true] {
        let obj = program(xla);
        let out = link_pe(&PeLinkInput {
            objects: vec![("t.obj", &obj)],
            libs: PeLibs::Archives(Vec::new()),
            entry: "main",
            crt_start: false,
        })
        .unwrap();
        let tls = out.layout.shape.tls.expect("a TLS directory");
        let (s, off) = tls.callbacks.expect("a callback list");
        let cb = out.entry_va + 16;
        assert_eq!(u64_at(&out, s, off), cb, "__xl_a from the input: {xla}");
        assert_eq!(u64_at(&out, s, off + 8), 0, "__xl_a from the input: {xla}");
        // `.rdata` holds the list alone: the input's null, the link's
        // `__xl_a` unless the input defines it, then the callback
        assert_eq!(off, if xla { 8 } else { 16 });
    }
}
