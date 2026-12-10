//! The elide's sites in x86-64 code: a `call rel32` and a rip-relative
//! `lea` of a function's address, rewritten in place at the same
//! length once the judgment assumes them away (a whole-body site is
//! the caller's own code, written as is).

use crate::symbol::lt::CompiledFunction;
use crate::symbol::lt::{CallTarget, RelocKind};
use torajs_x86::{Gpr, mov32_ri, nop};

use crate::dead_strip_elide::{CallReplacement, SiteShape};
use crate::isa_arm64::reloc_index;

/// [`crate::dead_strip_elide_patch::ShapePatcher`] for x86-64 code.
pub(crate) fn patch_x86_64(f: &mut CompiledFunction, shape: &SiteShape) -> Result<(), String> {
    match shape {
        SiteShape::Call {
            byte_offset,
            replacement,
        } => patch_call(f, *byte_offset, *replacement),
        SiteShape::FnAddr {
            addr_offset,
            target,
        } => patch_fn_addr(f, *addr_offset, target.spelled()),
        SiteShape::Body { bytes, relocs } => {
            crate::dead_strip_elide_patch::replace_body(f, bytes, relocs);
            Ok(())
        }
    }
}

/// `f`'s bytes `[at, at + len)`, where `at` is `field` less `back`.
fn insn_at(
    f: &CompiledFunction,
    field: u32,
    back: u32,
    len: usize,
) -> Result<(usize, &[u8]), String> {
    let at = field.checked_sub(back).ok_or_else(|| {
        format!(
            "elidable site: {}+{field:#x} has no room for its opcode",
            f.name
        )
    })? as usize;
    let bytes = f
        .bytes
        .get(at..at + len)
        .ok_or_else(|| format!("elidable site: {}+{at:#x} past fn end", f.name))?;
    Ok((at, bytes))
}

/// The 5-byte `call rel32` whose field is at `field` becomes a 5-byte
/// `nop` or `mov eax, 0`; its reloc is dropped.
fn patch_call(
    f: &mut CompiledFunction,
    field: u32,
    replacement: CallReplacement,
) -> Result<(), String> {
    let idx = reloc_index(
        f,
        field,
        |k| matches!(k, RelocKind::CallSite { .. }),
        "CallSite",
    )?;
    let (at, call) = insn_at(f, field, 1, 5)?;
    // E8 cd: CALL rel32
    if call[0] != 0xE8 {
        return Err(format!(
            "elidable site: {}+{at:#x} is {call:02x?}, not a call rel32",
            f.name
        ));
    }
    let with = match replacement {
        CallReplacement::Nop => nop(5),
        CallReplacement::ZeroResult32 => mov32_ri(Gpr::Rax, 0),
    };
    f.bytes[at..at + 5].copy_from_slice(with.as_bytes());
    let user_fn = matches!(
        f.relocs.remove(idx).kind,
        RelocKind::CallSite {
            target: CallTarget::Func(_)
        }
    );
    if user_fn && let Some(len) = gives_back(&f.bytes[at + 5..]) {
        f.bytes[at + 5..at + 5 + len].copy_from_slice(nop(len).as_bytes());
    }
    Ok(())
}

/// The length of the `sub rsp, imm` that `code` starts with, if it
/// does: after a call to a function that releases its own stack
/// arguments, it gives the caller's frame its outgoing area back, and
/// goes when the call does. Nothing else follows a call with it.
fn gives_back(code: &[u8]) -> Option<usize> {
    // REX.W 83 /5 ib and REX.W 81 /5 id with r/m rsp: SUB r/m64, imm
    match code {
        [0x48, 0x83, 0xEC, ..] => Some(4).filter(|&n| code.len() >= n),
        [0x48, 0x81, 0xEC, ..] => Some(7).filter(|&n| code.len() >= n),
        _ => None,
    }
}

/// The 7-byte `lea r64, [rip + disp32]` whose field is at `field`
/// becomes `mov r32, 0` (zeroing the whole register) padded with a
/// `nop` to 7 bytes; its reloc is dropped.
fn patch_fn_addr(f: &mut CompiledFunction, field: u32, target: &str) -> Result<(), String> {
    let idx = reloc_index(
        f,
        field,
        |k| matches!(k, RelocKind::Pc32 { target_sym } if target_sym.spelled() == target),
        "Pc32",
    )?;
    let (at, lea) = insn_at(f, field, 3, 7)?;
    // REX.W (+R) 8D /r with mod 00, r/m 101: LEA r64, [rip + disp32]
    if lea[0] & 0xFB != 0x48 || lea[1] != 0x8D || lea[2] & 0xC7 != 0x05 {
        return Err(format!(
            "elidable site: {}+{at:#x} is {lea:02x?}, not `lea r64, [rip + disp32]`",
            f.name
        ));
    }
    let reg = Gpr::ALL[usize::from(((lea[0] & 0x04) << 1) | ((lea[2] >> 3) & 7))];
    let zero = mov32_ri(reg, 0);
    let pad = nop(7 - zero.len());
    f.bytes[at..at + zero.len()].copy_from_slice(zero.as_bytes());
    f.bytes[at + zero.len()..at + 7].copy_from_slice(pad.as_bytes());
    f.relocs.remove(idx);
    Ok(())
}

#[cfg(test)]
mod tests {
    use crate::symbol::lt::{CallTarget, Reloc};
    use torajs_codegen::frame::FrameLayout;

    use super::*;

