//! Byte map of a Mach-O archive link, printed under `TORAJS_LINK_MAP`:
//! every byte of the executable assigned to a named region, as
//! `[linkmap]` rows sorted by file offset, the bytes between the
//! regions the layout names classified by what they hold. The rows add
//! up to the file size. Diagnostic only: reads the emitted bytes and
//! the layout, writes stderr, changes no output byte.

use std::fmt::Write;

use crate::archive_link::{ArchiveLayout, member_data_layouts};
use crate::archives_merge::MergedArchives;
use crate::dead_strip_reach::trim16;
use crate::resolve::ResolvedFunction;

/// arm64 `nop`, the filler of code alignment.
const NOP: [u8; 4] = 0xd503_201f_u32.to_le_bytes();

/// `sizeof(struct nlist_64)`.
const NLIST_SIZE: u64 = 16;

/// One run of the file's bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Region {
    pub(crate) off: u64,
    pub(crate) size: u64,
    pub(crate) kind: &'static str,
    pub(crate) name: String,
}

/// The map is asked for.
pub(crate) fn wanted() -> bool {
    std::env::var_os("TORAJS_LINK_MAP").is_some()
}

/// Print the map of `bytes`, the executable `layout` describes.
#[cold]
#[inline(never)]
pub(crate) fn print(
    bytes: &[u8],
    layout: &ArchiveLayout,
    resolved: &[ResolvedFunction],
    merged: &MergedArchives<'_>,
) {
    let known = named_regions(bytes, layout, resolved, merged);
    let (rows, overlaps) = tile(known, bytes);
    eprint!("{}", render(&rows, overlaps, bytes.len() as u64));
}

/// Every region the layout places, in file-offset order; regions of
/// size 0 are left out.
pub(crate) fn named_regions(
    bytes: &[u8],
    layout: &ArchiveLayout,
    resolved: &[ResolvedFunction],
    merged: &MergedArchives<'_>,
) -> Vec<Region> {
    let mut out = Vec::new();
    let o = &mut out;
    let sizeofcmds = bytes
        .get(20..24)
        .map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()));
    push(o, 0u32, 32 + u64::from(sizeofcmds), "header", "");
    member_regions(o, layout, merged);
    for (f, &vaddr) in resolved.iter().zip(&layout.fn_vaddrs) {
        let at = vaddr - layout.text_vmaddr;
        push(o, at, f.bytes.len() as u64, "user.fn", &f.name);
    }
    let strings = &layout.user_strings_layout;
    push(
        o,
        strings.file_offset,
        strings.total_size,
        "user.strings",
        "",
    );
    let vtables = &layout.user_vtables_layout;
    push(
        o,
        vtables.region_file_offset(),
        vtables.total_size,
        "user.vtables",
        "",
    );
    if layout.has_dyld {
        push(
            o,
            layout.stubs_file_offset,
            layout.stubs_section_size,
            "stubs",
            "",
        );
        let la_ptr = (layout.la_ptr_file_offset, layout.la_ptr_section_size);
        push(o, la_ptr.0, la_ptr.1, "data.la_symbol_ptr", "");
    }
    let got = &layout.got;
    push(o, got.file_offset, 8 * got.own.len() as u64, "data.got", "");
    let dc = &layout.data_const_layout;
    if dc.has_data_const {
        let t = &dc.tables;
        let mut at = dc.segment_file_offset;
        for (kind, size) in [
            ("dc.class_layouts", t.class_layouts.total_size),
            ("dc.fn_name", t.fn_names.total_size),
            ("dc.class_name", t.class_names.total_size),
            ("dc.baked_regex", t.regex.total_size),
        ] {
            push(o, at, size, kind, "");
            at += size;
        }
    }
    let symtab = u64::from(layout.nsyms) * NLIST_SIZE;
    push(o, layout.symoff, symtab, "symtab", "");
    push(o, layout.stroff, layout.strsize, "strtab", "");
    let fixups = (
        layout.chained_fixups_dataoff,
        layout.chained_fixups_datasize,
    );
    push(o, fixups.0, fixups.1, "chained_fixups", "");
    let sign = (layout.codesign_dataoff, layout.codesign_datasize);
    push(o, sign.0, sign.1, "codesign", "");
    out.sort_by_key(|r| (r.off, r.size));
    out
}

