//! Which sections of which members the image carries: the closure of
//! the entry symbol over the members' relocations, one section at a
//! time, as the ELF link's reach walks it. Two COFF rules add
//! sections no relocation names: an associative COMDAT section comes
//! with the section it is associated with (`.pdata` / `.xdata` with
//! their function; CodeView ones are never mapped and stay out), and
//! a member's `.CRT$X*` lists come with the member, the way a COFF
//! link keeps every non-COMDAT section of an object it loads.
//!
//! After the walk, the COMDATs of every loaded member are checked
//! against the copy that won (`NODUPLICATES`, `SAME_SIZE`,
//! `EXACT_MATCH`).

use std::collections::{BTreeSet, HashSet};

use torajs_pe::{
    IMAGE_COMDAT_SELECT_EXACT_MATCH, IMAGE_COMDAT_SELECT_NODUPLICATES,
    IMAGE_COMDAT_SELECT_SAME_SIZE,
};

use super::PeLinkError;
use super::pool::{Pool, SymRef};
use super::resolve::{Loc, Miss};
use crate::coff::read::group::section_group;
use crate::member_record::{MemberObject, RelocTarget, SectionKind, SymbolScope};

pub(super) struct Live<'a> {
    /// `(member, ordinal)` in pull order.
    pub(super) sections: Vec<(u32, u32)>,
    set: HashSet<(u32, u32)>,
    loaded: HashSet<u32>,
    /// Each common name, once.
    pub(super) commons: Vec<&'a [u8]>,
    /// The imports the image's table lists, in first-use order.
    pub(super) imports: Vec<u32>,
    /// The imports code calls by their bare name, which get a stub.
    pub(super) stubs: Vec<u32>,
    seen: HashSet<Loc<'a>>,
    unresolved: BTreeSet<String>,
    work: Vec<(u32, u32)>,
}

impl<'a> Live<'a> {
    fn pull(&mut self, pool: &Pool<'a>, member: u32, ordinal: u32) -> Result<(), PeLinkError> {
        if !self.set.insert((member, ordinal)) {
            return Ok(());
        }
        let s = pool
            .section(member, ordinal)
            .ok_or_else(|| unsupported(pool, member, b"?"))?;
        if s.kind == SectionKind::NonAlloc {
            return Err(unsupported(pool, member, s.name));
        }
        self.sections.push((member, ordinal));
        self.work.push((member, ordinal));
        let m = &pool.members[member as usize];
        for &a in m.associates.get(&ordinal).into_iter().flatten() {
            if m.sections[a as usize - 1].kind != SectionKind::NonAlloc {
                self.pull(pool, member, a)?;
            }
        }
        if self.loaded.insert(member) {
            for s in &m.sections {
                if section_group(s.name).0 == b".CRT" {
                    self.pull(pool, member, s.ordinal)?;
                }
            }
        }
        Ok(())
    }

    fn take(&mut self, pool: &Pool<'a>, loc: Loc<'a>) -> Result<(), PeLinkError> {
        if !self.seen.insert(loc) {
            return Ok(());
        }
        match loc {
            Loc::Section {
                member, ordinal, ..
            } => self.pull(pool, member, ordinal)?,
            Loc::Common(name) => self.commons.push(name),
            Loc::Slot(n) => self.import(n),
            Loc::Stub(n) => {
                self.import(n);
                self.stubs.push(n);
            }
            Loc::Absolute(_) | Loc::ImageBase | Loc::TlsIndex => {}
        }
        Ok(())
    }

    fn import(&mut self, n: u32) {
        if !self.imports.contains(&n) {
            self.imports.push(n);
        }
    }

    fn drain(&mut self, pool: &Pool<'a>) -> Result<(), PeLinkError> {
        while let Some((member, ordinal)) = self.work.pop() {
            let obj = &pool.members[member as usize].obj;
            let relocs = obj
                .reloc_records(ordinal)
                .map_err(|err| pool.member_error(member, err))?;
            for r in relocs {
                let RelocTarget::Symbol(row) = r.target else {
                    unreachable!("a COFF relocation names a symbol row");
                };
                match pool.locate(pool.row(member, row)?) {
                    Ok(loc) => self.take(pool, loc)?,
                    Err(Miss::Undefined(name)) => {
                        self.unresolved
                            .insert(String::from_utf8_lossy(name).into_owned());
                    }
                    Err(Miss::WeakCycle(name)) => return Err(weak_cycle(name)),
                }
            }
        }
        Ok(())
    }
}

fn weak_cycle(name: &[u8]) -> PeLinkError {
    PeLinkError::WeakCycle {
        symbol: String::from_utf8_lossy(name).into_owned(),
    }
}

fn unsupported(pool: &Pool<'_>, member: u32, name: &[u8]) -> PeLinkError {
    PeLinkError::UnsupportedSection {
        member: pool.member_name(member),
        section: String::from_utf8_lossy(name).into_owned(),
    }
}

/// The closure of `entry` over `pool`, every object named on the link
/// counted as loaded.
pub(super) fn reach<'a>(pool: &Pool<'a>, entry: &str) -> Result<Live<'a>, PeLinkError> {
    let mut live = Live {
        sections: Vec::new(),
        set: HashSet::new(),
        loaded: HashSet::new(),
        commons: Vec::new(),
        imports: Vec::new(),
        stubs: Vec::new(),
        seen: HashSet::new(),
        unresolved: BTreeSet::new(),
        work: Vec::new(),
    };
    let start = match pool.by_name(entry.as_bytes(), None) {
        Ok(Some(start)) => start,
        Ok(None) => return Err(PeLinkError::Unresolved(vec![entry.to_string()])),
        Err(Miss::WeakCycle(name)) | Err(Miss::Undefined(name)) => return Err(weak_cycle(name)),
    };
    live.take(pool, start)?;
    live.drain(pool)?;
    if !live.unresolved.is_empty() {
        return Err(PeLinkError::Unresolved(
            live.unresolved.into_iter().collect(),
        ));
    }
    let loaded = (0..pool.members.len() as u32).filter(|&m| pool.is_object(m));
    live.loaded.extend(loaded);
    check_comdats(pool, &live.loaded)?;
    Ok(live)
}

/// Every keyed COMDAT of a loaded member that lost to another copy,
/// checked against the winner by its selection rule.
fn check_comdats(pool: &Pool<'_>, loaded: &HashSet<u32>) -> Result<(), PeLinkError> {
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
