//! Applying a section's relocations to its bytes once every address
//! is known: the AArch64 static relocations the runtime archives use,
//! each computed as AAELF64 §5.7 writes it. A value outside the range
//! the table gives its type is an error, never a truncated field; only
//! the `_NC` types take the low bits as they are.

use super::ElfLinkError;
use super::layout::TlsInfo;
use crate::isa_arm64::{patch_branch26, patch_page21, patch_pageoff12};
use crate::member_record::{RelocKind, RelocRecord};

/// What a relocation resolves to.
#[derive(Debug, Clone, Copy)]
pub struct Target {
    /// `S`; for a GOT relocation the slot's address, the addend
    /// already folded into the slot.
    pub addr: u64,
    /// Lives in the thread-local block.
    pub tls: bool,
}

fn page(a: u64) -> i64 {
    (a & !0xfff) as i64
}

/// Bits 21:10, `imm12` of an `ADD (immediate)`.
fn set_imm12(insn: u32, imm: u64) -> u32 {
    (insn & !0x003F_FC00) | (((imm & 0xfff) as u32) << 10)
}

/// Patch `bytes`, which sit at `base`, with `relocs`; `resolve` gives
/// each one's target.
pub fn apply(
    bytes: &mut [u8],
    base: u64,
    relocs: &[RelocRecord],
    tls: Option<&TlsInfo>,
    resolve: &mut dyn FnMut(&RelocRecord) -> Result<Target, ElfLinkError>,
) -> Result<(), ElfLinkError> {
    for r in relocs {
        let site = r.site as usize;
        let width = match r.kind {
            RelocKind::Abs64 | RelocKind::Prel64 => 8,
            _ => 4,
        };
        let size = bytes.len();
        let slot = bytes
            .get_mut(site..site + width)
            .ok_or(ElfLinkError::SiteOutOfRange { site: r.site, size })?;
        let p = base + r.site as u64;
        let t = resolve(r)?;
        let v = match r.kind {
            RelocKind::GotPageHi21 | RelocKind::GotPageLo12 => t.addr,
            _ => t.addr.wrapping_add(r.addend as u64),
        };
        if width == 8 {
            let out = match r.kind {
                RelocKind::Abs64 => v,
                _ => v.wrapping_sub(p),
            };
            slot.copy_from_slice(&out.to_le_bytes());
            continue;
        }
        let insn = u32::from_le_bytes([slot[0], slot[1], slot[2], slot[3]]);
        let out = patch_word(insn, r.kind, p, v, t.tls.then_some(tls).flatten())?;
        slot.copy_from_slice(&out.to_le_bytes());
    }
    Ok(())
}

/// `x` when `lo <= x < hi`, the range AAELF64 §5.7 checks for `kind`.
fn checked(x: i64, lo: i64, hi: i64, kind: RelocKind, site: u64) -> Result<i64, ElfLinkError> {
    if (lo..hi).contains(&x) {
        Ok(x)
    } else {
        Err(ElfLinkError::RelocOverflow {
            site,
            kind,
            value: x,
        })
    }
}

