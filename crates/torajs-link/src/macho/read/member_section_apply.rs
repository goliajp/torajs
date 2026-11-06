//! The relocs of a member's `__TEXT` sections other than `__text`.
//!
//! An absolute address cannot sit in `__TEXT` (dyld would have to slide
//! a code-signed page), so the only relocs there are differences: a
//! `SUBTRACTOR` naming `B`, then an `UNSIGNED` naming `A` at the same
//! site, which becomes `A - B` plus the addend it holds. x86-64 members
//! carry them in `__TEXT,__const` for LLVM's relative lookup tables
//! (`.long target - table`); both ends are labels of the member, laid
//! out apart, so the field the assembler left holds only the addend.
//! arm64 members carry relocs there only in `__eh_frame`; their
//! sections are copied as they are, unpatched.

use torajs_macho::X86_64_RELOC_UNSIGNED as UNSIGNED;

use crate::isa_ops::IsaOps;
use crate::macho::read::member_apply::{MemberRelocApplyError, Walk};
use crate::macho::read::member_obj::MemberObj;
use crate::macho::read::member_reloc::MemberRelocEntry;
use crate::macho::write::data_section_layout::DataSectionLayout;
use crate::macho::write::non_text_layout::NonTextSectionLayout;
use crate::resolve::{SymLookup, SymTable};

type Sections<'s> = (&'s [NonTextSectionLayout], &'s [DataSectionLayout]);

/// The `SUBTRACTOR` type of `obj`'s CPU when the link patches the
/// differences of its `__TEXT` sections other than `__text`: read once
/// per member, so a member whose sections are copied as they are costs
/// nothing more per section.
pub(crate) fn text_differences(obj: &MemberObj<'_>) -> Option<u8> {
    obj.cpu()
        .and_then(|c| IsaOps::of(c.isa()).macho_text_differences)
}

/// Patch `bytes`, the payload of `__TEXT` section `ord` of `obj`, for
/// every difference pair in its reloc table, `subtractor` the member
/// CPU's ([`text_differences`]); the arguments after `obj` are
/// [`crate::macho::read::member_apply::apply_member_relocs`]'s.
pub(crate) fn apply_member_section_relocs(
    bytes: &mut [u8],
    (ord, subtractor): (u8, u8),
    obj: &MemberObj<'_>,
    member_vaddr: u64,
    sym_table: &dyn SymLookup,
    (non_text_sections, data_non_text_sections): Sections<'_>,
) -> Result<(), MemberRelocApplyError> {
    let relocs = obj.section_relocs(ord)?;
    if relocs.is_empty() {
        return Ok(());
    }
    let w = &Walk {
        obj,
        symtab: obj.symtab()?,
        member_vaddr,
        sym_table,
        got_slots: &SymTable::new(),
        non_text_sections,
        data_non_text_sections,
    };
    let mut i = 0;
    while i < relocs.len() {
        let (b, a) = (&relocs[i], relocs.get(i + 1));
        let Some(a) = a.filter(|a| {
            b.r_type == subtractor && a.r_type == UNSIGNED && a.r_address == b.r_address
        }) else {
            return Err(MemberRelocApplyError::UnpairedDifference {
                r_type: b.r_type,
                r_address: b.r_address,
            });
        };
        patch_difference(bytes, b, a, w)?;
        i += 2;
    }
    Ok(())
}

