//! The elide's sites in aarch64 code: a `bl` and an `adrp` + `add`
//! pair of a function's address, rewritten in place once the judgment
//! assumes them away.

use torajs_codegen::CompiledFunction;
use torajs_codegen::reloc::RelocKind;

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
    f.relocs.remove(idx);
    Ok(())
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
        |k| matches!(k, RelocKind::Page21 { target_sym } if target_sym == target),
        "Page21",
    )?;
    let pageoff = reloc_index(
        f,
        off + 4,
        |k| matches!(k, RelocKind::PageOff12 { target_sym } if target_sym == target),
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
