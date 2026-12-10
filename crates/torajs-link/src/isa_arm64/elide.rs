//! The elide's sites in aarch64 code: a `bl` and an `adrp` + `add`
//! pair of a function's address, rewritten in place once the judgment
//! assumes them away.

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, RelocKind};

use super::{NOP, reloc_index};
use crate::dead_strip_elide::CallReplacement;

/// `movz Xd, #0` with `Rd` in the low five bits.
const MOVZ_X_ZERO: u32 = 0xD280_0000;
/// `mov w0, #0` (`movz w0, #0`).
const MOV_W0_ZERO: u32 = 0x5280_0000;

fn word_at(f: &CompiledFunction, off: u32) -> Result<u32, String> {
    let off = off as usize;
    f.bytes
        .get(off..off + 4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .ok_or_else(|| format!("elidable site: {}+{off:#x} past fn end", f.name))
}

/// Overwrite the `bl` word with the replacement and drop its reloc —
/// an extern kernel's or a user fn's (r505: the class prologue).
pub(crate) fn patch_call(
    f: &mut CompiledFunction,
    off: u32,
    replacement: CallReplacement,
) -> Result<(), String> {
    let idx = reloc_index(
        f,
        off,
        |k| matches!(k, RelocKind::CallSite { .. }),
        "CallSite",
    )?;
    let word = word_at(f, off)?;
    // BL: 100101 imm26.
    if word & 0xFC00_0000 != 0x9400_0000 {
        return Err(format!(
            "elidable site: {}+{off:#x} is {word:#010x}, not a bl",
            f.name
        ));
    }
    let word = match replacement {
        CallReplacement::Nop => NOP,
        CallReplacement::ZeroResult32 => MOV_W0_ZERO,
    };
    let o = off as usize;
    f.bytes[o..o + 4].copy_from_slice(&word.to_le_bytes());
    let user_fn = matches!(
        f.relocs.remove(idx).kind,
        RelocKind::CallSite {
            target: CallTarget::Func(_)
        }
    );
    if user_fn {
        let after = o + 4;
        for at in (after..).step_by(4).take(gives_back(&f.bytes[after..])) {
            f.bytes[at..at + 4].copy_from_slice(&NOP.to_le_bytes());
        }
    }
    Ok(())
}

/// How many `sub sp, sp, #imm` words (the shifted form first, as a
/// pair) `code` starts with: after a call to a function that releases
/// its own stack arguments, they give the caller's frame its outgoing
/// area back, and go when the call does. Nothing else follows a call
/// with them.
fn gives_back(code: &[u8]) -> usize {
    // SUB (immediate, 64-bit) with Rn = Rd = sp: sh (bit 22) and imm12
    // free
    let sub_sp = |w: &[u8; 4]| {
        let w = u32::from_le_bytes(*w);
        (w & 0xFF80_03FF == 0xD100_03FF).then_some((w >> 22) & 1 == 1)
    };
    let mut words = code.as_chunks::<4>().0.iter().map(sub_sp);
    match (words.next().flatten(), words.next().flatten()) {
        (Some(true), Some(false)) => 2,
        (Some(_), _) => 1,
        (None, _) => 0,
    }
}

/// `adrp Xd, page(sym)` → `movz Xd, #0`; `add Xd, Xd, #lo12(sym)` →
/// `nop`; both relocs dropped.
pub(crate) fn patch_fn_addr(
    f: &mut CompiledFunction,
    off: u32,
    target: &str,
) -> Result<(), String> {
    let page = reloc_index(
        f,
        off,
        |k| matches!(k, RelocKind::Page21 { target_sym } if target_sym.spelled() == target),
        "Page21",
    )?;
    let pageoff = reloc_index(
        f,
        off + 4,
        |k| matches!(k, RelocKind::PageOff12 { target_sym } if target_sym.spelled() == target),
        "PageOff12",
    )?;
    let adrp = word_at(f, off)?;
    let add = word_at(f, off + 4)?;
    // ADRP: 1 immlo(2) 10000 immhi(19) Rd(5); ADD (imm, 64-bit, sh=0):
    // 1001000100 imm12 Rn Rd.
    let rd = adrp & 0x1F;
    if adrp & 0x9F00_0000 != 0x9000_0000 {
        return Err(format!(
            "elidable site: {}+{off:#x} is {adrp:#010x}, not an adrp",
            f.name
        ));
    }
    if add & 0xFFC0_0000 != 0x9100_0000 || add & 0x1F != rd || (add >> 5) & 0x1F != rd {
        return Err(format!(
            "elidable site: {}+{:#x} is {add:#010x}, not `add x{rd}, x{rd}, #imm`",
            f.name,
            off + 4
        ));
    }
    let o = off as usize;
    f.bytes[o..o + 4].copy_from_slice(&(MOVZ_X_ZERO | rd).to_le_bytes());
    f.bytes[o + 4..o + 8].copy_from_slice(&NOP.to_le_bytes());
    // Higher index first so the lower one stays valid.
    for idx in [page.max(pageoff), page.min(pageoff)] {
        f.relocs.remove(idx);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::symbol::lt::Reloc;
    use torajs_codegen::frame::FrameLayout;
    use torajs_core::ssa::FuncId;

    use super::*;

    // words as LLVM MC (`-triple=aarch64`) encodes them
    const BL: u32 = 0x9400_0000;
    const SUB_SP_16: u32 = 0xD100_43FF;
    const SUB_SP_4096: u32 = 0xD140_07FF;
    const RET: u32 = 0xD65F_03C0;

    fn elided(words: &[u32], target: CallTarget) -> Vec<u32> {
        let mut f = CompiledFunction {
            name: crate::symbol::test_function("m"),
            bytes: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
            relocs: vec![Reloc {
                byte_offset: 0,
                kind: RelocKind::CallSite { target },
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        };
        patch_call(&mut f, 0, CallReplacement::Nop).unwrap();
        assert!(f.relocs.is_empty());
        let word = |w: &[u8; 4]| u32::from_le_bytes(*w);
        f.bytes.as_chunks::<4>().0.iter().map(word).collect()
    }

    #[test]
    fn the_area_given_back_after_a_user_fn_call_goes_with_it() {
        let user = || CallTarget::Func(FuncId(1));
        // bl; sub sp, sp, #16; ret
        let got = elided(&[BL, SUB_SP_16, RET], user());
        assert_eq!(got, [NOP, NOP, RET]);
        // bl; sub sp, sp, #1, lsl #12; sub sp, sp, #16; sub sp, sp, #16
        let got = elided(&[BL, SUB_SP_4096, SUB_SP_16, SUB_SP_16], user());
        assert_eq!(got, [NOP, NOP, NOP, SUB_SP_16]);
        // a runtime kernel releases nothing
        let kernel = CallTarget::Extern(crate::symbol::test_symbol("__torajs_drain"));
        assert_eq!(elided(&[BL, SUB_SP_16], kernel), [NOP, SUB_SP_16]);
    }
}
