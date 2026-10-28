//! A Mach-O member in the format-neutral records of
//! [`crate::member_record`]: sections classified by segment, name and
//! type; `relocation_info` rows paired with the `ARM64_RELOC_ADDEND`
//! that precedes them; nlist rows by type bits.

use torajs_macho::{
    ARM64_RELOC_ADDEND, ARM64_RELOC_BRANCH26, ARM64_RELOC_GOT_LOAD_PAGE21,
    ARM64_RELOC_GOT_LOAD_PAGEOFF12, ARM64_RELOC_PAGE21, ARM64_RELOC_PAGEOFF12,
    ARM64_RELOC_TLVP_LOAD_PAGE21, ARM64_RELOC_TLVP_LOAD_PAGEOFF12, ARM64_RELOC_UNSIGNED, N_ABS,
    N_EXT, N_SECT, N_STAB, N_TYPE, N_UNDF, N_WEAK_DEF, S_THREAD_LOCAL_REGULAR,
    S_THREAD_LOCAL_VARIABLES, S_THREAD_LOCAL_ZEROFILL, SECTION_TYPE,
};

use crate::macho::read::archive::ArMember;
use crate::macho::read::member_obj::{MemberObj, symtab_name_error, trim16};
use crate::macho::read::member_reloc::{MemberRelocEntry, MemberRelocError};
use crate::macho::read::member_sections::{MemberSectionInfo, is_no_file_storage};
use crate::member_record::{
    MemberObject, RelocKind, RelocRecord, RelocTarget, SectionKind, SectionRecord, SymbolPlace,
    SymbolRecord, SymbolScope,
};

/// What a Mach-O section holds, by its type bits first, then by the
/// `(segment, section)` names rustc and clang give.
pub(crate) fn section_kind(s: &MemberSectionInfo) -> SectionKind {
    let (seg, name) = (trim16(&s.segname), trim16(&s.sectname));
    match s.flags & SECTION_TYPE {
        S_THREAD_LOCAL_REGULAR => return SectionKind::TlsData,
        S_THREAD_LOCAL_ZEROFILL => return SectionKind::TlsBss,
        S_THREAD_LOCAL_VARIABLES => return SectionKind::TlvDescriptors,
        _ => {}
    }
    match (seg, name) {
        (b"__TEXT", b"__text") => SectionKind::Text,
        (b"__TEXT", b"__eh_frame" | b"__compact_unwind") | (b"__LD", _) => SectionKind::Unwind,
        (b"__TEXT", _) => SectionKind::ReadOnly,
        (b"__DATA" | b"__DATA_CONST", _) if is_no_file_storage(s.flags) => SectionKind::Bss,
        (b"__DATA" | b"__DATA_CONST", _) => SectionKind::Data,
        _ => SectionKind::NonAlloc,
    }
}

/// The record of a Mach-O section.
fn section_record(s: &MemberSectionInfo) -> SectionRecord<'_> {
    SectionRecord {
        ordinal: u32::from(s.section_index),
        name: trim16(&s.sectname),
        segment: trim16(&s.segname),
        kind: section_kind(s),
        size: u64::from(s.size),
        align_log2: s.align,
        has_file_bytes: !is_no_file_storage(s.flags),
        addr: s.member_addr,
    }
}

/// The neutral kind of a `relocation_info` row; `None` for a type
/// this link does not patch (`SUBTRACTOR` pairs).
fn reloc_kind(e: &MemberRelocEntry) -> Option<RelocKind> {
    Some(match e.r_type {
        ARM64_RELOC_BRANCH26 => RelocKind::Branch26,
        ARM64_RELOC_PAGE21 => RelocKind::PageHi21,
        ARM64_RELOC_PAGEOFF12 => RelocKind::PageLo12,
        ARM64_RELOC_GOT_LOAD_PAGE21 => RelocKind::GotPageHi21,
        ARM64_RELOC_GOT_LOAD_PAGEOFF12 => RelocKind::GotPageLo12,
        ARM64_RELOC_TLVP_LOAD_PAGE21 => RelocKind::TlsHi,
        ARM64_RELOC_TLVP_LOAD_PAGEOFF12 => RelocKind::TlsLo,
        ARM64_RELOC_UNSIGNED if e.r_length == 3 && e.r_pcrel == 0 => RelocKind::Abs64,
        ARM64_RELOC_UNSIGNED if e.r_length == 2 && e.r_pcrel == 0 => RelocKind::Abs32,
        _ => return None,
    })
}

