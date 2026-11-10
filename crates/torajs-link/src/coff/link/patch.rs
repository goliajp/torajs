//! The image sections' bytes: every live section copied to its place
//! and its relocations applied as the PE format defines the x64 types
//! (`ADDR64` / `ADDR32` the address, `ADDR32NB` the RVA, `REL32_N`
//! the offset from the end of the instruction, `SECREL` the offset
//! from the start of the image section holding the target, which for
//! a thread-local is its offset in the TLS template, `SECTION` the
//! image section's 1-based index); then the import stubs, and the
//! `.pdata` entries sorted by function address, the order the
//! unwinder's binary search reads them in. Each 64-bit address written
//! is a base relocation site.

use std::collections::HashMap;

use torajs_pe::IMAGE_SCN_CNT_CODE;

use super::PeLinkError;
use super::place::{Placed, STUB_SIZE};
use super::pool::Pool;
use super::reach::{Live, moves_with_image};
use super::resolve::Loc;
use crate::coff::write::layout::{IMAGE_BASE, PeLayout};
use crate::member_record::{MemberObject, RelocKind, RelocRecord, RelocTarget};

/// A target's address and the image section holding it, `None` for
/// an absolute one.
#[derive(Debug, Clone, Copy)]
pub(super) struct Addr {
    pub(super) va: u64,
    pub(super) section: Option<usize>,
}

/// Addresses of everything the link placed.
pub(super) struct Addrs<'p, 'a> {
    pub(super) placed: &'p Placed<'a>,
    pub(super) layout: &'p PeLayout,
    /// Each stubbed import's position among the stubs.
    stub_at: HashMap<u32, u64>,
}

impl<'p, 'a> Addrs<'p, 'a> {
    pub(super) fn new(placed: &'p Placed<'a>, layout: &'p PeLayout, live: &Live<'a>) -> Self {
        let stub_at = (0..).zip(&live.stubs).map(|(k, &n)| (n, k)).collect();
        Addrs {
            placed,
            layout,
            stub_at,
        }
    }

    /// The address of image section `section`, one `place` laid out.
    pub(super) fn section_va(&self, section: usize) -> u64 {
        self.layout
            .section_va(section)
            .expect("placed sections are in the layout")
    }

    fn in_section(&self, (section, off): (usize, u64)) -> Addr {
        Addr {
            va: self.section_va(section) + off,
            section: Some(section),
        }
    }

    /// Where `loc` is in the image.
    pub(super) fn of(&self, loc: Loc<'_>) -> Result<Addr, PeLinkError> {
        let tables = self.placed.shape.sections.len();
        Ok(match loc {
            Loc::Section {
                member,
                ordinal,
                offset,
            } => {
                let (section, off) = self.placed.at[&(member, ordinal)];
                self.in_section((section, off + offset))
            }
            Loc::Common(name) => self.in_section(self.placed.commons[name]),
            Loc::Slot(n) => {
                let (d, s) = self.placed.import_at[&n];
                let va = self
                    .layout
                    .iat_slot_va(d, s)
                    .expect("laid-out imports have slots");
                Addr {
                    va,
                    section: Some(tables),
                }
            }
            Loc::Stub(n) => {
                let (text, first) = self.placed.stubs;
                self.in_section((text, first + STUB_SIZE * self.stub_at[&n]))
            }
            Loc::Absolute(va) => Addr { va, section: None },
            Loc::ImageBase => Addr {
                va: IMAGE_BASE,
                section: None,
            },
            Loc::TlsIndex => Addr {
                va: self
                    .layout
                    .tls_index_va()
                    .ok_or_else(|| PeLinkError::Unresolved(vec!["_tls_index".into()]))?,
                section: Some(tables),
            },
        })
    }
}

