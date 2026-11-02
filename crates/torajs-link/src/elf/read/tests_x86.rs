use torajs_elf::{
    ET_EXEC, R_AARCH64_CALL26, R_AARCH64_TLSDESC_CALL, R_X86_64_32, R_X86_64_64, R_X86_64_DTPOFF32,
    R_X86_64_GOTPC32_TLSDESC, R_X86_64_GOTPCREL, R_X86_64_GOTPCRELX, R_X86_64_GOTTPOFF,
    R_X86_64_NONE, R_X86_64_PC32, R_X86_64_PLT32, R_X86_64_REX_GOTPCRELX, R_X86_64_TLSDESC_CALL,
    R_X86_64_TLSGD, R_X86_64_TLSLD, R_X86_64_TPOFF32, TlsModel,
};

use super::member_obj::{ElfMachine, ElfMemberError, ElfMemberObj};
use super::tests::{member, object};
use crate::member_record::{GotRelax, MemberObject, RelocKind, RelocRecord, RelocTarget};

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

/// A `GOTPCRELX` relocation is read against the instruction its field
/// ends: `.text` sits at byte 64 of [`object`], its one relocation row
/// at 72 with the addend at 88.
#[test]
fn a_gotpcrelx_kind_follows_its_instruction() {
    let read = |t, insn: &[u8], addend: i64| {
        let mut o = x86_object(&[(4, t)]);
        o[68 - insn.len()..68].copy_from_slice(insn);
        o[88..96].copy_from_slice(&addend.to_le_bytes());
        let obj = ElfMemberObj::parse(member(&o)).unwrap();
        obj.reloc_records(1).unwrap()[0]
    };
    let mov = [0x48, 0x8b, 0x05];
    let rec = |kind, addend| RelocRecord {
        site: 4,
        target: RelocTarget::Symbol(3),
        kind,
        addend,
    };
    assert_eq!(
        read(R_X86_64_REX_GOTPCRELX, &mov, -4),
        rec(RelocKind::GotPcRelX(GotRelax::MovToLea), -4)
    );
    assert_eq!(
        read(R_X86_64_GOTPCRELX, &[0xff, 0x15], -4),
        rec(RelocKind::GotPcRelX(GotRelax::Call), -4)
    );
    // the same load with another addend reads its slot
    assert_eq!(
        read(R_X86_64_REX_GOTPCRELX, &mov, 0),
        rec(RelocKind::GotPcRel32, 0)
    );
    // GOTPCREL never relaxes
    assert_eq!(
        read(R_X86_64_GOTPCREL, &mov, -4),
        rec(RelocKind::GotPcRel32, -4)
    );
}

/// Types outside the five, AArch64 numbers among them, are refused by
/// number; the AArch64 TLS ranges say nothing about an x86-64 object.
#[test]
fn other_x86_64_types_are_refused_by_number() {
    for t in [R_X86_64_32, R_AARCH64_CALL26, R_AARCH64_TLSDESC_CALL] {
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

/// A thread-local reached through any model but local exec is refused
/// as TLS, with its model, wherever its relocation sits.
#[test]
fn x86_64_tls_outside_local_exec_is_refused_with_its_model() {
    for (t, model) in [
        (R_X86_64_TLSGD, TlsModel::GeneralDynamic),
        (R_X86_64_TLSLD, TlsModel::LocalDynamic),
        (R_X86_64_DTPOFF32, TlsModel::LocalDynamic),
        (R_X86_64_GOTTPOFF, TlsModel::InitialExec),
        (R_X86_64_GOTPC32_TLSDESC, TlsModel::Descriptor),
        (R_X86_64_TLSDESC_CALL, TlsModel::Descriptor),
    ] {
        let o = x86_object(&[(4, t)]);
        let obj = ElfMemberObj::parse(member(&o)).unwrap();
        let want = ElfMemberError::UnsupportedTls {
            member: "m.o".into(),
            section: 1,
            offset: 4,
            r_type: t,
            model,
        };
        assert_eq!(obj.relocs().unwrap_err(), want);
        assert_eq!(obj.reloc_records(1).unwrap_err(), want);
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
