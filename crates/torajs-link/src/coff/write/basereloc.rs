//! The `.reloc` section of an image whose every fixup is a 64-bit
//! address (`IMAGE_REL_BASED_DIR64`): one block per 4 KiB page that
//! holds a site, pages ascending, a block with an odd number of
//! entries padded with an `IMAGE_REL_BASED_ABSOLUTE` one.

use torajs_pe::{
    BASE_RELOCATION_PAGE_SIZE, BaseRelocation, BaseRelocationBlock, IMAGE_REL_BASED_ABSOLUTE,
};

/// The blocks for the 8-byte fields at `sites`, RVAs sorted ascending
/// without repeats.
pub(super) fn base_relocations(sites: &[u32]) -> Vec<u8> {
    let page_of = |rva: u32| rva & !(BASE_RELOCATION_PAGE_SIZE - 1);
    let pad = BaseRelocation {
        kind: IMAGE_REL_BASED_ABSOLUTE,
        offset: 0,
    };
    let mut out = Vec::new();
    for block in sites.chunk_by(|a, b| page_of(*a) == page_of(*b)) {
        let page = page_of(block[0]);
        let header = BaseRelocationBlock {
            virtual_address: page,
            size_of_block: BaseRelocationBlock::size_for(block.len() as u32)
                .expect("a page holds at most 4096 sites"),
        };
        out.extend_from_slice(&header.to_bytes());
        for &rva in block {
            let entry = BaseRelocation::dir64((rva - page) as u16);
            out.extend_from_slice(&entry.to_u16().to_le_bytes());
        }
        if block.len() % 2 == 1 {
            out.extend_from_slice(&pad.to_u16().to_le_bytes());
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_padded_block_per_page() {
        let b = base_relocations(&[0x2008, 0x2ff8, 0x5000]);
        assert_eq!(
            b,
            [
                0x00, 0x20, 0, 0, 12, 0, 0, 0, // page 0x2000, two entries
                0x08, 0xa0, 0xf8, 0xaf, // DIR64 at 0x008 and 0xff8
                0x00, 0x50, 0, 0, 12, 0, 0, 0, // page 0x5000, one entry
                0x00, 0xa0, 0x00, 0x00, // DIR64 at 0, then the pad
            ]
        );
        assert!(base_relocations(&[]).is_empty());
    }
}
