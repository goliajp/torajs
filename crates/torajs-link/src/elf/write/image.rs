//! The bytes of a statically linked `ET_EXEC` for AArch64 Linux, from
//! segments already laid out: the ELF header, one program header per
//! segment (`PT_LOAD` for each loaded one, `PT_TLS` for the
//! thread-local template, `PT_GNU_STACK` for a non-executable stack),
//! the segment bytes, then section headers naming each segment so
//! `readelf` and a debugger find them. The kernel reads only the
//! program headers.
//!
//! Layout contract (what the caller's addresses must satisfy, checked
//! here): the first loaded segment holds the headers at its start, and
//! segments come in rising address order. File offsets are the
//! writer's: each segment lands at the first position after the
//! previous one's bytes that is congruent with its address modulo
//! [`Elf64::PAGE`](crate::format::Elf64), as the loader requires.

use torajs_elf::{
    EI_CLASS, EI_DATA, EI_NIDENT, EI_VERSION, ELFCLASS64, ELFDATA2LSB, ELFMAG, EM_AARCH64, ET_EXEC,
    EV_CURRENT, Elf64Ehdr, Elf64Phdr, Elf64Shdr, PF_R, PF_W, PF_X, PT_GNU_STACK, PT_LOAD, PT_TLS,
    SHF_ALLOC, SHF_EXECINSTR, SHF_TLS, SHF_WRITE, SHT_NOBITS, SHT_PROGBITS, SHT_STRTAB,
};

use crate::format::{Elf64, ObjectFormat};

/// A loaded segment: `bytes` at `vaddr`, `memsz - bytes.len()` zero
/// bytes after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Segment {
    /// Name of the section header that describes it (`.text`,
    /// `.data`, ...).
    pub name: &'static str,
    pub vaddr: u64,
    pub bytes: Vec<u8>,
    pub memsz: u64,
    /// `PF_R` / `PF_W` / `PF_X` bits.
    pub flags: u32,
}

/// The thread-local template: `filesz` initialised bytes at `vaddr`
/// inside a loaded segment, `memsz - filesz` zero bytes after them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TlsTemplate {
    pub vaddr: u64,
    pub filesz: u64,
    pub memsz: u64,
    pub align: u64,
}

/// An executable image to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElfImage {
    pub entry: u64,
    /// In rising address order; the first one starts with the headers.
    pub segments: Vec<Segment>,
    pub tls: Option<TlsTemplate>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ElfImageError {
    NoSegments,
    /// Segment `index` is not page-congruent with its file offset,
    /// or does not come after the one before it.
    Misplaced {
        index: usize,
    },
    /// The first segment's bytes do not leave room for the headers
    /// the writer puts in front of them.
    HeadersOverrun {
        room: usize,
        need: usize,
    },
    /// The thread-local template's initialised bytes do not lie inside
    /// the file bytes of one segment.
    TlsOutsideSegments,
}

/// Size of the ELF header and the program headers of `image`.
pub fn headers_size(image: &ElfImage) -> usize {
    Elf64Ehdr::SIZE + phdr_count(image) * Elf64Phdr::SIZE
}

fn phdr_count(image: &ElfImage) -> usize {
    image.segments.len() + usize::from(image.tls.is_some()) + 1
}

/// Each segment's file offset: the first at 0, each next one at the
/// first position after the previous segment's bytes that is
/// page-congruent with its address, so a page gap in memory costs no
/// file bytes.
fn file_offsets(image: &ElfImage) -> Result<Vec<u64>, ElfImageError> {
    let first = image.segments.first().ok_or(ElfImageError::NoSegments)?;
    let need = headers_size(image);
    let room = first.bytes.len();
    if room < need || first.bytes[..need].iter().any(|&b| b != 0) {
        return Err(ElfImageError::HeadersOverrun { room, need });
    }
    let mut offsets = Vec::with_capacity(image.segments.len());
    let (mut end, mut file_end) = (0u64, 0u64);
    for (index, s) in image.segments.iter().enumerate() {
        if (index > 0 && s.vaddr < end) || s.memsz < s.bytes.len() as u64 {
            return Err(ElfImageError::Misplaced { index });
        }
        let phase = s.vaddr % Elf64::PAGE;
        let mut off = file_end - file_end % Elf64::PAGE + phase;
        if off < file_end {
            off += Elf64::PAGE;
        }
        offsets.push(off);
        end = s.vaddr + s.memsz;
        file_end = off + s.bytes.len() as u64;
    }
    Ok(offsets)
}

