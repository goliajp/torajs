//! The walk over the relocs one cut leaves ([`walk_relocs`]): the rows
//! they name, and the addends the cut moves, the 8-byte addresses of
//! section-keyed `UNSIGNED` relocs and, where the CPU has them, the
//! 4-byte distances of section-keyed pc-relative ones
//! ([`CutIsa::pcrel_bias`]). The walk is compiled once per CPU, picked
//! once per member ([`crate::isa_ops::IsaOps::macho_cut_relocs`]).

use crate::dead_strip_rewrite::SectHdr;
use crate::isa_ops::IsaOps;
use crate::macho::cpu::MachOCpu;
use crate::macho::read::dead_strip_rewrite_sections::{Pass, rd32, rd64, shift_addr};
use crate::macho::read::dead_strip_rewrite_tables::{Patch, tables_after};

/// What a cut reads off one CPU's reloc numbering.
pub(crate) trait CutIsa {
    /// Mach-O's `SUBTRACTOR` reloc type in this numbering.
    const SUBTRACTOR: u8;
    /// How far past a section-keyed pc-relative 4-byte field of type
    /// `r_type` its instruction ends, beyond the field's own 4 bytes;
    /// `None` for a type whose field a cut leaves as it is.
    fn pcrel_bias(r_type: u8) -> Option<u64>;
}

/// Mach-O's `UNSIGNED` reloc type: `0` in every CPU's numbering.
const UNSIGNED: u8 = 0;

/// [`walk_relocs_for`] of one CPU.
pub(crate) type CutRelocs = fn(
    &[u8],
    &[SectHdr],
    &[Pass],
    &[(u8, Vec<[u8; 8]>)],
    usize,
) -> Result<(Vec<Patch>, Vec<bool>), String>;

/// One walk over every reloc the cut leaves. Returns the new values of
/// the 8-byte addends of section-keyed (`r_extern=0`) UNSIGNED relocs,
/// which are object-file addresses (a target in a cut section remaps
/// through its runs, a dead one landing on the section's base, later
/// ones shift down; SUBTRACTOR pairs are skipped, their stored value is
/// a difference), and of the 4-byte fields of x86-64's section-keyed
/// pc-relative relocs, the distance from the instruction's end to the
/// target, both ends moved, as [`Patch`]es;
/// and which of the first `nsyms` rows some reloc names. `bytes` is the
/// whole member: its header says which CPU's numbering the relocs use.
pub(crate) fn walk_relocs(
    bytes: &[u8],
    sects: &[SectHdr],
    passes: &[Pass],
    kept: &[(u8, Vec<[u8; 8]>)],
    nsyms: usize,
) -> Result<(Vec<Patch>, Vec<bool>), String> {
    let cputype = rd32(bytes, 4);
    let Some(cpu) = MachOCpu::from_cputype(cputype) else {
        return Err(format!("relocs for cputype {cputype:#x} are not cut"));
    };
    (IsaOps::of(cpu.isa()).macho_cut_relocs)(bytes, sects, passes, kept, nsyms)
}

/// [`walk_relocs`] in `I`'s numbering.
pub(crate) fn walk_relocs_for<I: CutIsa>(
    bytes: &[u8],
    sects: &[SectHdr],
    passes: &[Pass],
    kept: &[(u8, Vec<[u8; 8]>)],
    nsyms: usize,
) -> Result<(Vec<Patch>, Vec<bool>), String> {
    let (mut patches, mut referenced) = (Vec::new(), vec![false; nsyms]);
    for s in sects {
        let patch = !passes.is_empty() && s.reloff != 0 && s.nreloc != 0 && s.offset != 0;
        let own = passes.iter().find(|p| p.ord == s.ord);
        let mut skip = false;
        for e in tables_after(bytes, s, kept) {
            let info = rd32(e, 4);
            let (r_extern, symbolnum) = ((info >> 27) & 0x1, (info & 0x00FF_FFFF) as usize);
            if r_extern == 1 && symbolnum < nsyms {
                referenced[symbolnum] = true;
            }
            if !patch || std::mem::take(&mut skip) {
                continue;
            }
            let r_type = ((info >> 28) & 0xF) as u8;
            if r_type == I::SUBTRACTOR {
                skip = true; // its mate's stored value is a difference
                continue;
            }
            let (r_length, r_pcrel) = ((info >> 25) & 0x3, (info >> 24) & 0x1);
            if r_extern != 0 {
                continue;
            }
            let bias = if r_pcrel == 1 && r_length == 2 {
                I::pcrel_bias(r_type)
            } else {
                None
            };
            if !(r_type == UNSIGNED && r_length == 3 && r_pcrel == 0) && bias.is_none() {
                continue;
            }
            let site = rd32(e, 0);
            let old_site = match own {
                Some(p) => p
                    .unmap_rel(u64::from(site))
                    .ok_or("kept reloc off its runs")?,
                None => u64::from(site),
            };
            let src = s.offset as usize + old_site as usize;
            if bytes.len() < src + if bias.is_some() { 4 } else { 8 } {
                return Err(format!("sect {} addend site out of range", s.ord));
            }
            let sect = symbolnum as u8;
            match bias {
                None => patches.push((
                    s.ord,
                    site,
                    moved_address(passes, sect, rd64(bytes, src)),
                    8,
                )),
                Some(bias) => {
                    let to = |addr: u64, at: u64| addr + at + 4 + bias;
                    let stored = i64::from(rd32(bytes, src) as i32);
                    let target = to(s.addr, old_site).wrapping_add_signed(stored);
                    let end = to(shift_addr(passes, s.addr), u64::from(site));
                    let v = moved_address(passes, sect, target).wrapping_sub(end) as i64;
                    let v = i32::try_from(v)
                        .map_err(|_| format!("sect {} rel32 {v} overflows", s.ord))?;
                    patches.push((s.ord, site, u64::from(v as u32), 4));
                }
            }
        }
    }
    Ok((patches, referenced))
}

