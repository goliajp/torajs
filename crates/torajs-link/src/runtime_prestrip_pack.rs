//! Pack a pre-stripped member's file: the cut leaves every relocation
//! table at its old place with zeros where the relocs it dropped were,
//! so the file keeps the room of the whole table behind each count
//! ([`crate::dead_strip_cut::Cut::write`]). The member is rewritten
//! with its section contents, relocation tables, nlist and string
//! table one after another in file order, each on its own alignment,
//! and every offset a load command carries moved to where its bytes
//! now are. The data-in-code table and the linker optimization hints
//! name addresses in code the cut has moved, so both are dropped; a
//! member with any other table a load command names is refused.

use torajs_macho::{
    LC_CODE_SIGNATURE, LC_DATA_IN_CODE, LC_DYLD_CHAINED_FIXUPS, LC_DYLD_EXPORTS_TRIE,
    LC_DYLIB_CODE_SIGN_DRS, LC_FUNCTION_STARTS, LC_LINKER_OPTIMIZATION_HINT, LC_SEGMENT_SPLIT_INFO,
    S_THREAD_LOCAL_ZEROFILL, S_ZEROFILL, SECTION_TYPE,
};

use crate::dead_strip_rewrite::scan_load_commands;

/// A run of file bytes a load command points at: `patch` is the file
/// position of the `u32` offset naming it.
struct Span {
    start: usize,
    len: usize,
    align: usize,
    patch: usize,
}

fn rd32(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}

fn put32(b: &mut [u8], o: usize, v: u32) {
    b[o..o + 4].copy_from_slice(&v.to_le_bytes());
}

fn put64(b: &mut [u8], o: usize, v: u64) {
    b[o..o + 8].copy_from_slice(&v.to_le_bytes());
}

/// File positions of the `linkedit_data_command`s whose table the
/// pack drops (data in code, optimization hints); any other one that
/// names bytes is an error.
fn dropped_tables(bytes: &[u8]) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    let mut at = 32;
    for _ in 0..rd32(bytes, 16) {
        let cmd = rd32(bytes, at);
        match cmd {
            LC_DATA_IN_CODE | LC_LINKER_OPTIMIZATION_HINT => out.push(at),
            LC_CODE_SIGNATURE
            | LC_SEGMENT_SPLIT_INFO
            | LC_FUNCTION_STARTS
            | LC_DYLIB_CODE_SIGN_DRS
            | LC_DYLD_EXPORTS_TRIE
            | LC_DYLD_CHAINED_FIXUPS
                if rd32(bytes, at + 12) != 0 =>
            {
                return Err(format!("load command {cmd:#x} names a table"));
            }
            _ => {}
        }
        at += rd32(bytes, at + 4) as usize;
    }
    Ok(out)
}