/// The laid-out members' `__text`, their other `__TEXT` sections and
/// their `__DATA` sections with file storage.
fn member_regions(o: &mut Vec<Region>, layout: &ArchiveLayout, merged: &MergedArchives<'_>) {
    for (mi, m) in layout.member_layouts.iter().enumerate() {
        let member = merged.member(m.key.0, m.key.1).name;
        push(
            o,
            m.file_offset,
            m.text_size,
            "member.text",
            &member.to_string(),
        );
        for s in &m.non_text_sections {
            let name = format!("{member} {}", String::from_utf8_lossy(trim16(&s.sectname)));
            push(o, s.final_file_offset, s.size, "member.rodata", &name);
        }
        for d in member_data_layouts(layout, mi)
            .iter()
            .filter(|d| d.has_file_storage)
        {
            let name = format!("{member} {}", String::from_utf8_lossy(trim16(&d.sectname)));
            push(o, d.final_file_offset, d.size, "member.data", &name);
        }
    }
}

/// Add the region `at..at + size` unless it is empty.
fn push(
    out: &mut Vec<Region>,
    at: impl Into<u64>,
    size: impl Into<u64>,
    kind: &'static str,
    name: &str,
) {
    let size = size.into();
    if size > 0 {
        let (off, name) = (at.into(), name.to_owned());
        out.push(Region {
            off,
            size,
            kind,
            name,
        });
    }
}

/// `known` with the bytes between its regions and after the last one
/// filled in, and how many regions start before the one ahead of them
/// ends (each such region is kept as it is).
pub(crate) fn tile(known: Vec<Region>, bytes: &[u8]) -> (Vec<Region>, usize) {
    let mut rows = Vec::with_capacity(known.len() * 2);
    let (mut at, mut overlaps) = (0u64, 0usize);
    for r in known {
        if r.off < at {
            overlaps += 1;
        } else {
            gap_runs(bytes, at, r.off, &mut rows);
        }
        at = at.max(r.off + r.size);
        rows.push(r);
    }
    gap_runs(bytes, at, bytes.len() as u64, &mut rows);
    (rows, overlaps)
}

/// Rows for the unnamed bytes `start..end`: runs of aligned `nop`
/// words, and between them runs that are all zero or hold anything
/// else.
fn gap_runs(bytes: &[u8], start: u64, end: u64, out: &mut Vec<Region>) {
    let is_nop = |p: u64| p.is_multiple_of(4) && p + 4 <= end && bytes[p as usize..][..4] == NOP;
    let mut p = start;
    while p < end {
        let nop = is_nop(p);
        let mut q = p + if nop { 4 } else { 1 };
        while q < end && is_nop(q) == nop {
            q += if nop { 4 } else { 1 };
        }
        let kind = if nop {
            "pad.nop"
        } else if bytes[p as usize..q as usize].iter().all(|&b| b == 0) {
            "pad.zero"
        } else {
            "gap.unexplained"
        };
        out.push(Region {
            off: p,
            size: q - p,
            kind,
            name: String::new(),
        });
        p = q;
    }
}

