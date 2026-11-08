//! What x86-64's member `__text` reloc types mean at their sites.
//!
//! Every one the runtime archives carry is a pc-relative 4-byte field
//! that holds its addend, read by the processor from the end of the
//! instruction: the field becomes `S + A - (P + 4)`, the bias of a
//! `SIGNED_1/2/4` (an immediate after the field) cancelling between
//! the addend the assembler stored and the instruction's end. A
//! section-keyed site's field instead holds the distance from that end
//! to its target in the member's own addresses, which the link keeps by
//! moving the target through its section's slide. A `GOT_LOAD` or
//! `TLV` load becomes a `leaq` of its symbol (the descriptor, for a
//! `TLV`), as ld64 relaxes them: everything is in the one image. A
//! `GOT` site reads a slot the link laid out for it.

use torajs_macho::{
    X86_64_RELOC_BRANCH, X86_64_RELOC_GOT, X86_64_RELOC_GOT_LOAD, X86_64_RELOC_SIGNED,
    X86_64_RELOC_SIGNED_1, X86_64_RELOC_SIGNED_2, X86_64_RELOC_SIGNED_4, X86_64_RELOC_SUBTRACTOR,
    X86_64_RELOC_TLV,
};

use crate::isa_x86_64::rel32;
use crate::macho::read::dead_strip_rewrite_relocs::CutIsa;
use crate::macho::read::member_apply::{MemberIsa, MemberRelocApplyError, Walk};
use crate::macho::read::member_reloc::MemberRelocEntry;

/// `movq` and `leaq` with a memory operand: the opcode byte before the
/// ModRM byte that precedes the field.
const MOV: u8 = 0x8b;
const LEA: u8 = 0x8d;

/// x86-64's member relocs.
pub(crate) struct X86_64Member;

/// A pc-relative 4-byte field.
fn pcrel32(r: &MemberRelocEntry) -> bool {
    r.r_pcrel == 1 && r.r_length == 2
}

fn unknown(r: &MemberRelocEntry) -> MemberRelocApplyError {
    MemberRelocApplyError::UnknownRelocType {
        r_type: r.r_type,
        r_address: r.r_address,
    }
}

/// Write the field at `off` to reach `target`, `place` the
/// instruction's end as a `SIGNED` (unbiased) site would have it.
fn write_rel32(
    bytes: &mut [u8],
    off: usize,
    site_vaddr: u64,
    target_vaddr: u64,
) -> Result<(), MemberRelocApplyError> {
    let field: [u8; 4] = bytes[off..off + 4].try_into().unwrap();
    let value = rel32(field, site_vaddr + 4, target_vaddr).map_err(|displacement| {
        MemberRelocApplyError::BranchDisplacementOverflow {
            site_vaddr,
            target_vaddr,
            displacement,
        }
    })?;
    bytes[off..off + 4].copy_from_slice(&value);
    Ok(())
}

impl MemberIsa for X86_64Member {
    fn addend_of(_: &MemberRelocEntry) -> Option<i64> {
        None
    }

    fn site_len(r: &MemberRelocEntry) -> u32 {
        1 << r.r_length
    }

    /// `slide + site + 4` in member addresses: with the field's own
    /// value (the distance from the unbiased end to the target) added
    /// and the final end taken off, the target lands at its final
    /// address. The bias of a `SIGNED_N` is in both the field and the
    /// end, so it cancels here too.
    fn section_target(
        r: &MemberRelocEntry,
        w: &Walk<'_, '_>,
    ) -> Result<u64, MemberRelocApplyError> {
        let signed = matches!(
            r.r_type,
            X86_64_RELOC_SIGNED
                | X86_64_RELOC_SIGNED_1
                | X86_64_RELOC_SIGNED_2
                | X86_64_RELOC_SIGNED_4
                | X86_64_RELOC_BRANCH
        );
        if !signed || !pcrel32(r) {
            return Err(unknown(r));
        }
        let section_index = u8::try_from(r.r_symbolnum).map_err(|_| {
            MemberRelocApplyError::InvalidSectionIndex {
                r_symbolnum: r.r_symbolnum,
                nsects: w.obj.sections().len(),
            }
        })?;
        let slide = w
            .section_slide(section_index)
            .ok_or(MemberRelocApplyError::SectionNotInMember { section_index })?;
        let text_addr = w.obj.text_section().map_or(0, |t| t.member_addr);
        Ok(slide.wrapping_add(text_addr + u64::from(r.r_address) + 4))
    }

