//! The loaded members held against the definitions that won: each
//! COMDAT copy that lost, by its selection rule (`NODUPLICATES`,
//! `SAME_SIZE`, `EXACT_MATCH`).

use std::collections::HashSet;

use torajs_pe::{
    IMAGE_COMDAT_SELECT_EXACT_MATCH, IMAGE_COMDAT_SELECT_NODUPLICATES,
    IMAGE_COMDAT_SELECT_SAME_SIZE,
};

use super::PeLinkError;
use super::pool::{Pool, SymRef};
use super::resolve::Loc;
use crate::member_record::SymbolScope;

/// Every keyed COMDAT of a loaded member that lost to another copy,
/// checked against the winner by its selection rule.
pub(super) fn check_comdats(pool: &Pool<'_>, loaded: &HashSet<u32>) -> Result<(), PeLinkError> {
    for &member in loaded {
        let m = &pool.members[member as usize];
        for c in m.comdats.values() {
            let Some(row) = c.key else { continue };
            let key = SymRef { member, row };
            let sym = pool.symbol(key);
            if sym.scope != SymbolScope::Global {
                continue;
            }
            let Some(winner) = pool.winner(sym.name).filter(|&w| w != key) else {
                continue;
            };
            let Some(theirs) = winner_section(pool, winner) else {
                continue;
            };
            let ours = (member, c.section);
            let ok = match c.selection {
                IMAGE_COMDAT_SELECT_NODUPLICATES => false,
                IMAGE_COMDAT_SELECT_SAME_SIZE => size(pool, ours) == size(pool, theirs),
                IMAGE_COMDAT_SELECT_EXACT_MATCH => bytes(pool, ours)? == bytes(pool, theirs)?,
                _ => true,
            };
            if !ok {
                return Err(PeLinkError::DuplicateComdat {
                    symbol: String::from_utf8_lossy(sym.name).into_owned(),
                    selection: c.selection,
                });
            }
        }
    }
    Ok(())
}

fn winner_section(pool: &Pool<'_>, r: SymRef) -> Option<(u32, u32)> {
    match pool.locate(r).ok()? {
        Loc::Section {
            member, ordinal, ..
        } => Some((member, ordinal)),
        _ => None,
    }
}

fn size(pool: &Pool<'_>, (m, o): (u32, u32)) -> Option<u64> {
    pool.section(m, o).map(|s| s.size)
}

fn bytes<'a>(pool: &Pool<'a>, (m, o): (u32, u32)) -> Result<&'a [u8], PeLinkError> {
    pool.members[m as usize]
        .obj
        .payload(o)
        .map_err(|err| pool.member_error(m, err))
}