/// The member with no bytes between its spans beyond alignment.
pub(crate) fn pack_member(bytes: &[u8]) -> Result<Vec<u8>, String> {
    let (seg_positions, symtab_pos, dysymtab_pos, sects) = scan_load_commands(bytes)?;
    if let Some(p) = dysymtab_pos
        && [32, 40, 48, 56, 64, 72]
            .iter()
            .any(|&f| rd32(bytes, p + f) != 0)
    {
        return Err("LC_DYSYMTAB names a table".into());
    }
    let dropped = dropped_tables(bytes)?;
    let mut spans = Vec::new();
    let mut sections = Vec::new();
    let mut cleared = Vec::new();
    for s in &sects {
        let kind = s.flags & SECTION_TYPE;
        // an empty section keeps an offset inside the file: where its
        // bytes would start
        if s.offset != 0 && kind != S_ZEROFILL && kind != S_THREAD_LOCAL_ZEROFILL {
            sections.push(spans.len());
            spans.push(Span {
                start: s.offset as usize,
                len: s.size as usize,
                align: 1 << s.align,
                patch: s.hdr_pos + 48,
            });
        }
        // a cut that dropped every reloc of a section left its count 0
        // and its offset where the table was
        if s.nreloc != 0 {
            spans.push(Span {
                start: s.reloff as usize,
                len: s.nreloc as usize * 8,
                align: 8,
                patch: s.hdr_pos + 56,
            });
        } else {
            cleared.push(s.hdr_pos + 56);
        }
    }
    if let Some(sp) = symtab_pos {
        let (symoff, nsyms) = (rd32(bytes, sp + 8), rd32(bytes, sp + 12));
        let (stroff, strsize) = (rd32(bytes, sp + 16), rd32(bytes, sp + 20));
        spans.push(Span {
            start: symoff as usize,
            len: nsyms as usize * 16,
            align: 8,
            patch: sp + 8,
        });
        spans.push(Span {
            start: stroff as usize,
            len: strsize as usize,
            align: 1,
            patch: sp + 16,
        });
    }
    let mut order: Vec<usize> = (0..spans.len()).collect();
    // an empty section may sit where the next span starts
    order.sort_by_key(|&i| (spans[i].start, spans[i].len));
    let header = 32 + rd32(bytes, 20) as usize;
    let mut out = bytes[..header].to_vec();
    let mut placed = vec![0usize; spans.len()];
    for p in cleared {
        put32(&mut out, p, 0);
    }
    for p in dropped {
        put32(&mut out, p + 8, 0);
        put32(&mut out, p + 12, 0);
    }
    let (mut end, mut was) = (header, header);
    for i in order {
        let s = &spans[i];
        if s.len != 0 && s.start < was {
            return Err(format!("span at {} overlaps the bytes before it", s.start));
        }
        was = was.max(s.start + s.len);
        let at = end.next_multiple_of(s.align);
        out.resize(at, 0);
        out.extend_from_slice(&bytes[s.start..s.start + s.len]);
        put32(&mut out, s.patch, at as u32);
        placed[i] = at;
        end = at + s.len;
    }
    // the segment spans the section contents, as the assembler wrote it
    let lo = sections.iter().map(|&i| placed[i]).min().unwrap_or(0);
    let hi = sections
        .iter()
        .map(|&i| placed[i] + spans[i].len)
        .max()
        .unwrap_or(0);
    for &p in &seg_positions {
        put64(&mut out, p + 40, lo as u64);
        put64(&mut out, p + 48, (hi - lo) as u64);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archives_merge::merge_archive_indexes;

    /// Every table a load command of a pre-stripped member names lies
    /// inside the member, and the tables of entries are 8-aligned.
    #[test]
    fn prestripped_members_name_only_their_own_bytes() {
        let original = torajs_core::staticlibs::TORAJS_RUNTIME_IMAGE;
        let pre = crate::runtime_prestrip::prestrip_image(original).unwrap();
        let merged = merge_archive_indexes(&pre).unwrap();
        let mut members = 0;
        for a in 0..merged.archive_count() {
            for m in 0..merged.member_count(a) {
                let b = merged.member(a, m).data;
                let (_, symtab, _, sects) = scan_load_commands(b).unwrap();
                let inside = |off: u32, len: usize| off as usize + len <= b.len();
                for s in &sects {
                    let kind = s.flags & SECTION_TYPE;
                    if kind == S_ZEROFILL || kind == S_THREAD_LOCAL_ZEROFILL {
                        assert_eq!(s.offset, 0);
                    } else if s.size != 0 {
                        assert!(inside(s.offset, s.size as usize));
                    }
                    if s.nreloc == 0 {
                        assert_eq!(s.reloff, 0);
                    } else {
                        assert!(inside(s.reloff, s.nreloc as usize * 8));
                        assert_eq!(s.reloff % 8, 0);
                    }
                }
                if let Some(sp) = symtab {
                    let (symoff, nsyms) = (rd32(b, sp + 8), rd32(b, sp + 12));
                    assert!(inside(symoff, nsyms as usize * 16));
                    assert_eq!(symoff % 8, 0);
                    assert!(inside(rd32(b, sp + 16), rd32(b, sp + 20) as usize));
                }
                for p in dropped_tables(b).unwrap() {
                    let (off, len) = (rd32(b, p + 8), rd32(b, p + 12));
                    assert!(inside(off, len as usize));
                }
                members += 1;
            }
        }
        assert!(members > 300, "{members} members");
    }
}
