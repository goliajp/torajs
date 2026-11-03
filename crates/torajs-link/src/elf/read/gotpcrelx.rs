//! Which `R_X86_64_GOTPCRELX` / `R_X86_64_REX_GOTPCRELX` sites the link
//! rewrites to reach their symbol without its GOT slot (System V x86-64
//! psABI §B.2). The executable is static and not position independent:
//! every symbol is defined in it, its address fixed at link time and
//! below 2 GiB, so each form below holds. The choice is lld's for a
//! static non-PIC link; a site matching none of them reads its slot,
//! as an `R_X86_64_GOTPCREL` does.

use crate::member_record::{GotRelax, RelocKind};

/// The kind of a `GOTPCRELX` (`rex` false) or `REX_GOTPCRELX` (`rex`
/// true) relocation of `addend` whose field starts at `site` of `code`.
pub(crate) fn gotpcrelx_kind(rex: bool, addend: i64, code: &[u8], site: usize) -> RelocKind {
    relax_form(rex, addend, code, site).map_or(RelocKind::GotPcRel32, RelocKind::GotPcRelX)
}

fn relax_form(rex: bool, addend: i64, code: &[u8], site: usize) -> Option<GotRelax> {
    // with any other addend the field is not the instruction's last
    // four bytes, or the load does not read the whole slot
    if addend != -4 {
        return None;
    }
    let op = *code.get(site.checked_sub(2)?)?;
    let modrm = *code.get(site - 1)?;
    let rip_relative = modrm & 0xc7 == 0x05;
    match (op, modrm) {
        (0x8b, _) if rip_relative => return Some(GotRelax::MovToLea),
        (0xff, 0x15) => return Some(GotRelax::Call),
        (0xff, 0x25) => return Some(GotRelax::Jmp),
        _ => {}
    }
    // test and the binops move their register operand into the r/m
    // field, which only a REX prefix's B bit extends
    let prefix = *code.get(site.checked_sub(3)?)?;
    if !rex || prefix & 0xf0 != 0x40 || !rip_relative {
        return None;
    }
    match op {
        0x85 => Some(GotRelax::Test),
        // 03 0b 13 1b 23 2b 33 3b: add or adc sbb and sub xor cmp,
        // `r, r/m` with a full-width operand
        _ if op & 0xc7 == 0x03 => Some(GotRelax::BinOp),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `bytes` followed by a zero field, its site.
    fn insn(bytes: &[u8]) -> (Vec<u8>, usize) {
        let mut v = bytes.to_vec();
        v.extend_from_slice(&[0; 4]);
        (v, bytes.len())
    }

    fn kind(rex: bool, bytes: &[u8]) -> RelocKind {
        let (code, site) = insn(bytes);
        gotpcrelx_kind(rex, -4, &code, site)
    }

    #[test]
    fn each_form_is_told_by_its_instruction() {
        let x = RelocKind::GotPcRelX;
        // mov rax / mov r9d / mov eax
        assert_eq!(kind(true, &[0x48, 0x8b, 0x05]), x(GotRelax::MovToLea));
        assert_eq!(kind(true, &[0x44, 0x8b, 0x0d]), x(GotRelax::MovToLea));
        assert_eq!(kind(false, &[0x8b, 0x05]), x(GotRelax::MovToLea));
        assert_eq!(kind(false, &[0xff, 0x15]), x(GotRelax::Call));
        assert_eq!(kind(false, &[0xff, 0x25]), x(GotRelax::Jmp));
        // test rax / cmp rdi / add r9 / xor rax
        assert_eq!(kind(true, &[0x48, 0x85, 0x05]), x(GotRelax::Test));
        assert_eq!(kind(true, &[0x48, 0x3b, 0x3d]), x(GotRelax::BinOp));
        assert_eq!(kind(true, &[0x4c, 0x03, 0x0d]), x(GotRelax::BinOp));
        assert_eq!(kind(true, &[0x48, 0x33, 0x05]), x(GotRelax::BinOp));
    }

    /// What lld leaves reading the slot is read through it here too.
    #[test]
    fn other_sites_read_their_slot() {
        let slot = RelocKind::GotPcRel32;
        // test / binop without REX_GOTPCRELX or without a REX prefix
        assert_eq!(kind(false, &[0x48, 0x85, 0x05]), slot);
        assert_eq!(kind(false, &[0x48, 0x3b, 0x05]), slot);
        assert_eq!(kind(true, &[0x66, 0x3b, 0x05]), slot);
        // not an opcode the psABI lists: cmove, and 81 /7 itself
        assert_eq!(kind(true, &[0x48, 0x0f, 0x44, 0x05]), slot);
        assert_eq!(kind(true, &[0x48, 0x81, 0x3d]), slot);
        // ff /2 and /4 through anything but rip; mov whose ModRM is
        // not rip-relative
        assert_eq!(kind(false, &[0xff, 0x14]), slot);
        assert_eq!(kind(false, &[0xff, 0x35]), slot);
        assert_eq!(kind(true, &[0x48, 0x8b, 0x04]), slot);
        // an addend other than -4: the field is not the last four
        // bytes, or the load reads part of the slot
        let (code, site) = insn(&[0x48, 0x8b, 0x05]);
        assert_eq!(gotpcrelx_kind(true, 0, &code, site), slot);
        assert_eq!(gotpcrelx_kind(true, -8, &code, site), slot);
    }

    #[test]
    fn a_field_at_the_section_start_reads_its_slot() {
        let code = [0u8; 8];
        for site in 0..2 {
            assert_eq!(
                gotpcrelx_kind(false, -4, &code, site),
                RelocKind::GotPcRel32
            );
        }
        // two bytes are a call, but a REX form needs three
        let (code, site) = insn(&[0x85, 0x05]);
        assert_eq!(gotpcrelx_kind(true, -4, &code, site), RelocKind::GotPcRel32);
        // a site past the section's end reads no instruction bytes
        let code = [0xffu8, 0x15];
        assert_eq!(gotpcrelx_kind(false, -4, &code, 3), RelocKind::GotPcRel32);
    }
}