/// Each image section's file bytes, and the RVAs of the 64-bit
/// addresses in them.
pub(super) fn section_bytes(
    pool: &Pool<'_>,
    live: &Live<'_>,
    addrs: &Addrs<'_, '_>,
) -> Result<(Vec<Vec<u8>>, Vec<u32>), PeLinkError> {
    let shape = &addrs.placed.shape;
    let mut out: Vec<Vec<u8>> = shape
        .sections
        .iter()
        .map(|s| {
            // padding between functions is `int3`, as in any x64 image
            let fill = if s.characteristics & IMAGE_SCN_CNT_CODE != 0 {
                0xcc
            } else {
                0
            };
            vec![fill; s.file_size as usize]
        })
        .collect();
    let mut sites = Vec::new();
    for &(m, o) in &live.sections {
        if !pool.section(m, o).is_some_and(|s| s.has_file_bytes) {
            continue;
        }
        let obj = &pool.members[m as usize].obj;
        let bad = |err| pool.member_error(m, err);
        let payload = obj.payload(o).map_err(bad)?;
        let relocs = obj.reloc_records(o).map_err(bad)?;
        let (section, off) = addrs.placed.at[&(m, o)];
        let bytes = &mut out[section][off as usize..][..payload.len()];
        bytes.copy_from_slice(payload);
        let base = addrs.section_va(section) + off;
        for r in &relocs {
            let RelocTarget::Symbol(row) = r.target else {
                unreachable!("a COFF relocation names a symbol row");
            };
            let loc = pool
                .locate(super::pool::SymRef { member: m, row })
                .expect("reach resolved every relocation");
            apply(bytes, base, r, addrs.of(loc)?, addrs.layout)?;
            if moves_with_image(r.kind, loc) {
                sites.push((base + u64::from(r.site) - IMAGE_BASE) as u32);
            }
        }
    }
    write_stubs(&mut out, live, addrs)?;
    if let Some(p) = addrs.placed.pdata {
        sort_pdata(&mut out[p]);
    }
    Ok((out, sites))
}

/// One `jmp *slot(%rip)` per import called by its bare name.
fn write_stubs(
    out: &mut [Vec<u8>],
    live: &Live<'_>,
    addrs: &Addrs<'_, '_>,
) -> Result<(), PeLinkError> {
    let (text, first) = addrs.placed.stubs;
    for (k, &n) in (0..).zip(&live.stubs) {
        let va = addrs.section_va(text) + first + STUB_SIZE * k;
        let mut stub = Vec::new();
        crate::isa_x86_64::write_stub(&mut stub, va, addrs.of(Loc::Slot(n))?.va);
        let at = (first + STUB_SIZE * k) as usize;
        out[text][at..at + stub.len()].copy_from_slice(&stub);
    }
    Ok(())
}

/// `RUNTIME_FUNCTION` entries, 12 bytes each, by `BeginAddress`.
fn sort_pdata(bytes: &mut [u8]) {
    let (entries, _) = bytes.as_chunks_mut::<12>();
    entries.sort_by_key(|e| u32::from_le_bytes([e[0], e[1], e[2], e[3]]));
}

fn fits(value: i64, lo: i64, hi: i64, kind: RelocKind, site: u64) -> Result<i64, PeLinkError> {
    if (lo..hi).contains(&value) {
        Ok(value)
    } else {
        Err(PeLinkError::RelocOverflow { site, kind, value })
    }
}

/// Patch the field of `r` in `bytes`, which sit at `base`, to reach `t`.
pub(super) fn apply(
    bytes: &mut [u8],
    base: u64,
    r: &RelocRecord,
    t: Addr,
    layout: &PeLayout,
) -> Result<(), PeLinkError> {
    let p = base + u64::from(r.site);
    let v = t.va.wrapping_add(r.addend as u64) as i64;
    let section = || t.section.ok_or(PeLinkError::NoSection { site: p });
    let (value, width) = match r.kind {
        RelocKind::Abs64 => (v, 8),
        RelocKind::Abs32 => (fits(v, 0, 1 << 32, r.kind, p)?, 4),
        RelocKind::ImageRel32 => {
            let rva = v.wrapping_sub(IMAGE_BASE as i64);
            (fits(rva, 0, 1 << 32, r.kind, p)?, 4)
        }
        RelocKind::Rel32 => {
            let d = v.wrapping_sub(p as i64);
            (fits(d, i32::MIN.into(), 1 << 31, r.kind, p)?, 4)
        }
        RelocKind::SecRel32 => {
            let start = layout.section_va(section()?);
            let d = v.wrapping_sub(start.expect("placed sections are in the layout") as i64);
            (fits(d, 0, 1 << 32, r.kind, p)?, 4)
        }
        RelocKind::SectionIndex16 => {
            let n = section()? as i64 + 1 + r.addend;
            (fits(n, 0, 1 << 16, r.kind, p)?, 2)
        }
        _ => unreachable!("the COFF reader gives no {:?} relocation", r.kind),
    };
    let size = bytes.len();
    let site = r.site as usize;
    bytes
        .get_mut(site..site + width)
        .ok_or(PeLinkError::SiteOutOfRange { site: r.site, size })?
        .copy_from_slice(&value.to_le_bytes()[..width]);
    Ok(())
}
