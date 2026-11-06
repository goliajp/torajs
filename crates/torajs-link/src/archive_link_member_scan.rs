//! Phase 2 of [`compute_archive_layout`] — scan each required `.o`
//! member's `__text` size + defined externs into parallel
//! `Vec`s indexed by `member_keys` order. Every member enters the link
//! here, so this is where one for another CPU is refused.

use torajs_target::Isa;

use crate::archives_merge::MergedArchives;
use crate::layout_types::ArchiveLayoutError;
use crate::macho::read::member_reloc::MemberRelocError;
use crate::macho::read::member_text::MemberTextError;

pub struct MemberScanLayouts {
    pub text_sizes: Vec<u32>,
    pub defined_syms: Vec<Vec<(String, u64, u8)>>,
}

pub fn scan_member_text_and_symbols(
    merged: &MergedArchives<'_>,
    member_keys: &[(usize, usize)],
    isa: Isa,
) -> Result<MemberScanLayouts, ArchiveLayoutError> {
    let n = member_keys.len();
    let mut text_sizes: Vec<u32> = Vec::with_capacity(n);
    let mut defined_syms: Vec<Vec<(String, u64, u8)>> = Vec::with_capacity(n);
    for &(a_idx, m_idx) in member_keys {
        let text_err = |err| ArchiveLayoutError::MemberText {
            archive_idx: a_idx,
            member_idx: m_idx,
            err,
        };
        let obj = merged
            .obj(a_idx, m_idx)
            .map_err(|e| text_err(text_error(e)))?;
        if obj.cpu().map(|c| c.isa()) != Some(isa) {
            return Err(ArchiveLayoutError::ForeignCpu {
                archive_idx: a_idx,
                member_idx: m_idx,
                cputype: obj.cputype,
            });
        }
        let text = obj
            .text_section()
            .ok_or_else(|| text_err(MemberTextError::NoTextSection))?;
        text_sizes.push(text.size);
        let defs = obj
            .defined_externs()
            .map_err(|err| ArchiveLayoutError::MemberSymtab {
                archive_idx: a_idx,
                member_idx: m_idx,
                err,
            })?;
        // Layout keeps owned names (MemberLayout has no lifetime);
        // only the required members' syms materialize here — small.
        defined_syms.push(
            defs.into_iter()
                .map(|(n, v, s)| (n.to_string(), v, s))
                .collect(),
        );
    }
    Ok(MemberScanLayouts {
        text_sizes,
        defined_syms,
    })
}

/// A load-command walk failure in [`MemberTextError`] terms.
fn text_error(e: MemberRelocError) -> MemberTextError {
    match e {
        MemberRelocError::TruncatedLoadCommand { offset } => {
            MemberTextError::TruncatedLoadCommand { offset }
        }
        MemberRelocError::TruncatedSegmentSections { offset } => {
            MemberTextError::TruncatedSegmentSections { offset }
        }
        _ => MemberTextError::TruncatedHeader,
    }
}

#[cfg(test)]
mod tests {
    use torajs_codegen::CompiledFunction;
    use torajs_codegen::frame::FrameLayout;
    use torajs_codegen::reloc::{CallTarget, Reloc, RelocKind};
    use torajs_macho::CPU_TYPE_X86_64;

    use crate::format::MachO;
    use crate::layout_types::ArchiveLayoutError;
    use crate::link_config::LinkConfig;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::resolve::SymTable;

    fn func(name: &str, bytes: &[u8], relocs: Vec<Reloc>) -> CompiledFunction {
        CompiledFunction {
            name: name.into(),
            bytes: bytes.to_vec(),
            relocs,
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn archive(name: &str, data: &[u8]) -> Vec<u8> {
        let mut out = AR_MAGIC.to_vec();
        let mut header = [b' '; AR_HEADER_SIZE];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[16] = b'0';
        let size = data.len().to_string();
        header[48..48 + size.len()].copy_from_slice(size.as_bytes());
        header[58..60].copy_from_slice(b"`\n");
        out.extend_from_slice(&header);
        out.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            out.push(0);
        }
        out
    }

    /// `_main` calling `_foo`, which the one member of the image defines,
    /// with that member's header naming `cputype` when one is given.
    fn config(cputype: Option<u32>) -> LinkConfig<MachO> {
        let ret = [0xC0, 0x03, 0x5F, 0xD6];
        let mut obj = torajs_obj::write_object(&[func("_foo", &ret, Vec::new())]);
        if let Some(c) = cputype {
            obj[4..8].copy_from_slice(&c.to_le_bytes());
        }
        let call = Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern("_foo".into()),
            },
        };
        let bl_ret = [0x00, 0x00, 0x00, 0x94, 0xC0, 0x03, 0x5F, 0xD6];
        let a = archive("foo.o", &obj);
        LinkConfig {
            format: MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![func("_main", &bl_ret, vec![call])],
            entry: "_main".into(),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[&a]).unwrap().into(),
            strings: Vec::new(),
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: false,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        }
    }

    /// An x86-64 member, whose reloc types arm64's patcher would misread,
    /// is refused by the arm64 link that pulls it, not patched into it.
    #[test]
    fn a_member_for_another_cpu_is_refused() {
        assert!(crate::link_to_exec_with_archives(&config(None)).is_ok());
        for cputype in [CPU_TYPE_X86_64, 0] {
            match crate::link_to_exec_with_archives(&config(Some(cputype))) {
                Err(ArchiveLayoutError::ForeignCpu {
                    archive_idx: 0,
                    member_idx: 0,
                    cputype: c,
                }) => assert_eq!(c, cputype),
                other => panic!("{cputype:#x}: {other:?}"),
            }
        }
    }
}