    fn patch_site(
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        off: usize,
        site_vaddr: u64,
        target_vaddr: u64,
    ) -> Result<(), MemberRelocApplyError> {
        match r.r_type {
            X86_64_RELOC_BRANCH
            | X86_64_RELOC_SIGNED
            | X86_64_RELOC_SIGNED_1
            | X86_64_RELOC_SIGNED_2
            | X86_64_RELOC_SIGNED_4
                if pcrel32(r) =>
            {
                write_rel32(bytes, off, site_vaddr, target_vaddr)
            }
            X86_64_RELOC_GOT_LOAD | X86_64_RELOC_TLV if pcrel32(r) && r.r_extern == 1 => {
                let addend = i32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
                let opcode = off.checked_sub(2).map(|o| bytes[o]);
                if opcode != Some(MOV) || addend != 0 {
                    return Err(MemberRelocApplyError::RelaxNotMov {
                        opcode: opcode.unwrap_or(0),
                        addend,
                        r_address: r.r_address,
                    });
                }
                bytes[off - 2] = LEA;
                write_rel32(bytes, off, site_vaddr, target_vaddr)
            }
            X86_64_RELOC_GOT if pcrel32(r) && r.r_extern == 1 => {
                Err(MemberRelocApplyError::NoGotSlot {
                    r_type: r.r_type,
                    r_address: r.r_address,
                })
            }
            _ => Err(unknown(r)),
        }
    }

    /// A `GOT` or `GOT_LOAD` site keeps reading memory, now the slot;
    /// any other site reaches the name itself.
    fn patch_got_slot(
        bytes: &mut [u8],
        r: &MemberRelocEntry,
        _: i64,
        _: &str,
        site_vaddr: u64,
        slot_vaddr: u64,
    ) -> Result<bool, MemberRelocApplyError> {
        match r.r_type {
            X86_64_RELOC_GOT_LOAD | X86_64_RELOC_GOT if pcrel32(r) => {
                write_rel32(bytes, r.r_address as usize, site_vaddr, slot_vaddr)?;
                Ok(true)
            }
            _ => Ok(false),
        }
    }
}

impl CutIsa for X86_64Member {
    const SUBTRACTOR: u8 = X86_64_RELOC_SUBTRACTOR;

