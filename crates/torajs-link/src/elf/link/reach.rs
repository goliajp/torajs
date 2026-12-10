//! Which sections of which members the artifact carries: the closure
//! of the user functions' references over the members' relocations,
//! one section at a time, the granularity a static ld link that drops
//! unreferenced sections works at. A name a member leaves undefined resolves
//! to the link's own definitions first (user functions, baked tables),
//! then to the first archive defining it; a global a member defines
//! resolves by name too, so every member reads the same winner.
//!
//! A member is part of the program once any of its sections is, and
//! its constructor lists (`.preinit_array`, `.init_array*`) come with
//! it, the way ld's `KEEP` keeps them when it drops unreferenced
//! sections: `_start`
//! runs them before the entry. The runtime's std has one such list,
//! the outline-atomics probe that turns on LSE where the CPU has it.
//! A destructor list in a member of the program is refused, since the
//! program leaves through `exit_group` and nothing would run it.

use std::collections::{BTreeSet, HashSet};

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, RelocKind as UserRelocKind};

use super::ElfLinkError;
use super::patch::got_slot_addend;
use super::pool::{Pool, SymRef};
use super::user::UserNames;
use crate::member_record::{
    MemberObject, RelocRecord, RelocTarget, SectionKind, SymbolPlace, SymbolScope,
};

/// What a GOT slot holds the address of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SymKey<'a> {
    /// A name resolved through the link's definitions and the pool.
    Named(&'a [u8]),
    /// A member's own local symbol.
    Local(SymRef),
}

