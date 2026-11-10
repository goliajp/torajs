//! What a reference resolves to: a member's row through its scope
//! (a local is where it is, a global is whatever its name resolves to,
//! a weak external falls back to its default), and a name through the
//! names the link defines, the pool's index and the weak externals.
//! A default may itself be weak; a chain of defaults that comes back
//! to a weak external it already passed is an error, not a loop.

use torajs_pe::IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY;

use super::pool::{Def, Pool, SymRef};
use crate::coff::read::import::IMP_PREFIX;
use crate::member_record::{SymbolPlace, SymbolScope};

/// Where a reference lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) enum Loc<'a> {
    Section {
        member: u32,
        ordinal: u32,
        offset: u64,
    },
    Absolute(u64),
    /// Tentative storage, by name.
    Common(&'a [u8]),
    Slot(u32),
    Stub(u32),
    /// `__ImageBase`, the image's own load address.
    ImageBase,
    /// `_tls_index`, the slot the loader stores the TLS index in.
    TlsIndex,
}

/// Why a reference lands nowhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Miss<'a> {
    /// Nothing defines this name.
    Undefined(&'a [u8]),
    /// This weak external's chain of defaults comes back to itself.
    WeakCycle(&'a [u8]),
}

impl<'a> Pool<'a> {
    /// Where a reference to row `r` lands.
    pub(super) fn locate(&self, r: SymRef) -> Result<Loc<'a>, Miss<'a>> {
        self.locate_in(r, &mut Vec::new())
    }

    /// [`Self::locate`], `seen` the weak externals passed on the way.
    fn locate_in(&self, r: SymRef, seen: &mut Vec<SymRef>) -> Result<Loc<'a>, Miss<'a>> {
        let s = self.symbol(r);
        match s.scope {
            SymbolScope::Local => self.defined(r).ok_or(Miss::Undefined(s.name)),
            SymbolScope::Global => self
                .by_name_in(s.name, None, seen)?
                .ok_or(Miss::Undefined(s.name)),
            SymbolScope::Weak => {
                if seen.contains(&r) {
                    return Err(Miss::WeakCycle(s.name));
                }
                seen.push(r);
                let w = self.members[r.member as usize].weak[&r.row];
                if let Some(l) = self.by_name_in(s.name, Some(w.search), seen)? {
                    return Ok(l);
                }
                let default = SymRef {
                    member: r.member,
                    row: w.default,
                };
                self.locate_in(default, seen)
            }
        }
    }

    /// What `name` resolves to: a name the link defines, else the
    /// index's definition, else (for a reference that is not itself
    /// weak) a weak external's default. `search` is the referencing
    /// weak external's; `NOLIBRARY` takes no definition from a `.lib`.
    pub(super) fn by_name(
        &self,
        name: &[u8],
        search: Option<u32>,
    ) -> Result<Option<Loc<'a>>, Miss<'a>> {
        self.by_name_in(name, search, &mut Vec::new())
    }

    fn by_name_in(
        &self,
        name: &[u8],
        search: Option<u32>,
        seen: &mut Vec<SymRef>,
    ) -> Result<Option<Loc<'a>>, Miss<'a>> {
        match name {
            b"__ImageBase" => return Ok(Some(Loc::ImageBase)),
            b"_tls_index" => return Ok(Some(Loc::TlsIndex)),
            _ => {}
        }
        let slot = || {
            let symbol = name.strip_prefix(IMP_PREFIX)?;
            self.imp_index.get(symbol).map(|&n| Def::Slot(n))
        };
        if let Some(d) = self.index.get(name).copied().or_else(slot) {
            let input = match d {
                Def::Sym(r) => self.members[r.member as usize].input,
                Def::Slot(n) | Def::Stub(n) => self.import_input[n as usize],
            };
            if search != Some(IMAGE_WEAK_EXTERN_SEARCH_NOLIBRARY) || input < self.objects {
                return Ok(Some(match d {
                    Def::Sym(r) => self.defined(r).expect("the index holds definitions"),
                    Def::Slot(n) => Loc::Slot(n),
                    Def::Stub(n) => Loc::Stub(n),
                }));
            }
        }
        let Some(&weak) = self.weak_index.get(name).filter(|_| search.is_none()) else {
            return Ok(None);
        };
        match self.locate_in(weak, seen) {
            Ok(l) => Ok(Some(l)),
            Err(Miss::Undefined(_)) => Ok(None),
            Err(cycle) => Err(cycle),
        }
    }

    /// Where defined row `r` lives, `None` when it is undefined.
    fn defined(&self, r: SymRef) -> Option<Loc<'a>> {
        let s = self.symbol(r);
        Some(match s.place {
            SymbolPlace::Undefined => return None,
            SymbolPlace::Absolute(v) => Loc::Absolute(v),
            SymbolPlace::Common { .. } => Loc::Common(s.name),
            SymbolPlace::Section { ordinal, offset } => Loc::Section {
                member: r.member,
                ordinal,
                offset,
            },
        })
    }

    /// The definition the index holds for `name`, if a member's row.
    pub(super) fn winner(&self, name: &[u8]) -> Option<SymRef> {
        match self.index.get(name)? {
            Def::Sym(r) => Some(*r),
            Def::Slot(_) | Def::Stub(_) => None,
        }
    }
}
