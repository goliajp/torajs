//! The strings the placed units' code and name rows address, as the
//! program's: a string of the same bytes the program or another unit
//! has is shared, as a program compiled whole interns one literal once.

use std::collections::HashMap;

use torajs_core::ssa::{Module, StringLiteral};
use torajs_link::link_config::{UserStringEntry, UserStringKind};
use torajs_unit::{StringRow, UnitView};

/// The program's strings by their bytes, and those the units add.
pub(super) struct Strings {
    index: HashMap<(Vec<u8>, bool), usize>,
    next: usize,
    pub(super) added: Vec<UserStringEntry>,
}

impl Strings {
    pub(super) fn of(module: &Module) -> Strings {
        let index = (module.strings.iter().enumerate())
            .map(|(i, s)| ((s.bytes.clone(), s.is_latin1), i))
            .collect();
        Strings {
            index,
            next: module.strings.len(),
            added: Vec::new(),
        }
    }

    /// The index of the string `s`: that of the same bytes, or a new
    /// one.
    pub(super) fn intern(&mut self, s: &StringLiteral) -> usize {
        self.put(&s.bytes, s.is_latin1, s.length)
    }

    /// The index of string `i` of the unit `view`.
    pub(super) fn unit(&mut self, view: &UnitView, i: u32) -> usize {
        let s = view.row::<StringRow>(i as usize);
        self.put(s.bytes, s.is_latin1, s.length)
    }

    fn put(&mut self, bytes: &[u8], is_latin1: bool, length: u32) -> usize {
        if let Some(&i) = self.index.get(&(bytes.to_vec(), is_latin1)) {
            return i;
        }
        let i = self.next;
        self.next += 1;
        self.index.insert((bytes.to_vec(), is_latin1), i);
        self.added.push(UserStringEntry {
            sym: torajs_link::symbol::program_symbol(torajs_link::symbol::ProgramName::StrLit(
                i as u32,
            )),
            bytes: bytes.to_vec(),
            is_latin1,
            length,
            kind: UserStringKind::StaticStr,
            payload_alias: Some(torajs_link::symbol::program_symbol(
                torajs_link::symbol::ProgramName::StrDyn(i as u32),
            )),
        });
        i
    }
}