/// Write `A - B + addend` over the field `a` and `b` share.
fn patch_difference(
    bytes: &mut [u8],
    b: &MemberRelocEntry,
    a: &MemberRelocEntry,
    w: &Walk<'_, '_>,
) -> Result<(), MemberRelocApplyError> {
    let unknown = |r: &MemberRelocEntry| MemberRelocApplyError::UnknownRelocType {
        r_type: r.r_type,
        r_address: r.r_address,
    };
    for r in [a, b] {
        if r.r_extern == 0 || r.r_pcrel != 0 || r.r_length != a.r_length {
            return Err(unknown(r));
        }
    }
    let len = match a.r_length {
        2 => 4,
        3 => 8,
        _ => return Err(unknown(a)),
    };
    let (at, size) = (a.r_address as usize, bytes.len());
    let field = bytes
        .get_mut(at..at + len)
        .ok_or(MemberRelocApplyError::PatchSiteOutOfRange {
            r_address: a.r_address,
            length_bytes: len as u32,
            text_size: size,
        })?;
    let addend = match len {
        4 => i64::from(i32::from_le_bytes(field[..4].try_into().unwrap())),
        _ => i64::from_le_bytes(field[..8].try_into().unwrap()),
    };
    let value = (w.named_target(a)? as i64)
        .wrapping_sub(w.named_target(b)? as i64)
        .wrapping_add(addend);
    if len == 4 {
        let v = i32::try_from(value).map_err(|_| MemberRelocApplyError::DifferenceOverflow {
            value,
            r_address: a.r_address,
        })?;
        field.copy_from_slice(&v.to_le_bytes());
    } else {
        field.copy_from_slice(&value.to_le_bytes());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use torajs_macho::{
        CPU_TYPE_X86_64, N_SECT, X86_64_RELOC_SUBTRACTOR as SUBTRACTOR,
        X86_64_RELOC_UNSIGNED as UNSIGNED,
    };

    use super::apply_member_section_relocs;
    use crate::macho::read::member_apply::MemberRelocApplyError;
    use crate::macho::read::test_obj::{Sect, archive, info, member_obj, object};
    use crate::macho::write::non_text_layout::NonTextSectionLayout;
    use crate::resolve::SymTable;

    const CONST_AT: u64 = 0x1_0001_0000;
    const CSTR_AT: u64 = 0x1_0002_0000;

    fn sect(name: &'static str, addr: u64, relocs: Vec<(u32, u32)>) -> Sect {
        Sect {
            seg: "__TEXT",
            name,
            addr,
            align: 0,
            flags: 0,
            bytes: vec![0; 16],
            relocs,
        }
    }

    fn placed(section_index: u8, member_addr: u64, final_vaddr: u64) -> NonTextSectionLayout {
        NonTextSectionLayout {
            section_index,
            sectname: [0; 16],
            segname: [0; 16],
            member_internal_offset: 0,
            size: 16,
            final_file_offset: 0,
            final_vaddr,
            member_addr,
            align: 0,
        }
    }

    /// `__TEXT,__const` (section 2) patched for `relocs`; the table
    /// `_tab` sits at its start, `_str` 4 bytes into `__cstring`.
    fn patched(relocs: Vec<(u32, u32)>) -> Result<Vec<u8>, MemberRelocApplyError> {
        let sects = [
            sect("__text", 0, Vec::new()),
            sect("__const", 0x10, relocs),
            sect("__cstring", 0x20, Vec::new()),
        ];
        let rows = [("_tab", N_SECT, 2, 0x10), ("_str", N_SECT, 3, 0x24)];
        let ar = archive(&object(CPU_TYPE_X86_64, &sects, &rows));
        let obj = member_obj(&ar);
        let mut bytes = obj.payload(2);
        let laid = [placed(2, 0x10, CONST_AT), placed(3, 0x20, CSTR_AT)];
        let syms = SymTable::new();
        let ord = (2, super::text_differences(&obj).unwrap());
        apply_member_section_relocs(&mut bytes, ord, &obj, 0x1_0000_4000, &syms, (&laid, &[]))?;
        Ok(bytes)
    }

    /// `.long _str - _tab`, its ends in two sections laid out apart,
    /// becomes their final distance; the assembler left only the addend.
    #[test]
    fn a_difference_becomes_the_final_distance() {
        let pair = vec![
            (0, info(0, false, 2, true, SUBTRACTOR)),
            (0, info(1, false, 2, true, UNSIGNED)),
        ];
        let b = patched(pair).unwrap();
        let v = i32::from_le_bytes(b[..4].try_into().unwrap());
        assert_eq!(i64::from(v), (CSTR_AT + 4) as i64 - CONST_AT as i64);
    }

    /// An absolute address in `__TEXT` could not be slid: refused.
    #[test]
    fn a_lone_unsigned_is_refused() {
        let err = patched(vec![(4, info(1, false, 3, true, UNSIGNED))]).unwrap_err();
        let want = MemberRelocApplyError::UnpairedDifference {
            r_type: UNSIGNED,
            r_address: 4,
        };
        assert_eq!(err, want);
    }
}
