//! The runtime, linked once when tr itself is compiled, as one
//! fixed-layout image (`torajs_link::rtlinked_format`) that `tr run`
//! maps in process instead of linking the runtime on every run
//! (cmd_run_inproc.rs).
//!
//! Preferred base 0x100_0000_0000 (1 TiB). The base lies above every
//! range the kernel, dyld and libmalloc hand out in a tr process (the
//! executable, the shared region, malloc regions and stacks all sit far
//! lower) with a wide gap below it, so those ranges never grow into
//! it. The program's own code goes right below the image, within
//! branch range of it. A base that is taken anyway is handled by the
//! image's rebase table.

/// The image, and the address of each of its libSystem imports as
/// tr's own link bound it. Only an arm64 Mach-O runtime links into
/// one.
#[cfg(all(target_arch = "aarch64", target_vendor = "apple"))]
pub static RTLINKED: (&[u8], &[torajs_runload::ImportAddr]) = torajs_runtime_image::runtime_staticlib_envs!(
    torajs_rtlinked_macro::runtime_linked_image,
    0x100_0000_0000
);

#[cfg(all(test, target_arch = "aarch64", target_vendor = "apple"))]
mod tests {
    use super::RTLINKED;
    use torajs_link::rtlinked_format::{ImportKind, RtLinkedImage, SEGMENT_ALIGN};

    #[test]
    fn embedded_image_parses_at_the_chosen_base() {
        let img = RtLinkedImage::parse(RTLINKED.0).expect("parse");
        assert_eq!(img.header.preferred_base, 0x100_0000_0000);
        assert!(img.header.text.file_size > 0);
        assert!(img.export("___torajs_rc_inc").expect("exports").is_some());
    }

    #[test]
    fn templates_start_on_a_segment_boundary_in_memory() {
        let img = RtLinkedImage::parse(RTLINKED.0).expect("parse");
        let align = SEGMENT_ALIGN as usize;
        assert_eq!(RTLINKED.0.as_ptr() as usize % align, 0);
        assert_eq!(img.text().as_ptr() as usize % align, 0);
        assert_eq!(img.data_template().as_ptr() as usize % align, 0);
    }

    // every libSystem import has an address and nothing else does
    #[test]
    fn the_import_table_lines_up_with_the_image_imports() {
        let img = RtLinkedImage::parse(RTLINKED.0).expect("parse");
        let imports = img.imports().expect("imports");
        assert_eq!(imports.len(), RTLINKED.1.len());
        for (imp, addr) in imports.iter().zip(RTLINKED.1) {
            let bound = !addr.0.is_null();
            assert_eq!(bound, imp.kind == ImportKind::LibSystem, "{}", imp.name);
        }
    }
}
