//! Phase 2 of [`compute_archive_layout`] — scan each required `.o`
//! member's `__text` size + defined externs into parallel
//! `Vec`s indexed by `member_keys` order. Every member the layout
//! places enters it here, so this is where one for another CPU is
//! refused; the dead-strip pass, which reads members before the
//! layout does, refuses them over the whole image first
//! ([`refuse_foreign_members`]).

use torajs_macho::MH_MAGIC_64;
use torajs_rtimage::image::MemberCpus;
use torajs_target::Isa;

use crate::archives_merge::MergedArchives;
use crate::layout_types::ArchiveLayoutError;
use crate::macho::cpu::MachOCpu;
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

/// Refuse an image holding a Mach-O object for a CPU other than `cpu`.
/// A member's relocation types are numbered by its own CPU, and the
/// dead-strip pass reads them for every member it may pull, before the
/// layout scan sees which ones it does. The image's header says which
/// CPU its members are for, as its builder read them; only an image
/// whose members are not all for `cpu` has its headers read, to name
/// the first foreign one.
pub(crate) fn refuse_foreign_members(
    merged: &MergedArchives<'_>,
    cpu: MachOCpu,
) -> Result<(), ArchiveLayoutError> {
    match merged.image.member_cpus() {
        MemberCpus::NoMachO => return Ok(()),
        MemberCpus::One(c) if c == cpu.cputype() => return Ok(()),
        MemberCpus::One(_) | MemberCpus::Several => {}
    }
    for archive_idx in 0..merged.archive_count() {
        for (member_idx, m) in merged.members(archive_idx).enumerate() {
            let word = |at: usize| {
                m.data
                    .get(at..at + 4)
                    .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
            };
            if word(0) != Some(MH_MAGIC_64) {
                continue;
            }
            match word(4) {
                Some(cputype) if cputype != cpu.cputype() => {
                    return Err(ArchiveLayoutError::ForeignCpu {
                        archive_idx,
                        member_idx,
                        cputype,
                    });
                }
                _ => {}
            }
        }
    }
    Ok(())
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
    use crate::symbol::lt::CompiledFunction;
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::frame::FrameLayout;
    use torajs_macho::CPU_TYPE_X86_64;

    use crate::format::MachO;
    use crate::layout_types::ArchiveLayoutError;
    use crate::link_config::LinkConfig;
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::resolve::SymTable;

    fn func(name: &str, bytes: &[u8], relocs: Vec<Reloc>) -> CompiledFunction {
        CompiledFunction {
            name: crate::symbol::test_function(name),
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
    fn config(cputype: Option<u32>, dead_strip: bool) -> LinkConfig<MachO> {
        let ret = [0xC0, 0x03, 0x5F, 0xD6];
        let mut obj = crate::symbol::write_test_object(&[func("_foo", &ret, Vec::new())]);
        if let Some(c) = cputype {
            obj[4..8].copy_from_slice(&c.to_le_bytes());
        }
        let call = Reloc {
            byte_offset: 0,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol("_foo")),
            },
        };
        let bl_ret = [0x00, 0x00, 0x00, 0x94, 0xC0, 0x03, 0x5F, 0xD6];
        let a = archive("foo.o", &obj);
        LinkConfig {
            format: MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![func("_main", &bl_ret, vec![call])],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip,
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
    ///
    /// With the dead-strip pass on, which reads the members' relocs
    /// before the layout does, the member is refused before that pass.
    #[test]
    fn a_member_for_another_cpu_is_refused() {
        for dead_strip in [false, true] {
            assert!(crate::link_to_exec_with_archives(&config(None, dead_strip)).is_ok());
            for cputype in [CPU_TYPE_X86_64, 0] {
                let cfg = config(Some(cputype), dead_strip);
                match crate::link_to_exec_with_archives(&cfg) {
                    Err(ArchiveLayoutError::ForeignCpu {
                        archive_idx: 0,
                        member_idx: 0,
                        cputype: c,
                    }) => assert_eq!(c, cputype),
                    other => panic!("{cputype:#x} dead_strip={dead_strip}: {other:?}"),
                }
            }
        }
    }
}