    /// A rip-relative operand or branch; a `SIGNED_N` has an N-byte
    /// immediate after its field.
    fn pcrel_bias(r_type: u8) -> Option<u64> {
        match r_type {
            X86_64_RELOC_SIGNED | X86_64_RELOC_BRANCH => Some(0),
            X86_64_RELOC_SIGNED_1 => Some(1),
            X86_64_RELOC_SIGNED_2 => Some(2),
            X86_64_RELOC_SIGNED_4 => Some(4),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use torajs_macho::{
        CPU_TYPE_X86_64, N_EXT, N_UNDF, S_ATTR_PURE_INSTRUCTIONS, S_CSTRING_LITERALS,
        X86_64_RELOC_BRANCH as BRANCH, X86_64_RELOC_GOT as GOT, X86_64_RELOC_GOT_LOAD as GOT_LOAD,
        X86_64_RELOC_SIGNED as SIGNED, X86_64_RELOC_SIGNED_1 as SIGNED_1, X86_64_RELOC_TLV as TLV,
    };

    use crate::macho::read::member_apply::{MemberRelocApplyError, apply_member_relocs_with_got};
    use crate::macho::read::test_obj::{Sect, archive, info, member_obj, object};
    use crate::macho::write::non_text_layout::NonTextSectionLayout;
    use crate::resolve::SymTable;

    const TEXT_AT: u64 = 0x1_0000_4000;
    const CSTR_AT: u64 = 0x1_0001_0000;
    const EXT: u64 = 0x1_0000_8000;
    const DESC: u64 = 0x1_0002_0000;
    const SLOT: u64 = 0x1_0003_0000;

    /// `(field offset, instruction end)`: each instruction ends 4 bytes
    /// past its field, or 5 with a byte immediate after it.
    const CALL: (usize, usize) = (1, 5);
    const LEA_EXT8: (usize, usize) = (8, 12);
    const MOVB_EXT: (usize, usize) = (14, 19);
    const LEA_STR: (usize, usize) = (22, 26);
    const CMPB_STR8: (usize, usize) = (28, 33);
    const MOV_GOT: (usize, usize) = (36, 40);
    const MOV_TLV: (usize, usize) = (43, 47);
    const CMP_GOT: (usize, usize) = (50, 54);

    /// `__text` at member address 0, `__cstring` at 0x40, every reloc
    /// kind an x86-64 runtime member's `__text` carries, with the
    /// fields an assembler leaves.
    fn member(opcode_before_got_load: u8) -> Vec<u8> {
        let field = |b: &mut Vec<u8>, at: usize, v: i32| {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        };
        let mut text = vec![0u8; 54];
        // call _ext
        text[0] = 0xe8;
        // leaq _ext+8(%rip), %rax
        text[5..8].copy_from_slice(&[0x48, 0x8d, 0x05]);
        field(&mut text, LEA_EXT8.0, 8);
        // movb $7, _ext(%rip)
        text[12..14].copy_from_slice(&[0xc6, 0x05]);
        field(&mut text, MOVB_EXT.0, -1);
        text[18] = 7;
        // leaq str+4(%rip), %rax
        text[19..22].copy_from_slice(&[0x48, 0x8d, 0x05]);
        field(&mut text, LEA_STR.0, 0x44 - LEA_STR.1 as i32);
        // cmpb $0, str+8(%rip)
        text[26..28].copy_from_slice(&[0x80, 0x3d]);
        field(&mut text, CMPB_STR8.0, 0x48 - CMPB_STR8.1 as i32);
        // movq _ext@GOTPCREL(%rip), %rax
        text[33..36].copy_from_slice(&[0x48, opcode_before_got_load, 0x05]);
        // movq _tlv@TLVP(%rip), %rdi
        text[40..43].copy_from_slice(&[0x48, 0x8b, 0x3d]);
        // cmpq _g@GOTPCREL(%rip), %rax
        text[47..50].copy_from_slice(&[0x48, 0x3b, 0x05]);
        let ext = |at: (usize, usize), sym: u32, t: u8| (at.0 as u32, info(sym, true, 2, true, t));
        let local = |at: (usize, usize), t: u8| (at.0 as u32, info(2, true, 2, false, t));
        let sects = [
            Sect {
                seg: "__TEXT",
                name: "__text",
                addr: 0,
                align: 4,
                flags: S_ATTR_PURE_INSTRUCTIONS,
                bytes: text,
                relocs: vec![
                    ext(CALL, 0, BRANCH),
                    ext(LEA_EXT8, 0, SIGNED),
                    ext(MOVB_EXT, 0, SIGNED_1),
                    local(LEA_STR, SIGNED),
                    local(CMPB_STR8, SIGNED_1),
                    ext(MOV_GOT, 0, GOT_LOAD),
                    ext(MOV_TLV, 1, TLV),
                    ext(CMP_GOT, 2, GOT),
                ],
            },
            Sect {
                seg: "__TEXT",
                name: "__cstring",
                addr: 0x40,
                align: 0,
                flags: S_CSTRING_LITERALS,
                bytes: b"abcdefghijklmno\0".to_vec(),
                relocs: Vec::new(),
            },
        ];
        let undef = N_UNDF | N_EXT;
        let rows = [
            ("_ext", undef, 0, 0),
            ("_tlv", undef, 0, 0),
            ("_g", undef, 0, 0),
        ];
        object(CPU_TYPE_X86_64, &sects, &rows)
    }

    fn cstring() -> NonTextSectionLayout {
        NonTextSectionLayout {
            section_index: 2,
            sectname: [0; 16],
            segname: [0; 16],
            member_internal_offset: 0,
            size: 16,
            final_file_offset: 0,
            final_vaddr: CSTR_AT,
            member_addr: 0x40,
            align: 0,
        }
    }

    fn patched(
        opcode_before_got_load: u8,
        got: &SymTable,
    ) -> Result<Vec<u8>, MemberRelocApplyError> {
        let ar = archive(&member(opcode_before_got_load));
        let obj = member_obj(&ar);
        let mut bytes = obj.payload(obj.text_section().unwrap().section_index);
        let syms: SymTable = [("_ext", EXT), ("_tlv", DESC), ("_g", 0x1_0000_9000)]
            .map(|(n, v)| (n.to_string(), v))
            .into();
        apply_member_relocs_with_got(&mut bytes, &obj, TEXT_AT, &syms, got, &[cstring()], &[])?;
        Ok(bytes)
    }

    fn rel(bytes: &[u8], at: (usize, usize)) -> i64 {
        i64::from(i32::from_le_bytes(
            bytes[at.0..at.0 + 4].try_into().unwrap(),
        ))
    }

    fn to(target: u64, at: (usize, usize)) -> i64 {
        target as i64 - (TEXT_AT + at.1 as u64) as i64
    }

    /// Each field becomes the distance from its instruction's end to its
    /// target, a `movq` of a GOT_LOAD or TLV a `leaq`, a `GOT` site the
    /// distance to the slot laid out for its symbol.
    #[test]
    fn every_x86_64_text_reloc_reaches_its_target() {
        let got: SymTable = [("_g".to_string(), SLOT)].into();
        let b = patched(0x8b, &got).unwrap();
        assert_eq!(rel(&b, CALL), to(EXT, CALL));
        assert_eq!(rel(&b, LEA_EXT8), to(EXT + 8, LEA_EXT8));
        assert_eq!(rel(&b, MOVB_EXT), to(EXT, MOVB_EXT));
        assert_eq!(rel(&b, LEA_STR), to(CSTR_AT + 4, LEA_STR));
        assert_eq!(rel(&b, CMPB_STR8), to(CSTR_AT + 8, CMPB_STR8));
        assert_eq!((b[34], rel(&b, MOV_GOT)), (0x8d, to(EXT, MOV_GOT)));
        assert_eq!((b[41], rel(&b, MOV_TLV)), (0x8d, to(DESC, MOV_TLV)));
        assert_eq!((b[48], rel(&b, CMP_GOT)), (0x3b, to(SLOT, CMP_GOT)));
        // the immediate after a SIGNED_1 field is left alone
        assert_eq!(b[18], 7);
    }

    /// A `GOT` site with no slot, or a `GOT_LOAD` on something other
    /// than a `movq`, is refused rather than patched into another
    /// instruction.
    #[test]
    fn a_site_the_link_cannot_rewrite_is_refused() {
        let got: SymTable = [("_g".to_string(), SLOT)].into();
        let r_address = CMP_GOT.0 as u32;
        let err = patched(0x8b, &SymTable::new()).unwrap_err();
        assert_eq!(
            err,
            MemberRelocApplyError::NoGotSlot {
                r_type: GOT,
                r_address
            }
        );
        let r_address = MOV_GOT.0 as u32;
        let err = patched(0x03, &got).unwrap_err();
        let want = MemberRelocApplyError::RelaxNotMov {
            opcode: 0x03,
            addend: 0,
            r_address,
        };
        assert_eq!(err, want);
    }

    /// With a slot laid out for the symbol a `GOT_LOAD` reads, the
    /// `movq` stays and reads it; every other site of that symbol
    /// reaches the symbol.
    #[test]
    fn a_got_load_of_a_slotted_symbol_reads_its_slot() {
        let got: SymTable = [("_g".to_string(), SLOT), ("_ext".to_string(), SLOT + 8)].into();
        let b = patched(0x8b, &got).unwrap();
        assert_eq!((b[34], rel(&b, MOV_GOT)), (0x8b, to(SLOT + 8, MOV_GOT)));
        assert_eq!(rel(&b, CALL), to(EXT, CALL));
    }
}