/// The rows, one total per kind, and the sum checked against the file
/// size.
fn render(rows: &[Region], overlaps: usize, file_size: u64) -> String {
    let mut out = String::new();
    let mut kinds: Vec<(&str, u64, usize)> = Vec::new();
    for r in rows {
        let _ = writeln!(
            out,
            "[linkmap] 0x{:08x} {} {} {}",
            r.off, r.size, r.kind, r.name
        );
        match kinds.iter_mut().find(|k| k.0 == r.kind) {
            Some(k) => (k.1, k.2) = (k.1 + r.size, k.2 + 1),
            None => kinds.push((r.kind, r.size, 1)),
        }
    }
    for (kind, size, n) in &kinds {
        let _ = writeln!(out, "[linkmap] kind {kind} {size} rows={n}");
    }
    let sum: u64 = rows.iter().map(|r| r.size).sum();
    let verdict = if sum == file_size && overlaps == 0 {
        "equal"
    } else {
        "MISMATCH"
    };
    let _ = writeln!(
        out,
        "[linkmap] total {sum} file {file_size} {verdict} overlaps={overlaps}"
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive_link::compute_archive_layout;
    use crate::archives_merge::merge_archive_indexes;
    use crate::link_config::{LinkConfig, UserStringEntry, UserStringKind};
    use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
    use crate::macho::write::archive_emit::link_to_exec_with_archives;
    use crate::resolve::SymTable;
    use crate::symbol::lt::CompiledFunction;
    use crate::symbol::lt::{CallTarget, Reloc, RelocKind};
    use torajs_codegen::frame::FrameLayout;
    use torajs_core::ssa::{
        BinOp, Block, BlockId, Function, Inst, InstKind, Operand, Terminator, Type, ValueId,
        ValueInfo,
    };

    fn ret_7(name: &str) -> CompiledFunction {
        let v0 = ValueId(0);
        crate::symbol::compile_test_function(&Function {
            name: name.into(),
            params: Vec::new(),
            ret: Type::I64,
            values: vec![ValueInfo {
                ty: Type::I64,
                name: Some("v0".into()),
            }],
            blocks: vec![Block {
                id: BlockId(0),
                insts: vec![Inst {
                    result: Some(v0),
                    kind: InstKind::BinOp(BinOp::Add, Operand::ConstI64(7), Operand::ConstI64(0)),
                    origin: None,
                }],
                term: Terminator::Ret(Some(Operand::Value(v0))),
            }],
            current_origin: None,
            throw_ledger: None,
            local: false,
            origin: Default::default(),
        })
    }

    fn archive_of(name: &str, data: &[u8]) -> Vec<u8> {
        let mut archive = AR_MAGIC.to_vec();
        let mut header = [b' '; AR_HEADER_SIZE];
        header[..name.len()].copy_from_slice(name.as_bytes());
        header[16] = b'0';
        let size = data.len().to_string();
        header[48..48 + size.len()].copy_from_slice(size.as_bytes());
        header[58..60].copy_from_slice(b"`\n");
        archive.extend_from_slice(&header);
        archive.extend_from_slice(data);
        if !data.len().is_multiple_of(2) {
            archive.push(0);
        }
        archive
    }

    /// `_main`: `stp; bl _foo; bl _malloc; ldp; ret`.
    fn main_calling_foo_and_malloc() -> CompiledFunction {
        let call = |byte_offset, target: &str| Reloc {
            byte_offset,
            kind: RelocKind::CallSite {
                target: CallTarget::Extern(crate::symbol::test_symbol(target)),
            },
        };
        let words: [[u8; 4]; 5] = [
            [0xFD, 0x7B, 0xBF, 0xA9],
            [0x00, 0x00, 0x00, 0x94],
            [0x00, 0x00, 0x00, 0x94],
            [0xFD, 0x7B, 0xC1, 0xA8],
            [0xC0, 0x03, 0x5F, 0xD6],
        ];
        CompiledFunction {
            name: crate::symbol::test_function("_main"),
            bytes: words.concat(),
            relocs: vec![call(4, "_foo"), call(8, "_malloc")],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    /// A user fn calling an archive member and a libSystem import, with
    /// one user string: the map's rows are contiguous, never overlap,
    /// add up to the file, and every zero-padding row holds only zeros.
    #[test]
    fn rows_tile_the_whole_file() {
        let foo = ret_7("_foo");
        let archive = archive_of(
            "a.o",
            &crate::symbol::write_test_object(std::slice::from_ref(&foo)),
        );
        let cfg = LinkConfig {
            format: crate::format::MachO::ARM64,
            user_loops: Default::default(),
            funcs: vec![main_calling_foo_and_malloc()],
            entry: crate::symbol::test_symbol("_main"),
            sym_table: SymTable::new(),
            codesign_ident: "tora".into(),
            dead_strip: false,
            strip_member_symbols: false,
            elidable_sites: Vec::new(),
            guarded_stubs: Vec::new(),
            image: torajs_rtimage::image::build(&[archive.as_slice()])
                .unwrap()
                .into(),
            strings: vec![UserStringEntry {
                sym: crate::symbol::test_function("__torajs_str_lit_0"),
                bytes: b"Point".to_vec(),
                is_latin1: true,
                length: 5,
                kind: UserStringKind::StaticStr,
                payload_alias: Some(crate::symbol::test_function("__torajs_str_dyn_0")),
            }],
            data_globals: Vec::new(),
            vtable_globals: Vec::new(),
            class_layouts: Vec::new(),
            force_emit_class_layouts_globals: false,
            fn_name_globals: Vec::new(),
            force_emit_fn_name_globals: false,
            class_names: Vec::new(),
            force_emit_class_names_globals: false,
            baked_regex_entries: Vec::new(),
        };
        let bytes = link_to_exec_with_archives(&cfg).expect("link");
        let layout = compute_archive_layout(&cfg).expect("layout");
        assert_eq!(bytes.len() as u32, layout.total_size);
        let merged = merge_archive_indexes(&cfg.image).expect("merge");
        let resolved: Vec<ResolvedFunction> = (cfg.funcs.iter().zip(&layout.fn_vaddrs))
            .map(|(f, &vaddr)| ResolvedFunction {
                name: f.name.to_string(),
                vaddr,
                bytes: f.bytes.clone(),
            })
            .collect();
        let known = named_regions(&bytes, &layout, &resolved, &merged);
        for kind in [
            "header",
            "member.text",
            "user.fn",
            "user.strings",
            "stubs",
            "data.la_symbol_ptr",
            "symtab",
            "strtab",
            "chained_fixups",
            "codesign",
        ] {
            assert!(known.iter().any(|r| r.kind == kind), "no {kind} row");
        }
        let (rows, overlaps) = tile(known, &bytes);
        assert_eq!(overlaps, 0);
        let mut at = 0;
        for r in &rows {
            assert_eq!(r.off, at, "row {r:?} leaves a hole or overlaps");
            at += r.size;
            if r.kind == "pad.zero" {
                let run = &bytes[r.off as usize..(r.off + r.size) as usize];
                assert!(run.iter().all(|&b| b == 0), "{r:?}");
            }
            assert_ne!(r.kind, "gap.unexplained", "{r:?}");
        }
        assert_eq!(at, bytes.len() as u64);
        let text = render(&rows, overlaps, bytes.len() as u64);
        let tail = format!(" file {} equal overlaps=0\n", bytes.len());
        assert!(text.ends_with(&tail), "{text}");
    }

    #[test]
    fn gap_bytes_split_into_nops_zeros_and_the_rest() {
        let mut bytes = vec![0u8; 4];
        bytes.extend_from_slice(&NOP);
        bytes.extend_from_slice(&NOP);
        bytes.extend_from_slice(&[0, 7, 0]);
        let mut rows = Vec::new();
        gap_runs(&bytes, 0, bytes.len() as u64, &mut rows);
        let got: Vec<_> = rows.iter().map(|r| (r.off, r.size, r.kind)).collect();
        assert_eq!(
            got,
            [
                (0, 4, "pad.zero"),
                (4, 8, "pad.nop"),
                (12, 3, "gap.unexplained")
            ]
        );
    }
}
