//! What a reference resolves to: a member's row through its scope
//! (a local is where it is, a global is whatever its name resolves to,
//! a weak external falls back to its default), and a name through the
//! names the link defines, the pool's index and the weak externals.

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

impl<'a> Pool<'a> {
    /// Where a reference to row `r` lands; `Err` is the row's name when
    /// nothing defines it.
    pub(super) fn locate(&self, r: SymRef) -> Result<Loc<'a>, &'a [u8]> {
        let s = self.symbol(r);
        match s.scope {
            SymbolScope::Local => self.defined(r).ok_or(s.name),
            SymbolScope::Global => self.by_name(s.name, None).ok_or(s.name),
            SymbolScope::Weak => {
                let w = self.members[r.member as usize].weak[&r.row];
                if let Some(l) = self.by_name(s.name, Some(w.search)) {
                    return Ok(l);
                }
                let default = SymRef {
                    member: r.member,
                    row: w.default,
                };
                // a default that is itself weak would chain without end
                match self.symbol(default).scope {
                    SymbolScope::Weak => Err(s.name),
                    _ => self.locate(default),
                }
            }
        }
    }

    /// What `name` resolves to: a name the link defines, else the
    /// index's definition, else (for a reference that is not itself
    /// weak) a weak external's default. `search` is the referencing
    /// weak external's; `NOLIBRARY` takes no definition from a `.lib`.
    pub(super) fn by_name(&self, name: &[u8], search: Option<u32>) -> Option<Loc<'a>> {
        match name {
            b"__ImageBase" => return Some(Loc::ImageBase),
            b"_tls_index" => return Some(Loc::TlsIndex),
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
                return Some(match d {
                    Def::Sym(r) => self.defined(r).expect("the index holds definitions"),
                    Def::Slot(n) => Loc::Slot(n),
                    Def::Stub(n) => Loc::Stub(n),
                });
            }
        }
        match search {
            None => self.locate(*self.weak_index.get(name)?).ok(),
            Some(_) => None,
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