pub struct Live<'a> {
    /// `(member, ordinal)` in pull order.
    pub sections: Vec<(u32, u32)>,
    set: HashSet<(u32, u32)>,
    /// `(name, size, align)` of each tentative definition, once.
    pub commons: Vec<(&'a [u8], u64, u64)>,
    common_set: HashSet<&'a [u8]>,
    /// Each GOT slot the members ask for, once, in first-use order.
    pub got: Vec<(SymKey<'a>, i64)>,
    got_set: HashSet<(SymKey<'a>, i64)>,
    /// Weak references no definition answers; they read as 0.
    pub weak_undefined: HashSet<&'a [u8]>,
    /// The names of the link's own a live section reaches.
    pub user_refs: HashSet<&'a [u8]>,
    unresolved: BTreeSet<String>,
    work: Vec<(u32, u32)>,
}

impl<'a> Live<'a> {
    /// Whether section `ordinal` of `member` is live.
    pub fn holds(&self, member: u32, ordinal: u32) -> bool {
        self.set.contains(&(member, ordinal))
    }

    pub fn has_kind(&self, pool: &Pool<'a>, kind: SectionKind) -> bool {
        self.sections
            .iter()
            .any(|&(m, o)| pool.section(m, o).is_some_and(|s| s.kind == kind))
    }

    fn pull(&mut self, pool: &Pool<'a>, member: u32, ordinal: u32) -> Result<(), ElfLinkError> {
        if !self.set.insert((member, ordinal)) {
            return Ok(());
        }
        let unsupported = |section: String| ElfLinkError::UnsupportedSection {
            member: pool.member_name(member),
            section,
        };
        let s = pool
            .section(member, ordinal)
            .ok_or_else(|| unsupported(format!("#{ordinal}")))?;
        let name = String::from_utf8_lossy(s.name).into_owned();
        match s.kind {
            // nothing runs a destructor list: the program leaves
            // through `exit_group`
            SectionKind::NonAlloc
            | SectionKind::Unwind
            | SectionKind::TlvDescriptors
            | SectionKind::FiniArray
            | SectionKind::CtorsDtors => {
                return Err(unsupported(name));
            }
            _ => {}
        }
        self.sections.push((member, ordinal));
        self.work.push((member, ordinal));
        Ok(())
    }

    /// Pull the constructor lists of every member some live section
    /// belongs to; whether any was new. A destructor list there is
    /// refused.
    fn pull_constructors(&mut self, pool: &Pool<'a>) -> Result<bool, ElfLinkError> {
        let members: BTreeSet<u32> = self.sections.iter().map(|&(m, _)| m).collect();
        let unsupported = |m: u32, name: &[u8]| ElfLinkError::UnsupportedSection {
            member: pool.member_name(m),
            section: String::from_utf8_lossy(name).into_owned(),
        };
        let mut more = false;
        for m in members {
            for s in pool.members[m as usize].sections.iter().flatten() {
                match s.kind {
                    SectionKind::InitArray | SectionKind::PreinitArray
                        if !self.set.contains(&(m, s.ordinal)) =>
                    {
                        // the lists are laid back to back and `_start`
                        // calls every word of them
                        if s.align_log2 > 3 || s.size % 8 != 0 {
                            return Err(unsupported(m, s.name));
                        }
                        self.pull(pool, m, s.ordinal)?;
                        more = true;
                    }
                    SectionKind::FiniArray | SectionKind::CtorsDtors => {
                        return Err(unsupported(m, s.name));
                    }
                    _ => {}
                }
            }
        }
        Ok(more)
    }

    /// Pull what the definition `r` lives in.
    fn take(&mut self, pool: &Pool<'a>, r: SymRef) -> Result<(), ElfLinkError> {
        let s = pool.symbol(r);
        match s.place {
            SymbolPlace::Section { ordinal, .. } => self.pull(pool, r.member, ordinal),
            SymbolPlace::Common { size, align } => {
                if self.common_set.insert(s.name) {
                    self.commons.push((s.name, size, align.max(1)));
                }
                Ok(())
            }
            SymbolPlace::Absolute(_) | SymbolPlace::Undefined => Ok(()),
        }
    }

    /// A member's reference to `name`, defined nowhere in the member.
    fn name_ref(
        &mut self,
        pool: &Pool<'a>,
        user: &UserNames,
        name: &'a [u8],
        weak: bool,
    ) -> Result<(), ElfLinkError> {
        if user.for_member(name) {
            self.user_refs.insert(name);
            return Ok(());
        }
        match pool.find(name) {
            Some(r) => self.take(pool, r),
            None if weak => {
                self.weak_undefined.insert(name);
                Ok(())
            }
            None => {
                self.unresolved
                    .insert(String::from_utf8_lossy(name).into_owned());
                Ok(())
            }
        }
    }

    fn reloc(
        &mut self,
        pool: &Pool<'a>,
        user: &UserNames,
        member: u32,
        r: &RelocRecord,
    ) -> Result<(), ElfLinkError> {
        let key = match r.target {
            RelocTarget::Section(ordinal) => {
                self.pull(pool, member, ordinal)?;
                None
            }
            RelocTarget::Symbol(row) => {
                let sr = SymRef { member, row };
                let s = pool.symbol(sr);
                match (s.place, s.scope) {
                    (SymbolPlace::Undefined, scope) => {
                        self.name_ref(pool, user, s.name, scope == SymbolScope::Weak)?;
                        Some(SymKey::Named(s.name))
                    }
                    (_, SymbolScope::Local) => {
                        self.take(pool, sr)?;
                        Some(SymKey::Local(sr))
                    }
                    // a global, wherever referenced from, is its winner
                    (_, _) => {
                        self.name_ref(pool, user, s.name, false)?;
                        Some(SymKey::Named(s.name))
                    }
                }
            }
        };
        if let (Some(key), Some(a)) = (key, got_slot_addend(r.kind, r.addend))
            && self.got_set.insert((key, a))
        {
            self.got.push((key, a));
        }
        Ok(())
    }

    fn drain(&mut self, pool: &Pool<'a>, user: &UserNames) -> Result<(), ElfLinkError> {
        while let Some((member, ordinal)) = self.work.pop() {
            let relocs = pool.members[member as usize]
                .obj
                .reloc_records(ordinal)
                .map_err(|err| pool.member_error(member, err))?;
            for r in &relocs {
                self.reloc(pool, user, member, r)?;
            }
        }
        Ok(())
    }
}

/// The closure of the user functions `funcs`, entered at `entry`, over
/// `pool`.
pub fn reach<'a>(
    entry: &str,
    funcs: &[CompiledFunction],
    pool: &Pool<'a>,
    user: &UserNames,
) -> Result<Live<'a>, ElfLinkError> {
    let mut live = Live {
        sections: Vec::new(),
        set: HashSet::new(),
        commons: Vec::new(),
        common_set: HashSet::new(),
        got: Vec::new(),
        got_set: HashSet::new(),
        weak_undefined: HashSet::new(),
        user_refs: HashSet::new(),
        unresolved: BTreeSet::new(),
        work: Vec::new(),
    };
    if !user.for_user(entry) {
        return Err(ElfLinkError::Unresolved(vec![entry.to_string()]));
    }
    for f in funcs {
        for r in &f.relocs {
            let name = match &r.kind {
                UserRelocKind::CallSite {
                    target: CallTarget::Func(_),
                } => continue,
                UserRelocKind::CallSite {
                    target: CallTarget::Extern(name),
                } => name,
                UserRelocKind::Page21 { target_sym }
                | UserRelocKind::PageOff12 { target_sym }
                | UserRelocKind::Pc32 { target_sym }
                | UserRelocKind::AbsPtr64 { target_sym } => target_sym,
            };
            if user.for_user(name.spelled()) {
                continue;
            }
            match pool.find(name.spelled().as_bytes()) {
                Some(r) => live.take(pool, r)?,
                None => {
                    live.unresolved.insert(name.to_string());
                }
            }
        }
    }
    live.drain(pool, user)?;
    while live.pull_constructors(pool)? {
        live.drain(pool, user)?;
    }
    if !live.unresolved.is_empty() {
        return Err(ElfLinkError::Unresolved(
            live.unresolved.into_iter().collect(),
        ));
    }
    Ok(live)
}
