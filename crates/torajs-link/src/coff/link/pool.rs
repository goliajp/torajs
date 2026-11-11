//! Every input of a PE link read once, and the definition each global
//! name resolves to. Objects named on the link come first, then the
//! `.lib` members in archive and file order, read from the files or
//! from their runtime image alike; a name resolves to the
//! first input defining it, except that a section definition replaces
//! a common one and a larger copy of an `IMAGE_COMDAT_SELECT_LARGEST`
//! COMDAT replaces a smaller one. A short import defines `__imp_X`,
//! its IAT slot, and for code also `X`, a stub that jumps through it.
//! After the archives come the members the link synthesizes, then an
//! import for each `__imp_X` a member refers to that nothing defines,
//! from the DLL [`dll_of`] lists `X` under.

use std::collections::HashMap;

use torajs_pe::{IMAGE_COMDAT_SELECT_LARGEST, IMPORT_OBJECT_CODE};
use torajs_rtimage::archive::ArMember;
use torajs_rtimage::image::Image;
use torajs_rtimage::member_name::MemberName;

use super::{PeLibs, PeLinkError, PeLinkInput};
use crate::coff::crt::dll_of;
use crate::coff::read::archive::{CoffArMember, parse_coff_archive};
use crate::coff::read::comdat::{Comdat, WeakExternal};
use crate::coff::read::import::{IMP_PREFIX, ShortImport};
use crate::coff::read::object::{CoffMemberError, CoffMemberObj};
use crate::coff::read::records::section_record;
use crate::member_record::{SectionRecord, SymbolPlace, SymbolRecord, SymbolScope};

/// One member object with its tables decoded.
pub(super) struct Member<'a> {
    /// The input it comes from: an object's position, or the object
    /// count plus the archive's.
    pub(super) input: usize,
    pub(super) obj: CoffMemberObj<'a>,
    /// By ordinal less one.
    pub(super) sections: Vec<SectionRecord<'a>>,
    /// By symbol table row; auxiliary rows are `None`.
    pub(super) symbols: Vec<Option<SymbolRecord<'a>>>,
    /// By section ordinal.
    pub(super) comdats: HashMap<u32, Comdat>,
    /// By the weak symbol's row.
    pub(super) weak: HashMap<u32, WeakExternal>,
    /// The associative sections kept or dropped with each section.
    pub(super) associates: HashMap<u32, Vec<u32>>,
}

/// A symbol table row of a member.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct SymRef {
    pub(super) member: u32,
    pub(super) row: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Def {
    Sym(SymRef),
    /// The IAT slot of import `n`.
    Slot(u32),
    /// The stub of import `n`.
    Stub(u32),
}

pub(super) struct Pool<'a> {
    pub(super) members: Vec<Member<'a>>,
    pub(super) imports: Vec<ShortImport<'a>>,
    /// The input each import comes from.
    pub(super) import_input: Vec<usize>,
    pub(super) objects: usize,
    pub(super) index: HashMap<&'a [u8], Def>,
    /// Each import's symbol, the name `__imp_` prefixes for its slot.
    pub(super) imp_index: HashMap<&'a [u8], u32>,
    /// The first weak external of each name, the fallback when nothing
    /// defines it.
    pub(super) weak_index: HashMap<&'a [u8], SymRef>,
    /// The largest size and alignment each common name asks for.
    pub(super) commons: HashMap<&'a [u8], (u64, u64)>,
    /// The undefined `__imp_` names members refer to.
    imp_refs: Vec<&'a [u8]>,
}

