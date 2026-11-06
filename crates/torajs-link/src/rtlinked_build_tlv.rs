//! Thread-local variables in the prelinked image. Each TLV descriptor
//! (`thunk`, `key`, `offset`) keeps `thunk` and `key` zero for the
//! loader to fill and gets `offset` = its initial value's address minus
//! the start of the per-thread block, which spans every
//! `__thread_data` / `__thread_bss` byte. The loader allocates that
//! block per thread and copies the `__thread_data` part into it.

use crate::archive_link::{ArchiveLayout, ArchiveLayoutError};
use crate::archives_merge::MergedArchives;
use crate::macho::write::tlv_template::tlv_template;
use crate::resolve::SymTable;
use crate::rtlinked_build::RtLinkedBuildError;
use crate::rtlinked_build_encode::ImageParts;
use crate::rtlinked_build_regions::off;

/// Fill the TLV descriptors in `parts.data` (built by
/// [`crate::rtlinked_build_regions::data`]) and record them.
pub(crate) fn tlv(
    layout: &ArchiveLayout,
    merged: &MergedArchives<'_>,
    sym_table: &SymTable,
    origin: u64,
    parts: &mut ImageParts,
) -> Result<(), RtLinkedBuildError> {
    let Some(t) = tlv_template(layout, merged, sym_table).map_err(ArchiveLayoutError::TlvOffset)?
    else {
        return Ok(());
    };
    for (d, offset) in layout.tlv_descriptors.iter().zip(&t.offsets) {
        let at = (d.descriptor_vaddr - layout.data_vmaddr) as usize;
        let slot = &mut parts.data[at..at + 24];
        slot[..16].fill(0);
        slot[16..].copy_from_slice(&offset.to_le_bytes());
        parts.tlv.push(off(d.descriptor_vaddr, origin)?);
    }
    let (start, end) = t.span;
    parts.tlv_span = (off(start, origin)?, (end - start) as u32);
    parts.tlv_init = (off(t.init.0, origin)?, (t.init.1 - t.init.0) as u32);
    Ok(())
}
