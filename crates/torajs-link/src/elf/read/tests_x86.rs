use torajs_elf::{
    ET_EXEC, R_AARCH64_CALL26, R_X86_64_32, R_X86_64_64, R_X86_64_GOTPCREL, R_X86_64_GOTTPOFF,
    R_X86_64_NONE, R_X86_64_PC32, R_X86_64_PLT32, R_X86_64_TLSGD, R_X86_64_TPOFF32,
};

use super::member_obj::{ElfMachine, ElfMemberError, ElfMemberObj};
use super::tests::{member, object};
use crate::member_record::{MemberObject, RelocKind, RelocRecord, RelocTarget};

/// [`object`] with `e_machine` set to `EM_X86_64`.
fn x86_object(relocs: &[(u64, u32)]) -> Vec<u8> {
    let mut o = object(relocs);
    o[18..20].copy_from_slice(&62u16.to_le_bytes());
    o
}

#[test]
fn reads_the_five_x86_64_relocation_types() {
    let o = x86_object(&[
        (0, R_X86_64_PC32),
        (1, R_X86_64_NONE),
        (2, R_X86_64_PLT32),
        (3, R_X86_64_64),
        (4, R_X86_64_GOTPCREL),
        (5, R_X86_64_TPOFF32),
    ]);
    let obj = ElfMemberObj::parse(member(&o)).unwrap();
    assert_eq!(obj.machine, ElfMachine::X86_64);
    let rec = |site, kind| RelocRecord {
        site,
        target: RelocTarget::Symbol(3),
        kind,
        addend: 0,
    };
    assert_eq!(
        obj.reloc_records(1).unwrap(),
        [
            rec(0, RelocKind::Rel32),
            rec(2, RelocKind::Rel32),
            rec(3, RelocKind::Abs64),
            rec(4, RelocKind::GotPcRel32),
            rec(5, RelocKind::TpOff32),
        ]
    );
}

/// Types outside the five, AArch64 numbers among them, are refused by
/// name; the AArch64 TLS ranges say nothing about an x86-64 object.
#[test]
fn other_x86_64_types_are_refused_by_name() {
    for t in [
        R_X86_64_32,
        R_X86_64_TLSGD,
        R_X86_64_GOTTPOFF,
        R_AARCH64_CALL26,
        // R_AARCH64_TLSDESC_CALL
        569,
    ] {
        let o = x86_object(&[(4, t)]);
        let obj = ElfMemberObj::parse(member(&o)).unwrap();
        assert_eq!(obj.relocs().unwrap().len(), 1);
        assert_eq!(
            obj.reloc_records(1).unwrap_err(),
            ElfMemberError::UnsupportedReloc {
                member: "m.o".into(),
                section: 1,
                offset: 4,
                r_type: t
            }
        );
    }
}

#[test]
fn each_machine_is_recorded_and_an_executable_is_refused() {
    let o = object(&[]);
    assert_eq!(
        ElfMemberObj::parse(member(&o)).map(|m| m.machine),
        Ok(ElfMachine::Aarch64)
    );
    let mut o = x86_object(&[]);
    o[16..18].copy_from_slice(&ET_EXEC.to_le_bytes());
    assert_eq!(
        ElfMemberObj::parse(member(&o)).unwrap_err(),
        ElfMemberError::UnsupportedObject {
            kind: ET_EXEC,
            machine: 62
        }
    );
}
