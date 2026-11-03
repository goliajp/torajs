//! Every member of an ELF runtime image, read once, and the index of
//! the global symbols they define. A name resolves to the first
//! archive defining it, in link search order, a global definition
//! taking precedence over a weak one wherever each sits.

use std::collections::HashMap;

use torajs_rtimage::image::Image;

use super::ElfLinkError;
use crate::elf::read::member_obj::{ElfMachine, ElfMemberError, ElfMemberObj};
use crate::member_record::{SectionRecord, SymbolPlace, SymbolRecord, SymbolScope};

/// One member object with its tables decoded.
pub struct Member<'a> {
    /// The archive it comes from, in link search order.
    pub archive: usize,
    pub obj: ElfMemberObj<'a>,
    /// By ordinal; section 0 is `None`.
    pub sections: Vec<Option<SectionRecord<'a>>>,
    /// `symbols[i]` is row `i + 1` of the member's symbol table.
    pub symbols: Vec<SymbolRecord<'a>>,
}

/// A symbol table row of a member: the key a relocation names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SymRef {
    pub member: u32,
    /// 1-based row.
    pub row: u32,
}

pub struct Pool<'a> {
    pub members: Vec<Member<'a>>,
    index: HashMap<&'a [u8], SymRef>,
}

impl<'a> Pool<'a> {
    /// Every member of `image`, each an object for `machine`.
    pub fn read(image: &Image<'a>, machine: ElfMachine) -> Result<Pool<'a>, ElfLinkError> {
        let mut members: Vec<Member<'a>> = Vec::new();
        let mut index: HashMap<&'a [u8], SymRef> = HashMap::new();
        for archive in 0..image.archive_count() {
            for raw in image.members(archive) {
                let name = raw.name.to_string();
                let bad = |err| ElfLinkError::Member {
                    archive,
                    member: name.clone(),
                    err,
                };
                let obj = ElfMemberObj::parse(raw).map_err(bad)?;
                same_machine(&obj, archive, machine)?;
                let sections = obj.section_table();
                let symbols = obj.symbol_table().map_err(bad)?;
                let member = members.len() as u32;
                for (i, s) in symbols.iter().enumerate() {
                    if s.scope == SymbolScope::Local || s.place == SymbolPlace::Undefined {
                        continue;
                    }
                    let here = SymRef {
                        member,
                        row: i as u32 + 1,
                    };
                    match index.get(s.name) {
                        None => {
                            index.insert(s.name, here);
                        }
                        // a weak definition yields to the first global one
                        Some(prev)
                            if s.scope == SymbolScope::Global
                                && members[prev.member as usize].symbols[prev.row as usize - 1]
                                    .scope
                                    == SymbolScope::Weak =>
                        {
                            index.insert(s.name, here);
                        }
                        Some(_) => {}
                    }
                }
                members.push(Member {
                    archive,
                    obj,
                    sections,
                    symbols,
                });
            }
        }
        Ok(Pool { members, index })
    }

    /// The definition `name` resolves to, if any member defines it.
    pub fn find(&self, name: &[u8]) -> Option<SymRef> {
        self.index.get(name).copied()
    }

    pub fn symbol(&self, r: SymRef) -> &SymbolRecord<'a> {
        &self.members[r.member as usize].symbols[r.row as usize - 1]
    }

    pub fn section(&self, member: u32, ordinal: u32) -> Option<&SectionRecord<'a>> {
        self.members[member as usize]
            .sections
            .get(ordinal as usize)?
            .as_ref()
    }

    /// `err`, raised reading member `member`, as the link error naming
    /// it and its archive.
    pub fn member_error(&self, member: u32, err: ElfMemberError) -> ElfLinkError {
        let m = &self.members[member as usize];
        ElfLinkError::Member {
            archive: m.archive,
            member: m.obj.name.to_string(),
            err,
        }
    }

    pub fn member_name(&self, member: u32) -> String {
        self.members[member as usize].obj.name.to_string()
    }
}

/// A member for another instruction set than the executable's is
/// refused by name, never patched into it.
fn same_machine(
    obj: &ElfMemberObj<'_>,
    archive: usize,
    machine: ElfMachine,
) -> Result<(), ElfLinkError> {
    if obj.machine == machine {
        return Ok(());
    }
    Err(ElfLinkError::ForeignMachine {
        archive,
        member: obj.name.to_string(),
        machine: obj.machine,
    })
}

#[cfg(test)]
mod tests {
    use torajs_rtimage::image::Image;

    use super::*;
    use crate::elf::read::archive::tests::gnu_archive;
    use crate::elf::read::image::build_elf_image;
    use crate::elf::read::tests::object;

    #[test]
    fn a_member_for_another_instruction_set_is_refused_by_name() {
        let arm = object(&[]);
        let mut x86 = object(&[]);
        x86[18..20].copy_from_slice(&62u16.to_le_bytes());
        let a = gnu_archive(&[("a.o", arm.as_slice())]);
        let b = gnu_archive(&[("x.o", x86.as_slice())]);
        let (a, b) = (a.as_slice(), b.as_slice());
        let read = |archives: &[&[u8]], machine| {
            let image = build_elf_image(archives).unwrap();
            Pool::read(&Image::parse(&image).unwrap(), machine).map(|p| p.members.len())
        };
        assert_eq!(read(&[a], ElfMachine::Aarch64).unwrap(), 1);
        assert_eq!(read(&[b], ElfMachine::X86_64).unwrap(), 1);
        for (archives, machine, foreign, name) in [
            ([a, b], ElfMachine::Aarch64, ElfMachine::X86_64, "x.o"),
            ([b, a], ElfMachine::X86_64, ElfMachine::Aarch64, "a.o"),
        ] {
            let Err(err) = read(&archives, machine) else {
                panic!("a {foreign:?} member was read into a {machine:?} link");
            };
            assert!(matches!(
                err,
                ElfLinkError::ForeignMachine {
                    archive: 1,
                    ref member,
                    machine: m,
                } if member == name && m == foreign
            ));
        }
    }
}
