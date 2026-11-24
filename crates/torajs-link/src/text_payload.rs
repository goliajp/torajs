//! The `__text` payload of an archive-linked executable: each
//! integrated member's patched `__text` slice, then the user functions
//! (relocations resolved).
//!
//! The runtime members go first so that where they land does not hang
//! on the program's own code: with the user functions in front, every
//! byte a user function gained or lost moved the whole runtime with it,
//! and a timing that depends on the distance between two functions
//! (aliasing in a table indexed by low address bits, period 2 KiB on
//! Apple Silicon) changed with an edit to code that never runs in the
//! loop. In front, the runtime's placement depends only on the members
//! the program links; a user function still moves with the user code
//! before it.
//!
//! Where each of them starts is decided in `text_place`; here their
//! bytes are written down, in address order.
//!
//! A loud-reject stub (a judged-away entry that only tail-branches
//! into the reject landing pad) never runs in a correctly judged
//! program and has no timing to keep, so it packs on instruction
//! alignment; the next function still opens a fetch line. So does an
//! answer-0 stub ([`crate::isa_arm64::ANSWER_ZERO_STUB`]): a judged-away entry whose
//! callers take 0 as "nothing here", two instructions with no
//! neighbour to move.

use torajs_codegen::CompiledFunction;
use torajs_codegen::reloc::{CallTarget, RelocKind};

use crate::archive_link::{ArchiveLayout, ArchiveLayoutError};
use crate::isa_arm64::ANSWER_ZERO_STUB;
use crate::macho::write::archive_emit::pad_to;
use crate::macho::write::archive_emit_members::MemberText;
use crate::resolve::ResolvedFunction;
pub use crate::text_place::{LOOP_REGION, UserLoops};
pub(crate) use crate::text_place::{TextPlacement, TextSlot, place_text};

/// Mach-O names of the reject landing pads share this prefix
/// (`torajs-dispatch`: `__torajs_dispatch_stub_reject` and its
/// pointer-answering twin).
const REJECT_PAD_PREFIX: &str = "___torajs_dispatch_stub_reject";

/// `f`'s placement.
pub(crate) fn text_slot(f: &CompiledFunction) -> TextSlot<'_> {
    let zero = f.bytes == ANSWER_ZERO_STUB && f.relocs.is_empty();
    let packed = zero
        || f.bytes.len() == 8
            && matches!(
                f.relocs.as_slice(),
                [r] if r.byte_offset == 4
                    && matches!(&r.kind, RelocKind::CallSite { target: CallTarget::Extern(pad) }
                        if pad.starts_with(REJECT_PAD_PREFIX))
            );
    TextSlot {
        size: f.bytes.len() as u32,
        packed,
        name: &f.name,
    }
}

/// The indices of `resolved` by address, then length, the order a
/// writer lays the user functions down in: an empty function shares
/// its address with the one placed there and goes first, the order
/// the placement check reads them in.
pub(crate) fn address_order(resolved: &[ResolvedFunction]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..resolved.len()).collect();
    order.sort_unstable_by_key(|&i| (resolved[i].vaddr, resolved[i].bytes.len()));
    order
}

pub(crate) fn write_text_payload(
    buf: &mut Vec<u8>,
    layout: &ArchiveLayout,
    resolved: &[ResolvedFunction],
    members: &MemberText<'_, '_>,
) -> Result<(), ArchiveLayoutError> {
    for (i, m) in layout.member_layouts.iter().enumerate() {
        pad_to(buf, m.file_offset as usize);
        members.write_text(buf, layout, i)?;
        debug_assert_eq!(
            buf.len() as u32,
            m.file_offset + m.text_size,
            "patched member __text size must match layout",
        );
    }
    write_user_text(buf, resolved, &layout.fn_vaddrs, layout.text_vmaddr);
    Ok(())
}

/// The user functions' bytes, in address order, each at
/// `vaddrs[i] - text_vmaddr` of the file.
pub(crate) fn write_user_text(
    buf: &mut Vec<u8>,
    resolved: &[ResolvedFunction],
    vaddrs: &[u64],
    text_vmaddr: u64,
) {
    for i in address_order(resolved) {
        let at = (vaddrs[i] - text_vmaddr) as usize;
        // the placement checks each start against the slot's own
        // alignment; here only that nothing overlaps
        debug_assert!(
            buf.len() <= at,
            "user function {i} overlaps the one before it"
        );
        pad_to(buf, at);
        buf.extend_from_slice(&resolved[i].bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fn_with(bytes: usize, target: &str, at: u32) -> CompiledFunction {
        CompiledFunction {
            name: "___torajs_dispatch_str_arm".into(),
            bytes: vec![0; bytes],
            relocs: vec![torajs_codegen::reloc::Reloc {
                byte_offset: at,
                kind: RelocKind::CallSite {
                    target: CallTarget::Extern(target.into()),
                },
            }],
            frame: torajs_codegen::frame::FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    /// Only the exact stub shape packs: eight bytes, one tail branch
    /// into a reject landing pad.
    #[test]
    fn only_a_reject_stub_packs() {
        let pad = "___torajs_dispatch_stub_reject";
        let slot = |f: &CompiledFunction| (text_slot(f).size, text_slot(f).packed);
        assert_eq!(slot(&fn_with(8, pad, 4)), (8, true));
        assert_eq!(
            slot(&fn_with(8, "___torajs_dispatch_stub_reject_ptr", 4)),
            (8, true)
        );
        assert_eq!(slot(&fn_with(12, pad, 8)), (12, false));
        assert_eq!(slot(&fn_with(8, "___torajs_rc_dec", 4)), (8, false));
        assert_eq!(slot(&fn_with(8, pad, 0)), (8, false));
    }

    /// The answer-0 stub packs only with its exact bytes and no reloc.
    #[test]
    fn an_answer_zero_stub_packs() {
        let mut f = fn_with(8, "___torajs_rc_dec", 4);
        f.bytes = ANSWER_ZERO_STUB.to_vec();
        assert!(!text_slot(&f).packed);
        f.relocs.clear();
        assert!(text_slot(&f).packed);
        f.bytes[0] = 0x20;
        assert!(!text_slot(&f).packed);
    }

    fn resolved_at(vaddr: u64, len: usize, byte: u8) -> ResolvedFunction {
        ResolvedFunction {
            name: String::new(),
            vaddr,
            bytes: vec![byte; len],
        }
    }

    /// An empty function at the address of a non-empty one is written
    /// first whatever its index, so nothing seems to overlap, and the
    /// bytes do not depend on the index order.
    #[test]
    fn an_empty_function_sharing_an_address_goes_first() {
        let empty_last = [
            resolved_at(0x1000, 64, 0xaa),
            resolved_at(0x1000, 0, 0),
            resolved_at(0x1040, 8, 0xbb),
        ];
        let empty_first = [
            resolved_at(0x1000, 0, 0),
            resolved_at(0x1000, 64, 0xaa),
            resolved_at(0x1040, 8, 0xbb),
        ];
        assert_eq!(address_order(&empty_last), vec![1, 0, 2]);
        assert_eq!(address_order(&empty_first), vec![0, 1, 2]);
        let write = |resolved: &[ResolvedFunction]| {
            let vaddrs: Vec<u64> = resolved.iter().map(|f| f.vaddr).collect();
            let mut buf = Vec::new();
            write_user_text(&mut buf, resolved, &vaddrs, 0x1000);
            buf
        };
        let bytes = write(&empty_last);
        assert_eq!(bytes.len(), 0x48);
        assert_eq!(bytes, write(&empty_first));
    }
}
