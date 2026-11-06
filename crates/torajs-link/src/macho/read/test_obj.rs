//! Hand-built Mach-O member objects for tests: any CPU, any sections,
//! raw reloc entries and nlist rows, as an assembler would leave them.

use torajs_macho::{
    LC_SEGMENT_64, LC_SYMTAB, MH_MAGIC_64, MH_OBJECT, MH_SUBSECTIONS_VIA_SYMBOLS, MachHeader64,
    NLIST_64_SIZE, SECTION_64_SIZE,
};

use crate::macho::read::archive::{AR_HEADER_SIZE, AR_MAGIC};
use crate::macho::read::member_obj::MemberObj;

pub(crate) struct Sect {
    pub(crate) seg: &'static str,
    pub(crate) name: &'static str,
    pub(crate) addr: u64,
    pub(crate) align: u32,
    pub(crate) flags: u32,
    pub(crate) bytes: Vec<u8>,
    /// `(r_address, packed info word)`
    pub(crate) relocs: Vec<(u32, u32)>,
}

/// The packed second word of a `relocation_info`.
pub(crate) fn info(symbolnum: u32, pcrel: bool, length: u8, ext: bool, r_type: u8) -> u32 {
    symbolnum
        | u32::from(pcrel) << 24
        | u32::from(length) << 25
        | u32::from(ext) << 27
        | u32::from(r_type) << 28
}

fn put(b: &mut [u8], at: usize, v: &[u8]) {
    b[at..at + v.len()].copy_from_slice(v);
}

fn name16(s: &str) -> [u8; 16] {
    let mut n = [0u8; 16];
    n[..s.len()].copy_from_slice(s.as_bytes());
    n
}

/// A `cputype` object of `sects` (payloads in order, then the reloc
/// tables) and the nlist rows `(name, n_type, n_sect, n_value)`.
pub(crate) fn object(cputype: u32, sects: &[Sect], rows: &[(&str, u8, u8, u64)]) -> Vec<u8> {
    let seg_size = 72 + SECTION_64_SIZE as usize * sects.len();
    let cmds = seg_size + 24;
    let mut off = MachHeader64::SIZE + cmds;
    let mut payload = Vec::new();
    for s in sects {
        payload.push(off);
        off += s.bytes.len();
    }
    let mut reloff = Vec::new();
    for s in sects {
        reloff.push(off);
        off += s.relocs.len() * 8;
    }
    let symoff = off;
    let mut strtab = vec![0u8];
    let mut strx = Vec::new();
    for r in rows {
        strx.push(strtab.len() as u32);
        strtab.extend_from_slice(r.0.as_bytes());
        strtab.push(0);
    }
    let stroff = symoff + rows.len() * NLIST_64_SIZE as usize;
    let mut b = vec![0u8; stroff + strtab.len()];
    put(&mut b, 0, &MH_MAGIC_64.to_le_bytes());
    put(&mut b, 4, &cputype.to_le_bytes());
    put(&mut b, 12, &MH_OBJECT.to_le_bytes());
    put(&mut b, 16, &2u32.to_le_bytes());
    put(&mut b, 20, &(cmds as u32).to_le_bytes());
    put(&mut b, 24, &MH_SUBSECTIONS_VIA_SYMBOLS.to_le_bytes());
    let seg = MachHeader64::SIZE;
    put(&mut b, seg, &LC_SEGMENT_64.to_le_bytes());
    put(&mut b, seg + 4, &(seg_size as u32).to_le_bytes());
    put(&mut b, seg + 64, &(sects.len() as u32).to_le_bytes());
    for (i, s) in sects.iter().enumerate() {
        let p = seg + 72 + i * SECTION_64_SIZE as usize;
        put(&mut b, p, &name16(s.name));
        put(&mut b, p + 16, &name16(s.seg));
        put(&mut b, p + 32, &s.addr.to_le_bytes());
        put(&mut b, p + 40, &(s.bytes.len() as u64).to_le_bytes());
        put(&mut b, p + 48, &(payload[i] as u32).to_le_bytes());
        put(&mut b, p + 52, &s.align.to_le_bytes());
        if !s.relocs.is_empty() {
            put(&mut b, p + 56, &(reloff[i] as u32).to_le_bytes());
        }
        put(&mut b, p + 60, &(s.relocs.len() as u32).to_le_bytes());
        put(&mut b, p + 64, &s.flags.to_le_bytes());
        put(&mut b, payload[i], &s.bytes);
        for (k, &(addr, inf)) in s.relocs.iter().enumerate() {
            put(&mut b, reloff[i] + k * 8, &addr.to_le_bytes());
            put(&mut b, reloff[i] + k * 8 + 4, &inf.to_le_bytes());
        }
    }
    let st = seg + seg_size;
    put(&mut b, st, &LC_SYMTAB.to_le_bytes());
    put(&mut b, st + 4, &24u32.to_le_bytes());
    put(&mut b, st + 8, &(symoff as u32).to_le_bytes());
    put(&mut b, st + 12, &(rows.len() as u32).to_le_bytes());
    put(&mut b, st + 16, &(stroff as u32).to_le_bytes());
    put(&mut b, st + 20, &(strtab.len() as u32).to_le_bytes());
    for (k, r) in rows.iter().enumerate() {
        let p = symoff + k * NLIST_64_SIZE as usize;
        put(&mut b, p, &strx[k].to_le_bytes());
        b[p + 4] = r.1;
        b[p + 5] = r.2;
        put(&mut b, p + 8, &r.3.to_le_bytes());
    }
    put(&mut b, stroff, &strtab);
    b
}

/// A one-member archive of `data`.
pub(crate) fn archive(data: &[u8]) -> Vec<u8> {
    let mut out = AR_MAGIC.to_vec();
    let mut header = [b' '; AR_HEADER_SIZE];
    header[..3].copy_from_slice(b"a.o");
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

/// The one member of `archive` parsed.
pub(crate) fn member_obj(archive: &[u8]) -> MemberObj<'_> {
    let members = crate::macho::read::archive::parse_archive(archive).unwrap();
    MemberObj::parse(members[0]).unwrap()
}
