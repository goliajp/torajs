//! Probe objects and archives the tests build runtime images and their
//! overlays from.

use torajs_codegen::CompiledFunction;
use torajs_codegen::frame::FrameLayout;
use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
use torajs_rtimage::archive::{AR_HEADER_SIZE, AR_MAGIC};
use torajs_rtimage::image::{build, build_overlay};

/// `name`: one `bl` to each of `callees`, then `ret`.
pub(crate) fn calls(name: &str, callees: &[&str]) -> CompiledFunction {
    let relocs = (callees.iter().enumerate())
        .map(|(i, c)| Reloc {
            byte_offset: 4 * i as u32,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern((*c).into()),
            },
        })
        .collect();
    let mut bytes = [0x00, 0x00, 0x00, 0x94].repeat(callees.len());
    bytes.extend_from_slice(&[0xC0, 0x03, 0x5F, 0xD6]);
    CompiledFunction {
        name: name.into(),
        bytes,
        relocs,
        frame: FrameLayout::leaf_no_spill(),
        exported: false,
    }
}

/// An archive of one member, `member`, defining `sym`.
pub(crate) fn archive(member: &str, sym: &str) -> Vec<u8> {
    let data = torajs_obj::write_object(&[calls(sym, &[])]);
    let mut archive = AR_MAGIC.to_vec();
    let mut header = [b' '; AR_HEADER_SIZE];
    header[..member.len()].copy_from_slice(member.as_bytes());
    header[16] = b'0';
    let size = data.len().to_string();
    header[48..48 + size.len()].copy_from_slice(size.as_bytes());
    header[58..60].copy_from_slice(b"`\n");
    archive.extend_from_slice(&header);
    archive.extend_from_slice(&data);
    if !data.len().is_multiple_of(2) {
        archive.push(0);
    }
    archive
}

/// The overlay of an image defining `sym` over an empty one.
pub(crate) fn overlay_defining(sym: &str) -> Vec<u8> {
    let opt = archive("opt.o", sym);
    build_overlay(&build(&[]).unwrap(), &build(&[&opt]).unwrap()).unwrap()
}
