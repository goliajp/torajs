//! Every name's final address, once the layout is known: the user
//! functions and the fn address aliases, the baked tables and data
//! globals, the members' definitions by name (first archive wins),
//! commons, and 0 for a weak reference nothing defines.

use std::collections::{HashMap, HashSet};

use super::ElfLinkError;
use super::layout::Layout;
use super::patch::{Target, got_slot_addend};
use super::pool::{Pool, SymRef};
use super::reach::{Live, SymKey};
use crate::fn_addr_syms::parse_fn_addr_alias;
use crate::format::Elf64;
use crate::link_config::LinkConfig;
use crate::member_record::{RelocRecord, RelocTarget, SectionKind, SymbolPlace, SymbolScope};
use crate::resolve::SymLookup;

pub struct Syms<'l, 'a> {
    pool: &'l Pool<'a>,
    layout: &'l Layout<'a>,
    live: &'l Live<'a>,
    /// Every user function with bytes, by name.
    user_fns: HashMap<&'l [u8], u64>,
    /// The exported ones, what a member's reference can land on.
    face_fns: HashMap<&'l [u8], u64>,
    /// The data globals, which a member's reference never lands on.
    data_globals: HashSet<&'l [u8]>,
}

impl<'l, 'a> Syms<'l, 'a> {
    pub fn new(
        cfg: &'l LinkConfig<Elf64>,
        pool: &'l Pool<'a>,
        layout: &'l Layout<'a>,
        live: &'l Live<'a>,
    ) -> Self {
        let defined = || {
            cfg.funcs
                .iter()
                .zip(&layout.fn_vaddrs)
                .filter(|(f, _)| !f.bytes.is_empty())
        };
        let user_fns = defined()
            .map(|(f, v)| (f.name.spelled().as_bytes(), *v))
            .collect();
        let face_fns = defined()
            .filter(|(f, _)| f.exported)
            .map(|(f, v)| (f.name.spelled().as_bytes(), *v))
            .collect();
        let data_globals = cfg
            .data_globals
            .iter()
            .map(|g| g.sym.spelled().as_bytes())
            .collect();
        Syms {
            pool,
            layout,
            live,
            user_fns,
            face_fns,
            data_globals,
        }
    }

    /// A definition of the link's own, the way a user function names it.
    fn user(&self, name: &[u8]) -> Option<u64> {
        if let Some(v) = self.user_fns.get(name) {
            return Some(*v);
        }
        let text = std::str::from_utf8(name).ok()?;
        if let Some(i) = parse_fn_addr_alias(text) {
            return self.layout.fn_vaddrs.get(i).copied();
        }
        crate::resolve::SymLookup::image_vaddr(
            &self.layout.syms,
            crate::symbol::ImageName::read(text),
        )
    }

    /// What the program offers the runtime under the config's
    /// spelling: an exported function or a table.
    fn face(&self, name: &[u8]) -> Option<u64> {
        if let Some(v) = self.face_fns.get(name) {
            return Some(*v);
        }
        if self.data_globals.contains(name) {
            return None;
        }
        crate::resolve::SymLookup::image_vaddr(
            &self.layout.syms,
            crate::symbol::ImageName::read(std::str::from_utf8(name).ok()?),
        )
    }

    /// The winner of `name` among the members.
    fn member(&self, name: &[u8]) -> Option<u64> {
        self.pool.find(name).and_then(|r| self.sym(r))
    }

    fn named(&self, name: &'a [u8]) -> Option<u64> {
        self.face(name)
            .or_else(|| self.member(name))
            .or_else(|| self.live.weak_undefined.contains(name).then_some(0))
    }

    /// Row `r` of its member's symbol table.
    pub fn sym(&self, r: SymRef) -> Option<u64> {
        let s = self.pool.symbol(r);
        match s.place {
            SymbolPlace::Section { ordinal, offset } => {
                // a global resolves by name wherever it is defined,
                // the program's face first, as the reach pass reads it
                if s.scope != SymbolScope::Local {
                    if let Some(v) = self.face(s.name) {
                        return Some(v);
                    }
                    if let Some(w) = self.pool.find(s.name)
                        && w != r
                    {
                        return self.sym(w);
                    }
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
        if let Some(a) = got_slot_addend(r.kind, r.addend) {
            let k = match (s.place, s.scope) {
                (_, SymbolScope::Local) if s.place != SymbolPlace::Undefined => SymKey::Local(key),
                _ => SymKey::Named(s.name),
            };
            let addr = self
                .layout
                .got_slot_vaddr((k, a))
                .ok_or_else(|| unresolved(s.name))?;
            return Ok(Target { addr, tls });
        }
        let addr = self.sym(key).ok_or_else(|| unresolved(s.name))?;
        Ok(Target { addr, tls })
    }
}

impl SymLookup for Syms<'_, '_> {
    fn vaddr(&self, name: &crate::symbol::Symbol) -> Option<u64> {
        let bytes = name.spelled().as_bytes();
        self.user(bytes).or_else(|| self.member(bytes))
    }

    fn image_vaddr(&self, name: crate::symbol::ImageName<'_>) -> Option<u64> {
        let bytes = name.text().as_bytes();
        self.user(bytes).or_else(|| self.member(bytes))
    }
}