/// Write `image` as an `ET_EXEC` file.
pub fn write_elf(image: &ElfImage) -> Result<Vec<u8>, ElfImageError> {
    let offsets = file_offsets(image)?;
    let tls_off = image
        .tls
        .map(|t| tls_offset(image, &offsets, t))
        .transpose()?;
    let mut out = Vec::new();
    for (s, &off) in image.segments.iter().zip(&offsets) {
        out.resize(off as usize, 0);
        out.extend_from_slice(&s.bytes);
    }
    let shoff = out.len().next_multiple_of(8);
    out.resize(shoff, 0);
    let (shdrs, shstrtab) = section_headers(image, &offsets, tls_off, shoff);
    out.extend_from_slice(&shstrtab);
    let sh_at = out.len().next_multiple_of(8);
    out.resize(sh_at, 0);
    for h in &shdrs {
        out.extend_from_slice(&h.to_bytes());
    }

    let phdrs = program_headers(image, &offsets, tls_off);
    let mut ident = [0u8; EI_NIDENT];
    ident[..4].copy_from_slice(&ELFMAG);
    (ident[EI_CLASS], ident[EI_DATA], ident[EI_VERSION]) = (ELFCLASS64, ELFDATA2LSB, EV_CURRENT);
    let eh = Elf64Ehdr {
        ident,
        kind: ET_EXEC,
        machine: EM_AARCH64,
        version: u32::from(EV_CURRENT),
        entry: image.entry,
        phoff: Elf64Ehdr::SIZE as u64,
        shoff: sh_at as u64,
        flags: 0,
        ehsize: Elf64Ehdr::SIZE as u16,
        phentsize: Elf64Phdr::SIZE as u16,
        phnum: phdrs.len() as u16,
        shentsize: Elf64Shdr::SIZE as u16,
        shnum: shdrs.len() as u16,
        shstrndx: (shdrs.len() - 1) as u16,
    };
    out[..Elf64Ehdr::SIZE].copy_from_slice(&eh.to_bytes());
    let mut at = Elf64Ehdr::SIZE;
    for p in &phdrs {
        out[at..at + Elf64Phdr::SIZE].copy_from_slice(&p.to_bytes());
        at += Elf64Phdr::SIZE;
    }
    Ok(out)
}

/// A `PT_LOAD` per segment, `PT_TLS` for the template at file offset
/// `tls_off`, `PT_GNU_STACK`.
fn program_headers(image: &ElfImage, offsets: &[u64], tls_off: Option<u64>) -> Vec<Elf64Phdr> {
    let mut phdrs = Vec::with_capacity(phdr_count(image));
    for (s, &off) in image.segments.iter().zip(offsets) {
        phdrs.push(Elf64Phdr {
            kind: PT_LOAD,
            flags: s.flags,
            offset: off,
            vaddr: s.vaddr,
            paddr: s.vaddr,
            filesz: s.bytes.len() as u64,
            memsz: s.memsz,
            align: Elf64::PAGE,
        });
    }
    if let (Some(t), Some(offset)) = (image.tls, tls_off) {
        phdrs.push(Elf64Phdr {
            kind: PT_TLS,
            flags: PF_R,
            offset,
            vaddr: t.vaddr,
            paddr: t.vaddr,
            filesz: t.filesz,
            memsz: t.memsz,
            align: t.align,
        });
    }
    phdrs.push(Elf64Phdr {
        kind: PT_GNU_STACK,
        flags: PF_R | PF_W,
        offset: 0,
        vaddr: 0,
        paddr: 0,
        filesz: 0,
        memsz: 0,
        align: 16,
    });
    phdrs
}

/// The file offset of the TLS template, whose initialised bytes lie in
/// the file bytes of the segment holding it.
fn tls_offset(image: &ElfImage, offsets: &[u64], t: TlsTemplate) -> Result<u64, ElfImageError> {
    image
        .segments
        .iter()
        .zip(offsets)
        .find(|(s, _)| s.vaddr <= t.vaddr && t.vaddr + t.filesz <= s.vaddr + s.bytes.len() as u64)
        .map(|(s, &off)| off + (t.vaddr - s.vaddr))
        .ok_or(ElfImageError::TlsOutsideSegments)
}