    fn func(bytes: &[u8], at: u32, kind: RelocKind) -> CompiledFunction {
        CompiledFunction {
            name: crate::symbol::test_function("m"),
            bytes: bytes.to_vec(),
            relocs: vec![Reloc {
                byte_offset: at,
                kind,
            }],
            frame: FrameLayout::leaf_no_spill(),
            exported: false,
        }
    }

    fn call() -> RelocKind {
        RelocKind::CallSite {
            target: CallTarget::Extern(crate::symbol::test_symbol("__torajs_drain")),
        }
    }

    fn call_site(replacement: CallReplacement) -> SiteShape {
        SiteShape::Call {
            byte_offset: 2,
            replacement,
        }
    }

    // push rbp; call rel32 (field at 2); pop rbp
    const CALL: [u8; 7] = [0x55, 0xe8, 0xfc, 0xff, 0xff, 0xff, 0x5d];

    #[test]
    fn a_call_becomes_a_nop_or_a_zero_result_of_its_length() {
        let mut f = func(&CALL, 2, call());
        patch_x86_64(&mut f, &call_site(CallReplacement::Nop)).unwrap();
        // nop DWORD PTR [rax+rax*1+0x0]
        assert_eq!(f.bytes, [0x55, 0x0f, 0x1f, 0x44, 0x00, 0x00, 0x5d]);
        assert!(f.relocs.is_empty());
        let mut f = func(&CALL, 2, call());
        patch_x86_64(&mut f, &call_site(CallReplacement::ZeroResult32)).unwrap();
        // mov eax, 0x0
        assert_eq!(f.bytes, [0x55, 0xb8, 0x00, 0x00, 0x00, 0x00, 0x5d]);
        assert!(f.relocs.is_empty());
    }

    #[test]
    fn the_area_given_back_after_a_call_goes_with_it() {
        // push rbp; call rel32; sub rsp, 0x10; pop rbp
        let code = [
            0x55, 0xe8, 0xfc, 0xff, 0xff, 0xff, 0x48, 0x83, 0xec, 0x10, 0x5d,
        ];
        let user = RelocKind::CallSite {
            target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
        };
        let mut f = func(&code, 2, user);
        patch_x86_64(&mut f, &call_site(CallReplacement::Nop)).unwrap();
        // nop DWORD PTR [rax+rax*1+0x0]; nop DWORD PTR [rax+0x0]
        let want = [
            0x55, 0x0f, 0x1f, 0x44, 0x00, 0x00, 0x0f, 0x1f, 0x40, 0x00, 0x5d,
        ];
        assert_eq!(f.bytes, want);
        // sub rsp, 0x100
        let code = [
            0xe8, 0xfc, 0xff, 0xff, 0xff, 0x48, 0x81, 0xec, 0x00, 0x01, 0x00, 0x00,
        ];
        let user = RelocKind::CallSite {
            target: CallTarget::Func(torajs_core::ssa::FuncId(1)),
        };
        let mut f = func(&code, 1, user);
        let shape = SiteShape::Call {
            byte_offset: 1,
            replacement: CallReplacement::Nop,
        };
        patch_x86_64(&mut f, &shape).unwrap();
        assert_eq!(f.bytes[5..], nop(7).as_bytes()[..]);
    }

    #[test]
    fn a_call_site_that_is_not_a_call_is_refused_untouched() {
        // push rbp; jmp rel32 (field at 2); pop rbp
        let mut jmp = CALL;
        jmp[1] = 0xe9;
        let mut f = func(&jmp, 2, call());
        let err = patch_x86_64(&mut f, &call_site(CallReplacement::Nop)).unwrap_err();
        assert!(err.contains("not a call rel32"), "{err}");
        assert_eq!((f.bytes.as_slice(), f.relocs.len()), (jmp.as_slice(), 1));
        // no reloc at the site
        let mut f = func(&CALL, 3, call());
        assert!(patch_x86_64(&mut f, &call_site(CallReplacement::Nop)).is_err());
    }

    fn fn_addr(lea: &[u8]) -> Result<CompiledFunction, String> {
        let t = "__torajs_boxed_0".to_string();
        let mut f = func(
            lea,
            3,
            RelocKind::Pc32 {
                target_sym: crate::symbol::test_symbol(&t.clone()),
            },
        );
        let shape = SiteShape::FnAddr {
            addr_offset: 3,
            target: crate::symbol::test_symbol(&t),
        };
        patch_x86_64(&mut f, &shape).map(|()| f)
    }

    #[test]
    fn a_function_address_becomes_zero_in_its_register() {
        // lea rdi, [rip+0x0] -> mov edi, 0x0; xchg ax, ax
        let f = fn_addr(&[0x48, 0x8d, 0x3d, 0, 0, 0, 0]).unwrap();
        assert_eq!(f.bytes, [0xbf, 0x00, 0x00, 0x00, 0x00, 0x66, 0x90]);
        assert!(f.relocs.is_empty());
        // lea r9, [rip+0x0] -> mov r9d, 0x0; nop
        let f = fn_addr(&[0x4c, 0x8d, 0x0d, 0, 0, 0, 0]).unwrap();
        assert_eq!(f.bytes, [0x41, 0xb9, 0x00, 0x00, 0x00, 0x00, 0x90]);
        // mov rdi, [rip+0x0] is a load, not the address
        let err = fn_addr(&[0x48, 0x8b, 0x3d, 0, 0, 0, 0]).unwrap_err();
        assert!(err.contains("not `lea"), "{err}");
        // lea rdi, [rax+0x0] is not rip-relative
        assert!(fn_addr(&[0x48, 0x8d, 0xb8, 0, 0, 0, 0]).is_err());
    }
}
