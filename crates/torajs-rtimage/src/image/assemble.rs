//! Writing the image: the header, then every section at its offset.

use torajs_macho::MH_MAGIC_64;

use super::view::{CPUS_NONE, CPUS_SEVERAL};
use super::{BuildError, HEADER_LEN, MAGIC, MEMBER_LEN, VERSION, u32v};

/// The image's sections in file order, as `build_members` gathered them.
pub(super) struct Sections<'a> {
    pub(super) n_archives: usize,
    pub(super) archive_table: &'a [[u32; 2]],
    pub(super) slots: &'a [u32],
    pub(super) members: &'a [[u32; 8]],
    pub(super) n_syms: usize,
    pub(super) syms: &'a [u8],
    pub(super) names: &'a [u8],
    pub(super) blob: &'a [u8],
    pub(super) tables: &'a [u8],
    pub(super) colds: &'a [u8],
}

/// Lays the sections out behind the header and writes the image.
pub(super) fn assemble(s: Sections<'_>) -> Result<Vec<u8>, BuildError> {
    let Sections {
        n_archives,
        archive_table,
        slots,
        members,
        n_syms,
        syms,
        names,
        blob,
        tables,
        colds,
    } = s;
    let archives_off = HEADER_LEN;
    let slots_off = archives_off + archive_table.len() * 8;
    let members_off = slots_off + slots.len() * 4;
    let syms_off = members_off + members.len() * MEMBER_LEN;
    let names_off = syms_off + syms.len();
    let blob_off = align8(names_off + names.len());
    let tables_off = blob_off + blob.len();
    let colds_off = tables_off + tables.len();
    let total = colds_off + colds.len();

    let mut out: Vec<u8> = Vec::with_capacity(total);
    out.extend_from_slice(MAGIC);
    out.extend_from_slice(&VERSION.to_le_bytes());
    for n in [
        n_archives,
        slots.len(),
        members.len(),
        n_syms,
        archives_off,
        slots_off,
        members_off,
        syms_off,
        names_off,
        names.len(),
        blob_off,
        blob.len(),
        tables_off,
        tables.len(),
        colds_off,
        colds.len(),
    ] {
        out.extend_from_slice(&u32v(n)?.to_le_bytes());
    }
    out.extend_from_slice(&macho_cputype(members, blob).to_le_bytes());
    debug_assert_eq!(out.len(), HEADER_LEN);
    let rows = archive_table.iter().flatten().chain(slots);
    for v in rows.chain(members.iter().flatten()) {
        out.extend_from_slice(&v.to_le_bytes());
    }
    out.extend_from_slice(syms);
    out.extend_from_slice(names);
    out.resize(blob_off, 0);
    out.extend_from_slice(blob);
    out.extend_from_slice(tables);
    out.extend_from_slice(colds);
    Ok(out)
}

/// The header's `macho_cputype`: the `cputype` every Mach-O member
/// body names, else [`CPUS_NONE`] or [`CPUS_SEVERAL`].
fn macho_cputype(members: &[[u32; 8]], blob: &[u8]) -> u32 {
    let word = |b: &[u8], at: usize| {
        b.get(at..at + 4)
            .map(|w| u32::from_le_bytes(w.try_into().unwrap()))
    };
    let mut cpu = CPUS_NONE;
    for m in members {
        let data = &blob[m[2] as usize..][..m[3] as usize];
        if word(data, 0) != Some(MH_MAGIC_64) {
            continue;
        }
        match word(data, 4) {
            // the two reserved words name no CPU: a header holding one
            // reads as several, so a link looks at every header
            Some(c) if c != CPUS_NONE && c != CPUS_SEVERAL && (cpu == CPUS_NONE || cpu == c) => {
                cpu = c
            }
            _ => return CPUS_SEVERAL,
        }
    }
    cpu
}

fn align8(n: usize) -> usize {
    (n + 7) & !7
}
