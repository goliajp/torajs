//! Which sections of which members the image carries: the closure of
//! the entry symbol over the members' relocations, one section at a
//! time, as the ELF link's reach walks it. As in lld, only COMDAT
//! sections are dropped when nothing reaches them: a member, once
//! loaded, brings every non-COMDAT section it maps (`.pdata` / `.xdata`
//! of non-COMDAT code, `.CRT$X*` lists), and every object named on the
//! link is loaded before the walk. An associative COMDAT section comes
//! with the section it is associated with (`.pdata` / `.xdata` with
//! their function; CodeView ones are never mapped and stay out).
//!
//! An image with thread-locals or TLS callbacks gets a TLS directory,
//! whose callback list sits between [`TLS_CALLBACKS_START`] and
//! [`TLS_CALLBACKS_END`]: the walk takes both.
//!
//! After the walk, [`super::check`] holds the COMDATs and strong
//! definitions of every loaded member against the copies that won.

use std::collections::{BTreeSet, HashSet};

use super::PeLinkError;
use super::pool::Pool;
use super::resolve::{Loc, Miss};
use crate::coff::crt::{TLS_CALLBACKS_END, TLS_CALLBACKS_START, is_tls_callback_list};
use crate::member_record::{MemberObject, RelocKind, RelocTarget, SectionKind};

pub(super) struct Live<'a> {
    /// `(member, ordinal)` in pull order.
    pub(super) sections: Vec<(u32, u32)>,
    set: HashSet<(u32, u32)>,
    /// Every object, and each `.lib` member with a section in the
    /// image.
    loaded: HashSet<u32>,
    /// Each common name, once.
    pub(super) commons: Vec<&'a [u8]>,
    /// The imports the image's table lists, in first-use order.
    pub(super) imports: Vec<u32>,
    /// The imports code calls by their bare name, which get a stub.
    pub(super) stubs: Vec<u32>,
    /// Whether a live section holds a 64-bit address the loader moves
    /// with the image.
    pub(super) base_relocs: bool,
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
        self.load(pool, member)
    }

    /// The non-COMDAT sections `member` maps, the first time it is
    /// loaded.
    fn load(&mut self, pool: &Pool<'a>, member: u32) -> Result<(), PeLinkError> {
        if !self.loaded.insert(member) {
            return Ok(());
        }
        let m = &pool.members[member as usize];
        for s in &m.sections {
            let mapped = s.kind != SectionKind::NonAlloc && s.size > 0;
            if mapped && !m.comdats.contains_key(&s.ordinal) {
                self.pull(pool, member, s.ordinal)?;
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

    /// Whether a live section is thread-local data or a TLS callback.
    fn has_tls(&self, pool: &Pool<'a>) -> bool {
        self.sections.iter().any(|&(m, o)| {
            let s = pool.section(m, o).expect("live sections exist");
            matches!(s.kind, SectionKind::TlsData | SectionKind::TlsBss)
                || is_tls_callback_list(s.name)
        })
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
                    Ok(loc) => {
                        self.base_relocs |= moves_with_image(r.kind, loc);
                        self.take(pool, loc)?;
                    }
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

/// Whether a relocation of `kind` to `loc` writes an address the
/// loader must move with the image: a 64-bit one to anything but an
/// absolute symbol.
pub(super) fn moves_with_image(kind: RelocKind, loc: Loc<'_>) -> bool {
    kind == RelocKind::Abs64 && !matches!(loc, Loc::Absolute(_))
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
        base_relocs: false,
        seen: HashSet::new(),
        unresolved: BTreeSet::new(),
        work: Vec::new(),
    };
    for m in (0..pool.members.len() as u32).filter(|&m| pool.is_object(m)) {
        live.load(pool, m)?;
    }
    let start = match pool.by_name(entry.as_bytes(), None) {
        Ok(Some(start)) => start,
        Ok(None) => return Err(PeLinkError::Unresolved(vec![entry.to_string()])),
        Err(Miss::WeakCycle(name)) | Err(Miss::Undefined(name)) => return Err(weak_cycle(name)),
    };
    live.take(pool, start)?;
    live.drain(pool)?;
    if live.has_tls(pool) {
        for name in [TLS_CALLBACKS_START, TLS_CALLBACKS_END] {
            let at = pool.by_name(name.as_bytes(), None);
            live.take(pool, at.ok().flatten().expect("the link supplies it"))?;
        }
        live.drain(pool)?;
    }
    if !live.unresolved.is_empty() {
        return Err(PeLinkError::Unresolved(
            live.unresolved.into_iter().collect(),
        ));
    }
    super::check::check(pool, &live.loaded)?;
    Ok(live)
}
