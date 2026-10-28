//! Every name's final address, once the layout is known: the user
//! functions and the fn address aliases, the baked tables and data
//! globals, the members' definitions by name (first archive wins),
//! commons, and 0 for a weak reference nothing defines.

use std::collections::HashMap;

use super::ElfLinkError;
use super::layout::Layout;
use super::patch::Target;
use super::pool::{Pool, SymRef};
use super::reach::{Live, SymKey};
use super::user::{elf_spelling, macho_spelling};
use crate::fn_addr_syms::parse_fn_addr_alias;
use crate::format::Elf64;
use crate::link_config::LinkConfig;
use crate::member_record::{
    RelocKind, RelocRecord, RelocTarget, SectionKind, SymbolPlace, SymbolScope,
};
use crate::resolve::SymLookup;

pub struct Syms<'l, 'a> {
    pool: &'l Pool<'a>,
    layout: &'l Layout<'a>,
    live: &'l Live<'a>,
    user_fns: HashMap<&'l [u8], u64>,
}

impl<'l, 'a> Syms<'l, 'a> {
    pub fn new(
        cfg: &'l LinkConfig<Elf64>,
        pool: &'l Pool<'a>,
        layout: &'l Layout<'a>,
        live: &'l Live<'a>,
    ) -> Self {
        let user_fns = cfg
            .funcs
            .iter()
            .zip(&layout.fn_vaddrs)
            .filter(|(f, _)| !f.bytes.is_empty())
            .map(|(f, v)| (f.name.as_bytes(), *v))
            .collect();
        Syms {
            pool,
            layout,
            live,
            user_fns,
        }
    }

    /// A definition of the link's own, by the config's spelling.
    fn user(&self, name: &[u8]) -> Option<u64> {
        if let Some(v) = self.user_fns.get(name) {
            return Some(*v);
        }
        let text = std::str::from_utf8(name).ok()?;
        if let Some(i) = parse_fn_addr_alias(text) {
            return self.layout.fn_vaddrs.get(i).copied();
        }
        self.layout.syms.get(text).copied()
    }

    /// A definition of the link's own, by a member's spelling.
    fn user_for_member(&self, name: &[u8]) -> Option<u64> {
        self.user(name).or_else(|| self.user(&macho_spelling(name)))
    }

    /// The winner of `name` among the members.
    fn member(&self, name: &[u8]) -> Option<u64> {
        self.pool.find(name).and_then(|r| self.sym(r))
    }

    fn named(&self, name: &'a [u8]) -> Option<u64> {
        self.user_for_member(name)
            .or_else(|| self.member(name))
            .or_else(|| self.live.weak_undefined.contains(name).then_some(0))
    }

    /// Row `r` of its member's symbol table.
    pub fn sym(&self, r: SymRef) -> Option<u64> {
        let s = self.pool.symbol(r);
        match s.place {
            SymbolPlace::Section { ordinal, offset } => {
                if s.scope != SymbolScope::Local
                    && let Some(w) = self.pool.find(s.name)
                    && w != r
                {
                    return self.sym(w);
                }
                Some(self.layout.section_vaddr(r.member, ordinal)? + offset)
            }
            SymbolPlace::Common { .. } => self.layout.commons.get(s.name).copied(),
            SymbolPlace::Absolute(v) => Some(v),
            SymbolPlace::Undefined => self.named(s.name),
        }
    }

    pub fn key(&self, k: SymKey<'a>) -> Option<u64> {
        match k {
            SymKey::Named(n) => self.named(n),
            SymKey::Local(r) => self.sym(r),
        }
    }

    fn is_tls_section(&self, member: u32, ordinal: u32) -> bool {
        self.pool
            .section(member, ordinal)
            .is_some_and(|s| matches!(s.kind, SectionKind::TlsData | SectionKind::TlsBss))
    }

    /// The target of `r`, a relocation of `member`.
    pub fn target(&self, member: u32, r: &RelocRecord) -> Result<Target, ElfLinkError> {
        let unresolved = |name: &[u8]| {
            ElfLinkError::Unresolved(vec![String::from_utf8_lossy(name).into_owned()])
        };
        let key = match r.target {
            RelocTarget::Section(ordinal) => {
                let addr = self
                    .layout
                    .section_vaddr(member, ordinal)
                    .ok_or_else(|| unresolved(b"<section>"))?;
                return Ok(Target {
                    addr,
                    tls: self.is_tls_section(member, ordinal),
                });
            }
            RelocTarget::Symbol(row) => SymRef { member, row },
        };
        let s = self.pool.symbol(key);
        let tls = s.is_tls
            || matches!(s.place, SymbolPlace::Section { ordinal, .. } if self.is_tls_section(member, ordinal));
        if matches!(r.kind, RelocKind::GotPageHi21 | RelocKind::GotPageLo12) {
            let k = match (s.place, s.scope) {
                (_, SymbolScope::Local) if s.place != SymbolPlace::Undefined => SymKey::Local(key),
                _ => SymKey::Named(s.name),
            };
            let addr = self
                .layout
                .got_slot_vaddr((k, r.addend))
                .ok_or_else(|| unresolved(s.name))?;
            return Ok(Target { addr, tls });
        }
        let addr = self.sym(key).ok_or_else(|| unresolved(s.name))?;
        Ok(Target { addr, tls })
    }
}

impl SymLookup for Syms<'_, '_> {
    fn vaddr(&self, name: &str) -> Option<u64> {
        let b = name.as_bytes();
        self.user(b)
            .or_else(|| self.member(b))
            .or_else(|| elf_spelling(b).and_then(|n| self.member(n)))
    }
}
