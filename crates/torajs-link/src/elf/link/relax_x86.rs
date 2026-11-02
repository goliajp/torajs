//! Rewriting an x86-64 instruction that reads its symbol's address
//! from a GOT slot into one that takes the address itself (System V
//! x86-64 psABI §B.2), as lld does in a static non-PIC link. The
//! reader picked the form from the instruction bytes
//! ([`GotRelax`]); this writes it. No GOT slot is laid out for such a
//! site, so a value its new field cannot hold is an error.

use super::ElfLinkError;
use super::patch::checked;
use crate::member_record::{GotRelax, RelocKind};

/// Rewrite the instruction whose 4-byte field starts at `site` of
/// `bytes`, the field at address `p`, to reach `v`, `S + A`.
pub(super) fn rewrite(
    bytes: &mut [u8],
    site: u32,
    form: GotRelax,
    p: u64,
    v: u64,
) -> Result<(), ElfLinkError> {
    let size = bytes.len();
    let kind = RelocKind::GotPcRelX(form);
    // the prefix and opcode bytes the rewrite touches, then the field
    let before = match form {
        GotRelax::Test | GotRelax::BinOp => 3,
        GotRelax::MovToLea | GotRelax::Call | GotRelax::Jmp => 2,
    };
    let at = site as usize;
    let insn = at
        .checked_sub(before)
        .and_then(|from| bytes.get_mut(from..at + 4))
        .ok_or(ElfLinkError::SiteOutOfRange { site, size })?;
    let (head, field) = insn.split_at_mut(before);
    let rel = (v as i64).wrapping_sub(p as i64);
    let rel32 = |d: i64| checked(d, i32::MIN.into(), 1 << 31, kind, p).map(|x| x as i32);
    match form {
        GotRelax::MovToLea => {
            field.copy_from_slice(&rel32(rel)?.to_le_bytes());
            head[0] = 0x8d;
        }
        GotRelax::Call => {
            field.copy_from_slice(&rel32(rel)?.to_le_bytes());
            // the addr32 prefix keeps the instruction six bytes long
            head.copy_from_slice(&[0x67, 0xe8]);
        }
        GotRelax::Jmp => {
            // `e9` and its rel32 start a byte earlier; a `nop` fills the
            // sixth byte, which the jump never reaches
            let d = rel32(rel + 1)?.to_le_bytes();
            head.copy_from_slice(&[0xe9, d[0]]);
            field.copy_from_slice(&[d[1], d[2], d[3], 0x90]);
        }
        GotRelax::Test | GotRelax::BinOp => {
            let [rex, op, modrm] = [head[0], head[1], head[2]];
            // the field read 4 bytes past itself; the immediate is `S`
            let s = v.wrapping_add(4) as i64;
            // REX.W sign-extends the immediate to 64 bits
            let imm = if rex & 0x08 != 0 {
                checked(s, i32::MIN.into(), 1 << 31, kind, p)?
            } else {
                checked(s, 0, 1 << 32, kind, p)?
            };
            // the register moves from ModRM.reg to ModRM.rm, REX.R to REX.B
            let reg = (modrm & 0x38) >> 3;
            let (op, ext) = match form {
                GotRelax::Test => (0xf7, 0),
                _ => (0x81, op & 0x38),
            };
            head.copy_from_slice(&[rex & !0x05 | (rex & 0x04) >> 2, op, 0xc0 | ext | reg]);
            field.copy_from_slice(&(imm as u32).to_le_bytes());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: u64 = 0x40_1000;

    /// `insn` with its zero field rewritten for `S` at `s` (`A = -4`).
    fn relaxed(form: GotRelax, insn: &[u8], s: u64) -> Result<Vec<u8>, ElfLinkError> {
        let mut b = insn.to_vec();
        b.extend_from_slice(&[0; 4]);
        let site = insn.len() as u32;
        rewrite(&mut b, site, form, P, s.wrapping_sub(4))?;
        Ok(b)
    }

    /// GNU objdump 2.44 disassembles each expected byte string to the
    /// rewritten instruction named above it; the field sits at `P`.
    #[test]
    fn each_form_writes_what_an_assembler_would() {
        let s = 0x40_3000u64;
        let rel = |end: u64| ((s as i64 - end as i64) as i32).to_le_bytes();
        let cat = |a: &[u8], b: &[u8]| [a, b].concat();
        // mov 0(%rip), %rax -> lea s(%rip), %rax
        assert_eq!(
            relaxed(GotRelax::MovToLea, &[0x48, 0x8b, 0x05], s).unwrap(),
            cat(&[0x48, 0x8d, 0x05], &rel(P + 4))
        );
        // mov 0(%rip), %r9d -> lea s(%rip), %r9d
        assert_eq!(
            relaxed(GotRelax::MovToLea, &[0x44, 0x8b, 0x0d], s).unwrap(),
            cat(&[0x44, 0x8d, 0x0d], &rel(P + 4))
        );
        // call *0(%rip) -> addr32 call s
        assert_eq!(
            relaxed(GotRelax::Call, &[0xff, 0x15], s).unwrap(),
            cat(&[0x67, 0xe8], &rel(P + 4))
        );
        // jmp *0(%rip) -> jmp s; nop, the jump ending a byte early
        let j = rel(P + 3);
        assert_eq!(
            relaxed(GotRelax::Jmp, &[0xff, 0x25], s).unwrap(),
            [0xe9, j[0], j[1], j[2], j[3], 0x90]
        );
        let imm = (s as u32).to_le_bytes();
        // test %rax, 0(%rip) -> test $s, %rax
        assert_eq!(
            relaxed(GotRelax::Test, &[0x48, 0x85, 0x05], s).unwrap(),
            cat(&[0x48, 0xf7, 0xc0], &imm)
        );
        // cmp 0(%rip), %rdi -> cmp $s, %rdi
        assert_eq!(
            relaxed(GotRelax::BinOp, &[0x48, 0x3b, 0x3d], s).unwrap(),
            cat(&[0x48, 0x81, 0xff], &imm)
        );
        // add 0(%rip), %r9 -> add $s, %r9: REX.R becomes REX.B
        assert_eq!(
            relaxed(GotRelax::BinOp, &[0x4c, 0x03, 0x0d], s).unwrap(),
            cat(&[0x49, 0x81, 0xc1], &imm)
        );
        // xor 0(%rip), %r14d -> xor $s, %r14d
        assert_eq!(
            relaxed(GotRelax::BinOp, &[0x44, 0x33, 0x35], s).unwrap(),
            cat(&[0x41, 0x81, 0xf6], &imm)
        );
        // test %r10, 0(%rip) -> test $s, %r10
        assert_eq!(
            relaxed(GotRelax::Test, &[0x4c, 0x85, 0x15], s).unwrap(),
            cat(&[0x49, 0xf7, 0xc2], &imm)
        );
        // a REX.B the rip-relative form ignored does not pick the register
        assert_eq!(
            relaxed(GotRelax::BinOp, &[0x49, 0x3b, 0x3d], s).unwrap(),
            cat(&[0x48, 0x81, 0xff], &imm)
        );
    }

    /// Through [`super::super::patch::apply`]: the target is `S` itself,
    /// never a slot, and the addend joins it.
    #[test]
    fn apply_rewrites_with_the_symbol_and_the_addend() {
        use crate::member_record::{RelocRecord, RelocTarget};
        let mut b = vec![0x48, 0x8b, 0x05, 0, 0, 0, 0];
        let r = RelocRecord {
            site: 3,
            target: RelocTarget::Symbol(1),
            kind: RelocKind::GotPcRelX(GotRelax::MovToLea),
            addend: -4,
        };
        assert_eq!(super::super::patch::got_slot_addend(r.kind, -4), None);
        let mut resolve = |_: &RelocRecord| {
            Ok(super::super::patch::Target {
                addr: 0x40_3000,
                tls: false,
            })
        };
        super::super::patch::apply(&mut b, P - 3, &[r], None, &mut resolve).unwrap();
        let rel = (0x40_3000i64 - (P as i64 + 4)) as i32;
        assert_eq!(b, [&[0x48, 0x8d, 0x05][..], &rel.to_le_bytes()].concat());
    }

    #[test]
    fn a_target_out_of_reach_is_refused() {
        let over =
            |r: Result<Vec<u8>, ElfLinkError>| matches!(r, Err(ElfLinkError::RelocOverflow { .. }));
        // rel32: the field's end plus 2^31 - 1 reaches, one more does not
        let far = P + 4 + (1 << 31);
        assert!(relaxed(GotRelax::MovToLea, &[0x48, 0x8b, 0x05], far - 1).is_ok());
        assert!(over(relaxed(GotRelax::MovToLea, &[0x48, 0x8b, 0x05], far)));
        assert!(over(relaxed(GotRelax::Call, &[0xff, 0x15], far)));
        // jmp counts from a byte earlier
        assert!(relaxed(GotRelax::Jmp, &[0xff, 0x25], far - 2).is_ok());
        assert!(over(relaxed(GotRelax::Jmp, &[0xff, 0x25], far - 1)));
        // a sign-extended imm32 stops below 2 GiB, a 32-bit one at 4 GiB
        let rex_w = [0x48, 0x3b, 0x05];
        assert!(relaxed(GotRelax::BinOp, &rex_w, (1 << 31) - 1).is_ok());
        assert!(over(relaxed(GotRelax::BinOp, &rex_w, 1 << 31)));
        let rex_r = [0x44, 0x3b, 0x05];
        assert!(relaxed(GotRelax::BinOp, &rex_r, (1 << 32) - 1).is_ok());
        assert!(over(relaxed(GotRelax::BinOp, &rex_r, 1 << 32)));
    }

    #[test]
    fn a_site_without_its_instruction_bytes_is_refused() {
        let mut b = vec![0u8; 6];
        for (form, site) in [(GotRelax::Call, 1), (GotRelax::Test, 2), (GotRelax::Jmp, 3)] {
            assert!(matches!(
                rewrite(&mut b, site, form, P, 0),
                Err(ElfLinkError::SiteOutOfRange { .. })
            ));
        }
    }
}