impl<'a> Pool<'a> {
    /// `input`, then the synthesized `crt` members, each named.
    pub(super) fn read(
        input: &PeLinkInput<'a>,
        crt: &[(&'a str, &'a [u8])],
    ) -> Result<Pool<'a>, PeLinkError> {
        let mut pool = Pool {
            members: Vec::new(),
            imports: Vec::new(),
            import_input: Vec::new(),
            objects: input.objects.len(),
            index: HashMap::new(),
            imp_index: HashMap::new(),
            weak_index: HashMap::new(),
            commons: HashMap::new(),
            imp_refs: Vec::new(),
        };
        for (i, &(name, data)) in input.objects.iter().enumerate() {
            let name = MemberName::new(name);
            pool.add_object(i, ArMember { name, data })?;
        }
        let at = pool.objects + pool.read_libs(&input.libs)?;
        for &(name, data) in crt {
            let name = MemberName::new(name);
            pool.add_object(at, ArMember { name, data })?;
        }
        for name in std::mem::take(&mut pool.imp_refs) {
            let symbol = &name[IMP_PREFIX.len()..];
            if pool.index.contains_key(name) || pool.imp_index.contains_key(symbol) {
                continue;
            }
            // a name the table does not list stays undefined
            if let Some(dll) = dll_of(symbol) {
                pool.add_import(at, ShortImport::by_name(symbol, dll.as_bytes()));
            }
        }
        Ok(pool)
    }

    /// Every member of `libs`, archive by archive; the number of
    /// archives.
    fn read_libs(&mut self, libs: &PeLibs<'a>) -> Result<usize, PeLinkError> {
        match *libs {
            PeLibs::Archives(ref libs) => {
                for (a, lib) in libs.iter().enumerate() {
                    let at = self.objects + a;
                    let ar = parse_coff_archive(lib)
                        .map_err(|err| PeLinkError::Archive { input: at, err })?;
                    for m in ar.members {
                        self.add_member(at, m)?;
                    }
                }
                Ok(libs.len())
            }
            PeLibs::Image(bytes) => {
                let image = Image::parse(bytes).map_err(PeLinkError::Image)?;
                for a in 0..image.archive_count() {
                    let at = self.objects + a;
                    for raw in image.members(a) {
                        let m = CoffArMember::classify(raw).map_err(|err| PeLinkError::Import {
                            input: at,
                            member: raw.name.to_string(),
                            err,
                        })?;
                        self.add_member(at, m)?;
                    }
                }
                Ok(image.archive_count())
            }
        }
    }

    fn add_member(&mut self, input: usize, m: CoffArMember<'a>) -> Result<(), PeLinkError> {
        match m {
            CoffArMember::Object(m) => self.add_object(input, m),
            CoffArMember::Import { import, .. } => {
                self.add_import(input, import);
                Ok(())
            }
        }
    }

    fn add_object(&mut self, input: usize, raw: ArMember<'a>) -> Result<(), PeLinkError> {
        let bad = |err| PeLinkError::Member {
            input,
            member: raw.name.to_string(),
            err,
        };
        let obj = CoffMemberObj::parse(raw).map_err(bad)?;
        let sections: Vec<_> = obj.sections().iter().map(section_record).collect();
        let records = obj.symbol_table().map_err(bad)?;
        let comdats: HashMap<u32, Comdat> = obj
            .comdats()
            .map_err(bad)?
            .into_iter()
            .map(|c| (c.section, c))
            .collect();
        let weak = obj.weak_externals().map_err(bad)?;
        for c in comdats.values() {
            if let Some(ordinal) = c.associated.filter(|&a| obj.section(a).is_err()) {
                return Err(bad(CoffMemberError::NoSection { ordinal }));
            }
        }
        let mut associates: HashMap<u32, Vec<u32>> = HashMap::new();
        for c in comdats.values() {
            if let Some(parent) = c.associated {
                associates.entry(parent).or_default().push(c.section);
            }
        }
        associates.values_mut().for_each(|v| v.sort_unstable());
        let rows = records.last().map_or(0, |r| r.index as usize + 1);
        let mut symbols = vec![None; rows];
        for r in records {
            symbols[r.index as usize] = Some(r);
        }
        if let Some(w) = weak.iter().find(|w| !is_row(&symbols, w.default)) {
            return Err(bad(CoffMemberError::BadSymbolIndex { index: w.default }));
        }
        let member = Member {
            input,
            sections,
            obj,
            symbols,
            comdats,
            weak: weak.into_iter().map(|w| (w.index, w)).collect(),
            associates,
        };
        let at = self.members.len() as u32;
        self.members.push(member);
        self.index_member(at);
        Ok(())
    }

    fn index_member(&mut self, at: u32) {
        let m = &self.members[at as usize];
        let mut defs = Vec::new();
        for s in m.symbols.iter().flatten() {
            let r = SymRef {
                member: at,
                row: s.index,
            };
            match (s.scope, s.place) {
                (SymbolScope::Weak, _) => {
                    self.weak_index.entry(s.name).or_insert(r);
                }
                (SymbolScope::Global, SymbolPlace::Common { size, align }) => {
                    let c = self.commons.entry(s.name).or_insert((size, align));
                    *c = (c.0.max(size), c.1.max(align));
                    defs.push((s.name, r));
                }
                (SymbolScope::Global, SymbolPlace::Undefined) => {
                    if s.name.starts_with(IMP_PREFIX) {
                        self.imp_refs.push(s.name);
                    }
                }
                (SymbolScope::Local, _) => {}
                (SymbolScope::Global, _) => defs.push((s.name, r)),
            }
        }
        for (name, r) in defs {
            match self.index.get(name) {
                None => {
                    self.index.insert(name, Def::Sym(r));
                }
                Some(&Def::Sym(prev)) if self.replaces(r, prev) => {
                    self.index.insert(name, Def::Sym(r));
                }
                Some(_) => {}
            }
        }
    }

    /// Whether definition `new` wins over the earlier `prev`.
    fn replaces(&self, new: SymRef, prev: SymRef) -> bool {
        let common = |r| matches!(self.symbol(r).place, SymbolPlace::Common { .. });
        if common(prev) {
            return !common(new);
        }
        match (self.largest_size(new), self.largest_size(prev)) {
            (Some(n), Some(p)) => n > p,
            _ => false,
        }
    }

    /// The section size when `r` keys a COMDAT selected by size.
    fn largest_size(&self, r: SymRef) -> Option<u64> {
        let SymbolPlace::Section { ordinal, .. } = self.symbol(r).place else {
            return None;
        };
        let m = &self.members[r.member as usize];
        let c = m.comdats.get(&ordinal)?;
        (c.selection == IMAGE_COMDAT_SELECT_LARGEST && c.key == Some(r.row))
            .then(|| m.sections[ordinal as usize - 1].size)
    }

    fn add_import(&mut self, input: usize, import: ShortImport<'a>) {
        let n = self.imports.len() as u32;
        self.imp_index.entry(import.symbol).or_insert(n);
        if import.header.kind() == IMPORT_OBJECT_CODE {
            self.index.entry(import.symbol).or_insert(Def::Stub(n));
        }
        self.imports.push(import);
        self.import_input.push(input);
    }

    /// Row `row` of `member` as a relocation names it, `Err` when it
    /// names no symbol row.
    pub(super) fn row(&self, member: u32, row: u32) -> Result<SymRef, PeLinkError> {
        if is_row(&self.members[member as usize].symbols, row) {
            Ok(SymRef { member, row })
        } else {
            Err(self.member_error(member, CoffMemberError::BadSymbolIndex { index: row }))
        }
    }

    pub(super) fn symbol(&self, r: SymRef) -> &SymbolRecord<'a> {
        self.members[r.member as usize].symbols[r.row as usize]
            .as_ref()
            .expect("relocations and indexes name symbol rows")
    }

    pub(super) fn section(&self, member: u32, ordinal: u32) -> Option<&SectionRecord<'a>> {
        let i = ordinal.checked_sub(1)?;
        self.members[member as usize].sections.get(i as usize)
    }

    pub(super) fn member_name(&self, member: u32) -> String {
        self.members[member as usize].obj.name.to_string()
    }

    /// Whether `member` was named on the link rather than found in a
    /// `.lib`.
    pub(super) fn is_object(&self, member: u32) -> bool {
        self.members[member as usize].input < self.objects
    }

    pub(super) fn member_error(&self, member: u32, err: CoffMemberError) -> PeLinkError {
        let m = &self.members[member as usize];
        PeLinkError::Member {
            input: m.input,
            member: m.obj.name.to_string(),
            err,
        }
    }
}

/// Whether `row` is a symbol row of `symbols`, not past the table or
/// an auxiliary record.
fn is_row(symbols: &[Option<SymbolRecord<'_>>], row: u32) -> bool {
    symbols.get(row as usize).is_some_and(Option::is_some)
}
