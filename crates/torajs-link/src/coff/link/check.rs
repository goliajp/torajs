//! The loaded members held against the definitions that won: each
//! COMDAT copy that lost, by its selection rule (`NODUPLICATES`,
//! `SAME_SIZE`, `EXACT_MATCH`), then each strong definition that lost
//! where one of the two is outside a COMDAT, which lld reports as a
//! duplicate symbol, unless a program object's definition overrides a
//! `.lib` member's. Members are taken in input order, so the error
//! reported is the same on every run.

use std::collections::HashSet;

use torajs_pe::{
    IMAGE_COMDAT_SELECT_EXACT_MATCH, IMAGE_COMDAT_SELECT_NODUPLICATES,
    IMAGE_COMDAT_SELECT_SAME_SIZE,
};

use super::PeLinkError;
use super::pool::{Pool, SymRef};
use super::resolve::Loc;
use crate::member_record::{SymbolPlace, SymbolScope};

pub(super) fn check(pool: &Pool<'_>, loaded: &HashSet<u32>) -> Result<(), PeLinkError> {
    let mut members: Vec<u32> = loaded.iter().copied().collect();
    members.sort_unstable();
    check_comdats(pool, &members)?;
    check_duplicates(pool, &members, loaded)
}

/// Every keyed COMDAT of a loaded member that lost to another copy,
/// checked against the winner by its selection rule.
fn check_comdats(pool: &Pool<'_>, loaded: &[u32]) -> Result<(), PeLinkError> {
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

/// Every global a loaded member defines in a section or as an absolute
/// value that lost to another loaded member's definition, refused
/// unless both sit in COMDATs (which [`check_comdats`] judged), or
/// the winner is an object named on the link and the loser a `.lib` or
/// synthesized CRT member: the program's definition overrides the
/// library's, as on the ELF and Mach-O links, even when another of
/// the member's names loaded it.
fn check_duplicates(
    pool: &Pool<'_>,
    members: &[u32],
    loaded: &HashSet<u32>,
) -> Result<(), PeLinkError> {
    for &member in members {
        for s in pool.members[member as usize].symbols.iter().flatten() {
            let strong = matches!(
                s.place,
                SymbolPlace::Section { .. } | SymbolPlace::Absolute(_)
            );
            if s.scope != SymbolScope::Global || !strong {
                continue;
            }
            let ours = SymRef {
                member,
                row: s.index,
            };
            let Some(winner) = pool.winner(s.name).filter(|w| *w != ours) else {
                continue;
            };
            let overridden = pool.is_object(winner.member) && !pool.is_object(member);
            if loaded.contains(&winner.member)
                && !overridden
                && !(in_comdat(pool, ours) && in_comdat(pool, winner))
            {
                return Err(PeLinkError::DuplicateSymbol {
                    symbol: String::from_utf8_lossy(s.name).into_owned(),
                    first: pool.member_name(winner.member),
                    second: pool.member_name(member),
                });
            }
        }
    }
    Ok(())
}

/// Whether row `r` is defined in a COMDAT section.
fn in_comdat(pool: &Pool<'_>, r: SymRef) -> bool {
    match pool.symbol(r).place {
        SymbolPlace::Section { ordinal, .. } => pool.members[r.member as usize]
            .comdats
            .contains_key(&ordinal),
        _ => false,
    }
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