/// The 4-byte site `insn` at `p` patched with `v`, `S + A` (the slot's
/// address for a GOT kind); `tls` is the block when `v` lies in it.
fn patch_word(
    insn: u32,
    kind: RelocKind,
    p: u64,
    v: u64,
    tls: Option<&TlsInfo>,
) -> Result<u32, ElfLinkError> {
    let rel = (v as i64).wrapping_sub(p as i64);
    Ok(match kind {
        RelocKind::Branch26 => {
            let d = checked(rel, -(1 << 27), 1 << 27, kind, p)
                .ok()
                .filter(|d| d % 4 == 0)
                .ok_or(ElfLinkError::BranchOutOfRange { site: p, target: v })?;
            patch_branch26(insn, d as i32)
        }
        RelocKind::PageHi21 | RelocKind::GotPageHi21 => {
            let d = checked(page(v) - page(p), -(1 << 32), 1 << 32, kind, p)?;
            patch_page21(insn, d)
        }
        RelocKind::PageLo12 | RelocKind::GotPageLo12 => {
            patch_pageoff12(insn, (v & 0xfff) as u32).map_err(ElfLinkError::Misaligned)?
        }
        RelocKind::TlsHi | RelocKind::TlsLo | RelocKind::TlsLoNc => {
            let tls = tls.ok_or(ElfLinkError::TlsWithoutBlock { site: p })?;
            // the block starts `tp_off` past the thread pointer
            let tprel = v
                .checked_sub(tls.tmpl_vaddr)
                .ok_or(ElfLinkError::TlsWithoutBlock { site: p })?
                + tls.tp_off;
            let imm = match kind {
                RelocKind::TlsHi => checked(tprel as i64, 0, 1 << 24, kind, p)? >> 12,
                RelocKind::TlsLo => checked(tprel as i64, 0, 1 << 12, kind, p)?,
                _ => tprel as i64,
            };
            set_imm12(insn, imm as u64)
        }
        RelocKind::Abs32 => checked(v as i64, -(1 << 31), 1 << 32, kind, p)? as u32,
        RelocKind::Prel32 => checked(rel, -(1 << 31), 1 << 32, kind, p)? as u32,
        RelocKind::Abs64 | RelocKind::Prel64 => unreachable!("8-byte kinds are written whole"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::member_record::RelocTarget;

    fn reloc(site: u32, kind: RelocKind, addend: i64) -> RelocRecord {
        RelocRecord {
            site,
            target: RelocTarget::Symbol(1),
            kind,
            addend,
        }
    }

    #[test]
    fn each_kind_writes_its_field() {
        // bl 0 / adrp x0, 0 / add x0, x0, #0 / ldr x1, [x0] / .quad 0 / .word 0
        let mut b = Vec::new();
        for w in [0x9400_0000u32, 0x9000_0000, 0x9100_0000, 0xF940_0001] {
            b.extend_from_slice(&w.to_le_bytes());
        }
        b.extend_from_slice(&[0; 12]);
        let relocs = [
            reloc(0, RelocKind::Branch26, 0),
            reloc(4, RelocKind::PageHi21, 0),
            reloc(8, RelocKind::PageLo12, 0x10),
            reloc(12, RelocKind::PageLo12, 0x18),
            reloc(16, RelocKind::Abs64, 1),
            reloc(24, RelocKind::Prel32, 0),
        ];
        let base = 0x40_1000;
        let target = 0x40_3010u64;
        let mut resolve = |_: &RelocRecord| {
            Ok(Target {
                addr: target,
                tls: false,
            })
        };
        apply(&mut b, base, &relocs, None, &mut resolve).unwrap();
        let w = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        assert_eq!(w(0), 0x9400_0000 | ((target - base) / 4) as u32);
        assert_eq!(w(4), 0xD000_0000); // two pages up: immlo = 2
        assert_eq!(w(8), 0x9100_0000 | (0x20 << 10));
        assert_eq!(w(12), 0xF940_0001 | ((0x28 >> 3) << 10));
        assert_eq!(
            u64::from_le_bytes(b[16..24].try_into().unwrap()),
            target + 1
        );
        assert_eq!(w(24), (target - (base + 24)) as u32);
    }

    #[test]
    fn tls_offsets_count_from_the_thread_pointer() {
        let mut b = 0x9100_0000u32.to_le_bytes().to_vec();
        b.extend_from_slice(&0x9100_0000u32.to_le_bytes());
        let tls = TlsInfo {
            tmpl_vaddr: 0x42_0010,
            filesz: 8,
            memsz: 0x2008,
            align: 16,
            tp_off: 16,
        };
        let relocs = [
            reloc(0, RelocKind::TlsHi, 0),
            reloc(4, RelocKind::TlsLoNc, 0),
        ];
        let mut resolve = |_: &RelocRecord| {
            Ok(Target {
                addr: 0x42_0010 + 0x1234,
                tls: true,
            })
        };
        apply(&mut b, 0x40_1000, &relocs, Some(&tls), &mut resolve).unwrap();
        // tprel = 0x1234 + 16 = 0x1244
        assert_eq!(
            u32::from_le_bytes(b[0..4].try_into().unwrap()),
            0x9100_0000 | (1 << 10)
        );
        assert_eq!(
            u32::from_le_bytes(b[4..8].try_into().unwrap()),
            0x9100_0000 | (0x244 << 10)
        );
        // the checked low part refuses what does not fit 12 bits
        let checked = [reloc(4, RelocKind::TlsLo, 0)];
        assert!(matches!(
            apply(&mut b, 0x40_1000, &checked, Some(&tls), &mut resolve),
            Err(ElfLinkError::RelocOverflow { value: 0x1244, .. })
        ));
    }

    fn one(
        kind: RelocKind,
        base: u64,
        addr: u64,
        tls: Option<&TlsInfo>,
    ) -> Result<(), ElfLinkError> {
        let mut b = vec![0u8; 8];
        let mut resolve = |_: &RelocRecord| {
            Ok(Target {
                addr,
                tls: tls.is_some(),
            })
        };
        apply(&mut b, base, &[reloc(0, kind, 0)], tls, &mut resolve)
    }

    /// Every checked field refuses a value one past its range and
    /// takes the last one inside it.
    #[test]
    fn a_value_past_its_field_is_refused() {
        let base = 0x40_0000;
        let far = |d: i64| (base as i64 + d) as u64;
        assert!(one(RelocKind::Branch26, base, far((1 << 27) - 4), None).is_ok());
        assert!(matches!(
            one(RelocKind::Branch26, base, far(1 << 27), None),
            Err(ElfLinkError::BranchOutOfRange { .. })
        ));
        assert!(one(RelocKind::Branch26, base, far(-(1 << 27)), None).is_ok());
        assert!(one(RelocKind::Abs32, base, u32::MAX as u64, None).is_ok());
        assert!(matches!(
            one(RelocKind::Abs32, base, 1 << 32, None),
            Err(ElfLinkError::RelocOverflow { .. })
        ));
        assert!(matches!(
            one(RelocKind::Prel32, base, far(1 << 32), None),
            Err(ElfLinkError::RelocOverflow { .. })
        ));
        assert!(matches!(
            one(RelocKind::PageHi21, base, far(1 << 32), None),
            Err(ElfLinkError::RelocOverflow { .. })
        ));
        let tls = TlsInfo {
            tmpl_vaddr: 0x42_0000,
            filesz: 0,
            memsz: 1 << 25,
            align: 16,
            tp_off: 16,
        };
        assert!(
            one(
                RelocKind::TlsHi,
                base,
                0x42_0000 + (1 << 24) - 17,
                Some(&tls)
            )
            .is_ok()
        );
        assert!(matches!(
            one(
                RelocKind::TlsHi,
                base,
                0x42_0000 + (1 << 24) - 16,
                Some(&tls)
            ),
            Err(ElfLinkError::RelocOverflow { .. })
        ));
        assert!(matches!(
            one(RelocKind::TlsLoNc, base, 0x41_0000, Some(&tls)),
            Err(ElfLinkError::TlsWithoutBlock { .. })
        ));
    }
}