/// The rows of a reloc table as records, each `ARM64_RELOC_ADDEND`
/// folded into the row after it.
pub(crate) fn reloc_records(
    rows: &[MemberRelocEntry],
) -> Result<Vec<RelocRecord>, MemberRelocError> {
    let mut out = Vec::with_capacity(rows.len());
    let mut pending = 0i64;
    for e in rows {
        if e.r_type == ARM64_RELOC_ADDEND {
            // the 24-bit field is sign-extended, as ld64 reads it
            pending = i64::from((e.r_symbolnum << 8) as i32 >> 8);
            continue;
        }
        let kind = reloc_kind(e).ok_or(MemberRelocError::UnsupportedReloc {
            r_type: e.r_type,
            r_address: e.r_address,
        })?;
        let target = if e.r_extern != 0 {
            RelocTarget::Symbol(e.r_symbolnum)
        } else {
            RelocTarget::Section(e.r_symbolnum)
        };
        out.push(RelocRecord {
            site: e.r_address,
            target,
            kind,
            addend: core::mem::take(&mut pending),
        });
    }
    Ok(out)
}

impl<'a> MemberObject<'a> for MemberObj<'a> {
    type Error = MemberRelocError;

    fn parse(member: ArMember<'a>) -> Result<Self, MemberRelocError> {
        MemberObj::parse(member)
    }

    fn section_records(&self) -> Vec<SectionRecord<'_>> {
        self.sections().iter().map(section_record).collect()
    }

    fn text_ordinal(&self) -> Option<u32> {
        self.text_section().map(|s| u32::from(s.section_index))
    }

    fn reloc_records(&self, ordinal: u32) -> Result<Vec<RelocRecord>, MemberRelocError> {
        let Ok(ord) = u8::try_from(ordinal) else {
            return Ok(Vec::new());
        };
        reloc_records(&self.section_relocs(ord)?)
    }

    /// Debug (stab) rows are left out; no relocation names one.
    fn symbol_records(&self) -> Result<Vec<SymbolRecord<'_>>, MemberRelocError> {
        let Some(st) = self.symtab_if_any().map_err(MemberRelocError::Symtab)? else {
            return Ok(Vec::new());
        };
        let sections = self.sections();
        let mut out = Vec::with_capacity(st.nsyms as usize);
        for i in 0..st.nsyms {
            let sym = self.sym(&st, i);
            if sym.n_type & N_STAB != 0 {
                continue;
            }
            let name = self
                .sym_name(&st, i)
                .map_err(|e| MemberRelocError::Symtab(symtab_name_error(e, i as usize)))?;
            let external = sym.n_type & N_EXT != 0;
            let section = usize::from(sym.n_sect)
                .checked_sub(1)
                .and_then(|k| sections.get(k));
            let place = match sym.n_type & N_TYPE {
                N_UNDF if sym.n_value != 0 => SymbolPlace::Common {
                    size: sym.n_value,
                    align: 1 << ((self.n_desc(&st, i) >> 8) & 0x0f),
                },
                N_UNDF => SymbolPlace::Undefined,
                N_ABS => SymbolPlace::Absolute(sym.n_value),
                N_SECT => SymbolPlace::Section {
                    ordinal: u32::from(sym.n_sect),
                    offset: sym
                        .n_value
                        .wrapping_sub(section.map_or(0, |s| s.member_addr)),
                },
                n_type => {
                    return Err(MemberRelocError::UnsupportedSymbol { index: i, n_type });
                }
            };
            let scope = if !external {
                SymbolScope::Local
            } else if self.n_desc(&st, i) & N_WEAK_DEF != 0 {
                SymbolScope::Weak
            } else {
                SymbolScope::Global
            };
            let is_tls = section.is_some_and(|s| {
                matches!(section_kind(s), SectionKind::TlsData | SectionKind::TlsBss)
            });
            out.push(SymbolRecord {
                index: i,
                name: name.as_bytes(),
                scope,
                place,
                is_tls,
            });
        }
        Ok(out)
    }

    fn section_payload_into(&self, ordinal: u32, buf: &mut Vec<u8>) {
        if let Ok(ord) = u8::try_from(ordinal)
            && let Some(s) = self.sections().get(usize::from(ord).wrapping_sub(1))
            && !is_no_file_storage(s.flags)
        {
            self.payload_into(ord, buf);
        }
    }
}

#[cfg(test)]
mod tests {
    use torajs_macho::{
        ARM64_RELOC_SUBTRACTOR, LC_SEGMENT_64, LC_SYMTAB, MH_MAGIC_64, S_REGULAR, S_ZEROFILL,
    };