/// One section header per segment (its file bytes, then a `.bss`-like
/// `SHT_NOBITS` tail when `memsz` is larger), `.tdata` / `.tbss` for
/// the TLS template at file offset `tls_off`, and `.shstrtab` last;
/// with the name table at file offset `shstrtab_off`.
fn section_headers(
    image: &ElfImage,
    offsets: &[u64],
    tls_off: Option<u64>,
    shstrtab_off: usize,
) -> (Vec<Elf64Shdr>, Vec<u8>) {
    let mut names = vec![0u8];
    let mut name = |n: &str| {
        let at = names.len() as u32;
        names.extend_from_slice(n.as_bytes());
        names.push(0);
        at
    };
    let header = |name, kind, flags, addr, offset, size, addralign| Elf64Shdr {
        name,
        kind,
        flags,
        addr,
        offset,
        size,
        link: 0,
        info: 0,
        addralign,
        entsize: 0,
    };
    let mut out = vec![header(0, 0, 0, 0, 0, 0, 0)];
    for (s, &off) in image.segments.iter().zip(offsets) {
        let flags = SHF_ALLOC
            | if s.flags & PF_W != 0 { SHF_WRITE } else { 0 }
            | if s.flags & PF_X != 0 {
                SHF_EXECINSTR
            } else {
                0
            };
        let filesz = s.bytes.len() as u64;
        if filesz > 0 {
            out.push(header(
                name(s.name),
                SHT_PROGBITS,
                flags,
                s.vaddr,
                off,
                filesz,
                16,
            ));
        }
        if s.memsz > filesz {
            let n = name(if filesz > 0 { ".bss" } else { s.name });
            let (addr, size) = (s.vaddr + filesz, s.memsz - filesz);
            out.push(header(n, SHT_NOBITS, flags, addr, off + filesz, size, 16));
        }
    }
    if let (Some(t), Some(off)) = (image.tls, tls_off) {
        let flags = SHF_ALLOC | SHF_WRITE | SHF_TLS;
        if t.filesz > 0 {
            out.push(header(
                name(".tdata"),
                SHT_PROGBITS,
                flags,
                t.vaddr,
                off,
                t.filesz,
                t.align,
            ));
        }
        if t.memsz > t.filesz {
            let (addr, size) = (t.vaddr + t.filesz, t.memsz - t.filesz);
            out.push(header(
                name(".tbss"),
                SHT_NOBITS,
                flags,
                addr,
                off + t.filesz,
                size,
                t.align,
            ));
        }
    }
    let n = name(".shstrtab");
    let size = names.len() as u64;
    out.push(header(n, SHT_STRTAB, 0, 0, shstrtab_off as u64, size, 1));
    (out, names)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> ElfImage {
        let base = Elf64::IMAGE_BASE;
        let mut text = vec![0u8; 0x200];
        text[0x1f0..0x1f4].copy_from_slice(&0xd65f03c0u32.to_le_bytes());
        ElfImage {
            entry: base + 0x1f0,
            segments: vec![
                Segment {
                    name: ".text",
                    vaddr: base,
                    bytes: text,
                    memsz: 0x200,
                    flags: PF_R | PF_X,
                },
                Segment {
                    name: ".data",
                    vaddr: base + Elf64::PAGE + 0x200,
                    bytes: vec![7; 0x40],
                    memsz: 0x100,
                    flags: PF_R | PF_W,
                },
            ],
            tls: Some(TlsTemplate {
                vaddr: base + Elf64::PAGE + 0x210,
                filesz: 0x10,
                memsz: 0x30,
                align: 8,
            }),
        }
    }

    #[test]
    fn headers_say_what_the_segments_are() {
        let image = sample();
        let bytes = write_elf(&image).unwrap();
        let eh = Elf64Ehdr::parse(&bytes).unwrap();
        assert_eq!(
            (eh.kind, eh.machine, eh.entry),
            (ET_EXEC, EM_AARCH64, image.entry)
        );
        assert_eq!((eh.phoff, eh.phnum), (64, 4));
        let phdr = |i: usize| Elf64Phdr::parse(&bytes[64 + i * 56..]).unwrap();
        let text = phdr(0);
        assert_eq!(
            (text.kind, text.flags, text.offset),
            (PT_LOAD, PF_R | PF_X, 0)
        );
        assert_eq!(
            (text.vaddr, text.filesz, text.memsz),
            (Elf64::IMAGE_BASE, 0x200, 0x200)
        );
        assert_eq!(text.align, Elf64::PAGE);
        let data = phdr(1);
        assert_eq!((data.kind, data.flags), (PT_LOAD, PF_R | PF_W));
        // the page gap between the segments costs no file bytes
        assert_eq!(data.offset, 0x200);
        assert_eq!(data.vaddr % Elf64::PAGE, data.offset % Elf64::PAGE);
        assert_eq!((data.filesz, data.memsz), (0x40, 0x100));
        let tls = phdr(2);
        assert_eq!(
            (tls.kind, tls.filesz, tls.memsz, tls.align),
            (PT_TLS, 0x10, 0x30, 8)
        );
        assert_eq!(tls.offset, 0x210);
        let stack = phdr(3);
        assert_eq!((stack.kind, stack.flags), (PT_GNU_STACK, PF_R | PF_W));
        // the segment bytes sit where the program headers say
        assert_eq!(&bytes[0x1f0..0x1f4], &0xd65f03c0u32.to_le_bytes());
        assert_eq!(&bytes[data.offset as usize..][..0x40], &[7u8; 0x40][..]);
        assert_eq!(headers_size(&image), 64 + 4 * 56);
    }

    #[test]
    fn section_headers_name_the_segments() {
        let bytes = write_elf(&sample()).unwrap();
        let eh = Elf64Ehdr::parse(&bytes).unwrap();
        let shdrs: Vec<Elf64Shdr> = (0..eh.shnum)
            .map(|i| Elf64Shdr::parse(&bytes[eh.shoff as usize + usize::from(i) * 64..]).unwrap())
            .collect();
        let strtab = &shdrs[usize::from(eh.shstrndx)];
        let names: Vec<String> = shdrs
            .iter()
            .map(|h| {
                let at = strtab.offset as usize + h.name as usize;
                let end = bytes[at..].iter().position(|&b| b == 0).unwrap();
                String::from_utf8(bytes[at..at + end].to_vec()).unwrap()
            })
            .collect();
        assert_eq!(
            names,
            ["", ".text", ".data", ".bss", ".tdata", ".tbss", ".shstrtab"]
        );
        assert_eq!(
            (shdrs[1].kind, shdrs[1].flags),
            (SHT_PROGBITS, SHF_ALLOC | SHF_EXECINSTR)
        );
        assert_eq!((shdrs[3].kind, shdrs[3].size), (SHT_NOBITS, 0xc0));
        assert_eq!(shdrs[3].addr, Elf64::IMAGE_BASE + Elf64::PAGE + 0x240);
        assert_eq!(shdrs[4].flags, SHF_ALLOC | SHF_WRITE | SHF_TLS);
        assert_eq!(shdrs[5].kind, SHT_NOBITS);
    }

    /// The template's initialised bytes must be file bytes of one
    /// segment; past them there is nothing to point `PT_TLS` at.
    #[test]
    fn a_template_outside_the_file_bytes_is_refused() {
        let mut image = sample();
        image.tls.as_mut().unwrap().vaddr = Elf64::IMAGE_BASE + Elf64::PAGE + 0x238;
        assert_eq!(
            write_elf(&image).unwrap_err(),
            ElfImageError::TlsOutsideSegments
        );
    }

    #[test]
    fn a_segment_off_its_page_phase_is_refused() {
        let mut image = sample();
        image.segments[1].vaddr = Elf64::IMAGE_BASE + 0x100;
        assert_eq!(
            write_elf(&image).unwrap_err(),
            ElfImageError::Misplaced { index: 1 }
        );
        // a segment whose phase is behind the file end moves a page on
        let mut image = sample();
        image.segments[1].vaddr = Elf64::IMAGE_BASE + Elf64::PAGE + 0x100;
        image.tls = None;
        let bytes = write_elf(&image).unwrap();
        let data = Elf64Phdr::parse(&bytes[64 + 56..]).unwrap();
        assert_eq!(data.offset, Elf64::PAGE + 0x100);
        let mut image = sample();
        image.segments[0].bytes[10] = 1;
        assert_eq!(
            write_elf(&image).unwrap_err(),
            ElfImageError::HeadersOverrun {
                room: 0x200,
                need: 64 + 4 * 56
            }
        );
    }
}