/// An address in section `sect` after every pass (a dead one lands on
/// its section's base).
fn moved_address(passes: &[Pass], sect: u8, mut v: u64) -> u64 {
    for p in passes {
        v = if sect == p.ord {
            p.remap(v).unwrap_or(p.addr)
        } else if v >= p.old_end() {
            v - p.shift
        } else {
            v
        };
    }
    v
}

#[cfg(test)]
mod tests {
    use torajs_macho::{CPU_TYPE_ARM64, CPU_TYPE_X86_64};

    use super::walk_relocs;

    /// A member's reloc types are read in its own CPU's numbering:
    /// arm64's and x86-64's are walked, a CPU with no table is refused.
    #[test]
    fn relocs_are_walked_in_the_members_cpu_numbering() {
        let header = |cputype: u32| {
            let mut b = vec![0u8; 32];
            b[4..8].copy_from_slice(&cputype.to_le_bytes());
            b
        };
        let walk = |b: &[u8]| walk_relocs(b, &[], &[], &[], 0);
        assert_eq!(walk(&header(CPU_TYPE_ARM64)), Ok((Vec::new(), Vec::new())));
        assert_eq!(walk(&header(CPU_TYPE_X86_64)), Ok((Vec::new(), Vec::new())));
        assert!(walk(&header(0x0100_0012)).is_err());
    }

    /// `__cstring` (section 1, at 0) and `__text` (section 2, at 0x10),
    /// whose second atom holds a `leaq` 4 bytes into the strings:
    /// `(member, field offset in the text, instruction end in the text)`.
    fn x86_64_lea_member() -> (Vec<u8>, u64, u64) {
        use crate::macho::read::test_obj::{Sect, info, object};
        use torajs_macho::{
            CPU_TYPE_X86_64, N_EXT, N_SECT, S_ATTR_PURE_INSTRUCTIONS, X86_64_RELOC_SIGNED,
        };
        let (field, end) = (0x13u64, 0x17u64);
        let mut text = vec![0x90u8; 0x20];
        text[0x10..0x13].copy_from_slice(&[0x48, 0x8d, 0x05]);
        let stored = 0x04 - (0x10 + end as i32);
        text[field as usize..][..4].copy_from_slice(&stored.to_le_bytes());
        let sects = [
            Sect {
                seg: "__TEXT",
                name: "__cstring",
                addr: 0,
                align: 0,
                flags: 0,
                bytes: vec![0x61; 16],
                relocs: Vec::new(),
            },
            Sect {
                seg: "__TEXT",
                name: "__text",
                addr: 0x10,
                align: 4,
                flags: S_ATTR_PURE_INSTRUCTIONS,
                bytes: text,
                relocs: vec![(field as u32, info(1, true, 2, false, X86_64_RELOC_SIGNED))],
            },
        ];
        let rows = [
            ("_a", N_SECT | N_EXT, 2, 0x10),
            ("_b", N_SECT | N_EXT, 2, 0x20),
        ];
        (object(CPU_TYPE_X86_64, &sects, &rows), field, end)
    }

    /// Dropping the text's first atom moves the `leaq` 0x10 bytes down
    /// and not the strings it reads: its field grows by those 0x10.
    #[test]
    fn a_cut_keeps_an_x86_64_pc_relative_field_on_its_target() {
        use crate::dead_strip_rewrite::{DeadRowPlacement, scan_load_commands};
        use crate::macho::read::dead_strip_rewrite_sections::{SectionCut, strip_sections};
        let (member, field, end) = x86_64_lea_member();
        let atoms = [(0, 0x10), (0x10, 0x20)];
        let cut = SectionCut {
            ord: 2,
            atoms_rel: &atoms,
            live: &[false, true],
        };
        let out = strip_sections(&member, &[cut], DeadRowPlacement::SectionBase)
            .unwrap()
            .unwrap()
            .bytes;
        let (_, _, _, sects) = scan_load_commands(&out).unwrap();
        let at = sects[1].offset as usize + field as usize - 0x10;
        let v = i32::from_le_bytes(out[at..at + 4].try_into().unwrap());
        // the instruction now ends at 0x10 + end - 0x10, the string at 4
        assert_eq!(i64::from(v), 0x04 - end as i64);
    }
}