    use super::*;
    use crate::macho::read::archive::MemberName;

    /// `relocation_info` with the bit fields packed as
    /// `<mach-o/reloc.h>` lays them out.
    fn reloc(r_address: u32, sym: u32, pcrel: u32, length: u32, external: u32, t: u8) -> [u8; 8] {
        let word = sym | pcrel << 24 | length << 25 | external << 27 | u32::from(t) << 28;
        let mut b = [0u8; 8];
        b[..4].copy_from_slice(&r_address.to_le_bytes());
        b[4..].copy_from_slice(&word.to_le_bytes());
        b
    }

    /// Three sections (`__TEXT,__text` with `relocs`, `__DATA,__bss`,
    /// `__DATA,__thread_vars`) and five nlist rows.
    fn object(relocs: &[[u8; 8]]) -> Vec<u8> {
        let sections: [(&str, &str, u64, u32); 3] = [
            ("__text", "__TEXT", 0, S_REGULAR),
            ("__bss", "__DATA", 0x100, S_ZEROFILL),
            ("__thread_vars", "__DATA", 0x200, S_THREAD_LOCAL_VARIABLES),
        ];
        let rows: [(&str, u8, u8, u16, u64); 5] = [
            ("_f", N_SECT | N_EXT, 1, 0, 0x10),
            ("_w", N_SECT | N_EXT, 2, N_WEAK_DEF, 0x108),
            ("_u", N_UNDF | N_EXT, 0, 0, 0),
            ("_c", N_UNDF | N_EXT, 0, 3 << 8, 16),
            ("ltmp0", N_SECT, 1, 0, 0x20),
        ];
        let seg_size = 72 + sections.len() * 80;
        let symtab_cmd = 32 + seg_size;
        let text_at = symtab_cmd + 24;
        let reloff = text_at + 16;
        let symoff = reloff + relocs.len() * 8;
        let stroff = symoff + rows.len() * 16;
        let mut b = vec![0u8; stroff];
        b[0..4].copy_from_slice(&MH_MAGIC_64.to_le_bytes());
        b[16..20].copy_from_slice(&2u32.to_le_bytes());
        b[32..36].copy_from_slice(&LC_SEGMENT_64.to_le_bytes());
        b[36..40].copy_from_slice(&(seg_size as u32).to_le_bytes());
        b[96..100].copy_from_slice(&(sections.len() as u32).to_le_bytes());
        for (i, (sect, seg, addr, flags)) in sections.iter().enumerate() {
            let s = 32 + 72 + i * 80;
            b[s..s + sect.len()].copy_from_slice(sect.as_bytes());
            b[s + 16..s + 16 + seg.len()].copy_from_slice(seg.as_bytes());
            b[s + 32..s + 40].copy_from_slice(&addr.to_le_bytes());
            b[s + 40..s + 48].copy_from_slice(&16u64.to_le_bytes());
            b[s + 52..s + 56].copy_from_slice(&3u32.to_le_bytes());
            b[s + 64..s + 68].copy_from_slice(&flags.to_le_bytes());
            if i == 0 {
                b[s + 48..s + 52].copy_from_slice(&(text_at as u32).to_le_bytes());
                b[s + 56..s + 60].copy_from_slice(&(reloff as u32).to_le_bytes());
                b[s + 60..s + 64].copy_from_slice(&(relocs.len() as u32).to_le_bytes());
            }
        }
        let mut strtab = vec![0u8];
        for (i, (name, t, sect, desc, value)) in rows.iter().enumerate() {
            let p = symoff + i * 16;
            b[p..p + 4].copy_from_slice(&(strtab.len() as u32).to_le_bytes());
            strtab.extend_from_slice(name.as_bytes());
            strtab.push(0);
            b[p + 4] = *t;
            b[p + 5] = *sect;
            b[p + 6..p + 8].copy_from_slice(&desc.to_le_bytes());
            b[p + 8..p + 16].copy_from_slice(&value.to_le_bytes());
        }
        for (i, r) in relocs.iter().enumerate() {
            b[reloff + i * 8..reloff + i * 8 + 8].copy_from_slice(r);
        }
        let c = symtab_cmd;
        for (k, v) in [
            LC_SYMTAB,
            24,
            symoff as u32,
            rows.len() as u32,
            stroff as u32,
            strtab.len() as u32,
        ]
        .iter()
        .enumerate()
        {
            b[c + 4 * k..c + 4 * k + 4].copy_from_slice(&v.to_le_bytes());
        }
        b.extend_from_slice(&strtab);
        b
    }

