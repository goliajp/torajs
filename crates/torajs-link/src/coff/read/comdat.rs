//! The two COFF records that change which definition a link keeps:
//! COMDAT sections, whose section definition record carries an
//! `IMAGE_COMDAT_SELECT_*` rule, and weak externals, undefined symbols
//! that fall back to a default.

use torajs_pe::{
    AuxSectionDefinition, AuxWeakExternal, IMAGE_COMDAT_SELECT_ASSOCIATIVE, IMAGE_SCN_LNK_COMDAT,
    IMAGE_SYM_CLASS_STATIC, IMAGE_SYM_CLASS_WEAK_EXTERNAL,
};

use super::object::{CoffMemberError, CoffMemberObj, CoffSymbolRow};

/// One COMDAT section and how the link picks among its copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Comdat {
    /// The section's ordinal.
    pub section: u32,
    /// `IMAGE_COMDAT_SELECT_*`.
    pub selection: u8,
    /// The COMDAT symbol whose name keys the selection: the first row
    /// after the section's own symbol defined in the section. `None`
    /// for an associative section, and for one without such a row.
    pub key: Option<u32>,
    /// For `IMAGE_COMDAT_SELECT_ASSOCIATIVE`, the section kept or
    /// dropped together with this one.
    pub associated: Option<u32>,
}

/// One weak external: an undefined symbol and its fallback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WeakExternal {
    /// The weak symbol's row.
    pub index: u32,
    /// The row of the symbol it resolves to when nothing defines it.
    pub default: u32,
    /// `IMAGE_WEAK_EXTERN_SEARCH_*`.
    pub search: u32,
}

/// Whether `row` is the section definition record of a section: a
/// static row with a value of 0 in that section, auxiliary record
/// following.
fn defines_section(row: &CoffSymbolRow<'_>) -> Option<u32> {
    let s = &row.sym;
    let n = s.section_number as u16;
    (s.storage_class == IMAGE_SYM_CLASS_STATIC
        && s.value == 0
        && s.number_of_aux_symbols > 0
        && (1..=0xfeff).contains(&n))
    .then_some(u32::from(n))
}

impl CoffMemberObj<'_> {
    /// Every COMDAT section in symbol table order.
    pub fn comdats(&self) -> Result<Vec<Comdat>, CoffMemberError> {
        let rows = self.symbols()?;
        let mut out = Vec::new();
        for (i, row) in rows.iter().enumerate() {
            let Some(section) = defines_section(row) else {
                continue;
            };
            let c = self.section(section)?.header.characteristics;
            if c & IMAGE_SCN_LNK_COMDAT == 0 {
                continue;
            }
            let def = AuxSectionDefinition::parse(row.aux)?;
            let comdat = if def.selection == IMAGE_COMDAT_SELECT_ASSOCIATIVE {
                Comdat {
                    section,
                    selection: def.selection,
                    key: None,
                    associated: Some(u32::from(def.number)),
                }
            } else {
                let key = rows[i + 1..]
                    .iter()
                    .find(|r| u32::from(r.sym.section_number as u16) == section)
                    .map(|r| r.index);
                Comdat {
                    section,
                    selection: def.selection,
                    key,
                    associated: None,
                }
            };
            out.push(comdat);
        }
        Ok(out)
    }

    /// Every weak external in symbol table order.
    pub fn weak_externals(&self) -> Result<Vec<WeakExternal>, CoffMemberError> {
        let mut out = Vec::new();
        for row in self.symbols()? {
            if row.sym.storage_class != IMAGE_SYM_CLASS_WEAK_EXTERNAL {
                continue;
            }
            let aux = AuxWeakExternal::parse(row.aux)?;
            out.push(WeakExternal {
                index: row.index,
                default: aux.tag_index,
                search: aux.characteristics,
            });
        }
        Ok(out)
    }
}