    fn parse(bytes: &[u8]) -> MemberObj<'_> {
        MemberObj::parse(ArMember {
            name: MemberName::new("m.o"),
            data: bytes,
        })
        .unwrap()
    }

    #[test]
    fn sections_classify_by_type_bits_then_names() {
        let o = object(&[]);
        let obj = parse(&o);
        let recs = obj.section_records();
        let kinds: Vec<_> = recs
            .iter()
            .map(|r| (r.ordinal, r.kind, r.has_file_bytes))
            .collect();
        assert_eq!(
            kinds,
            [
                (1, SectionKind::Text, true),
                (2, SectionKind::Bss, false),
                (3, SectionKind::TlvDescriptors, true)
            ]
        );
        assert_eq!(
            (recs[0].name, recs[0].segment),
            (&b"__text"[..], &b"__TEXT"[..])
        );
        assert_eq!(
            (recs[1].addr, recs[1].align_log2, recs[1].size),
            (0x100, 3, 16)
        );
        assert_eq!(obj.text_ordinal(), Some(1));
    }

    #[test]
    fn addend_rows_fold_into_the_reloc_they_precede() {
        let o = object(&[
            reloc(0, 0xff_fff8, 0, 2, 0, ARM64_RELOC_ADDEND),
            reloc(0, 0, 1, 2, 1, ARM64_RELOC_PAGE21),
            reloc(4, 2, 1, 2, 1, ARM64_RELOC_BRANCH26),
            reloc(8, 2, 0, 3, 0, ARM64_RELOC_UNSIGNED),
        ]);
        let obj = parse(&o);
        assert_eq!(
            obj.reloc_records(1).unwrap(),
            [
                RelocRecord {
                    site: 0,
                    target: RelocTarget::Symbol(0),
                    kind: RelocKind::PageHi21,
                    addend: -8
                },
                RelocRecord {
                    site: 4,
                    target: RelocTarget::Symbol(2),
                    kind: RelocKind::Branch26,
                    addend: 0
                },
                RelocRecord {
                    site: 8,
                    target: RelocTarget::Section(2),
                    kind: RelocKind::Abs64,
                    addend: 0
                },
            ]
        );
        assert_eq!(obj.reloc_records(2).unwrap(), []);
        assert_eq!(obj.reloc_records(300).unwrap(), []);
    }

    #[test]
    fn a_subtractor_pair_is_refused_by_name() {
        let o = object(&[reloc(0, 1, 0, 3, 1, ARM64_RELOC_SUBTRACTOR)]);
        assert_eq!(
            parse(&o).reloc_records(1).unwrap_err(),
            MemberRelocError::UnsupportedReloc {
                r_type: ARM64_RELOC_SUBTRACTOR,
                r_address: 0
            }
        );
    }

    #[test]
    fn symbols_carry_scope_place_and_tls() {
        let o = object(&[]);
        let obj = parse(&o);
        let syms = obj.symbol_records().unwrap();
        let rows: Vec<_> = syms
            .iter()
            .map(|s| (s.index, s.name, s.scope, s.place))
            .collect();
        assert_eq!(
            rows,
            [
                (
                    0,
                    &b"_f"[..],
                    SymbolScope::Global,
                    SymbolPlace::Section {
                        ordinal: 1,
                        offset: 0x10
                    }
                ),
                (
                    1,
                    b"_w",
                    SymbolScope::Weak,
                    SymbolPlace::Section {
                        ordinal: 2,
                        offset: 8
                    }
                ),
                (2, b"_u", SymbolScope::Global, SymbolPlace::Undefined),
                (
                    3,
                    b"_c",
                    SymbolScope::Global,
                    SymbolPlace::Common { size: 16, align: 8 }
                ),
                (
                    4,
                    b"ltmp0",
                    SymbolScope::Local,
                    SymbolPlace::Section {
                        ordinal: 1,
                        offset: 0x20
                    }
                ),
            ]
        );
        assert!(syms.iter().all(|s| !s.is_tls));
    }

    #[test]
    fn payload_of_a_zerofill_section_is_nothing() {
        let o = object(&[]);
        let obj = parse(&o);
        let mut buf = Vec::new();
        obj.section_payload_into(1, &mut buf);
        assert_eq!(buf.len(), 16);
        obj.section_payload_into(2, &mut buf);
        assert_eq!(buf.len(), 16);
    }
}
