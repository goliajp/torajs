//! The kernel call behind a bytes module's default export
//! (`modules::load_text`): `__torajs_arraybuffer_static_immutable("…")`
//! answers an immutable ArrayBuffer over the bytes its string literal
//! argument spells ([`spell`]), where the literal table put them in the
//! program image. Nothing is decoded or copied at module evaluation.
//! Routed here from the synthesized-name dispatch in
//! `ssa_lower_call_class_synth`.
//!
//! The bytes cross the AST spelled in padded standard base64 and become
//! bytes again only here. Every pass before lowering reads string
//! literals as text (validates them as UTF-8, compares them with
//! names), which costs a few instructions per byte for ASCII and many
//! more for bytes at or above 0x80; an ASCII spelling keeps the file's
//! content out of those costs.
//!
//! Declared only for a program that calls it, as every declaration
//! takes a module function index that later symbol names spell.

use crate::ast::{Expr, ExprId};
use crate::ssa::{InstKind, Module, Operand, StringId, StringLiteral, Type};
use crate::ssa_lower::{LowerCtx, declare_intrinsic};

/// The callee name this file lowers.
pub(crate) const KERNEL: &str = "__torajs_arraybuffer_static_immutable";

/// The checker's type of the kernel name.
pub(crate) fn kernel_ty(name: &str) -> Option<crate::check::Type> {
    use crate::check::Type as T;
    (name == KERNEL).then(|| T::Function(vec![T::String], Box::new(T::Any)))
}

/// Declare the kernel; the caller does so only when the program names
/// it.
pub(crate) fn declare(module: &mut Module, fn_table: &mut crate::ssa::FnTable) {
    // the bytes' address and their count, an owned AnyValue answered
    declare_intrinsic(module, fn_table, KERNEL, &[Type::I64, Type::I64], Type::Any);
}

const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Not a sextet: the high bit is clear in every sextet.
const BAD: u8 = 0xFF;

const SEXTET: [u8; 256] = {
    let mut t = [BAD; 256];
    let mut i = 0;
    while i < 64 {
        t[ALPHABET[i] as usize] = i as u8;
        i += 1;
    }
    t
};

/// The literal the kernel's argument carries for `bytes`: their padded
/// standard base64 (RFC 4648 §4), which [`unspell`] reverses.
pub(crate) fn spell(bytes: &[u8]) -> String {
    let mut out = vec![b'='; bytes.len().div_ceil(3) * 4];
    let (body, tail) = bytes.as_chunks::<3>();
    for (t, o) in body.iter().zip(out.as_chunks_mut::<4>().0) {
        let n = u32::from(t[0]) << 16 | u32::from(t[1]) << 8 | u32::from(t[2]);
        o[0] = ALPHABET[(n >> 18) as usize];
        o[1] = ALPHABET[(n >> 12 & 63) as usize];
        o[2] = ALPHABET[(n >> 6 & 63) as usize];
        o[3] = ALPHABET[(n & 63) as usize];
    }
    if !tail.is_empty() {
        let n = u32::from(tail[0]) << 16 | tail.get(1).map_or(0, |&b| u32::from(b) << 8);
        let o = out.len() - 4;
        out[o] = ALPHABET[(n >> 18) as usize];
        out[o + 1] = ALPHABET[(n >> 12 & 63) as usize];
        if tail.len() == 2 {
            out[o + 2] = ALPHABET[(n >> 6 & 63) as usize];
        }
    }
    String::from_utf8(out).expect("base64 is ASCII")
}

/// The bytes a [`spell`] literal stands for; `None` for anything that
/// is not padded standard base64 with zero padding bits.
fn unspell(s: &[u8]) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(4) {
        return None;
    }
    let pad = s.iter().rev().take(2).take_while(|&&c| c == b'=').count();
    let quads = s.len() / 4;
    // every quad but a padded last one decodes with no branch per
    // character; an invalid character sets the high bit of `seen`
    let full = if pad == 0 { quads } else { quads - 1 };
    let mut out = vec![0u8; quads * 3];
    let mut seen = 0u8;
    let body = s[..full * 4].as_chunks::<4>().0;
    for (q, o) in body.iter().zip(out.as_chunks_mut::<3>().0) {
        let [a, b, c, d] = q.map(|ch| SEXTET[ch as usize]);
        seen |= a | b | c | d;
        let n = u32::from(a) << 18 | u32::from(b) << 12 | u32::from(c) << 6 | u32::from(d);
        o.copy_from_slice(&n.to_be_bytes()[1..]);
    }
    if seen & 0x80 != 0 {
        return None;
    }
    if pad != 0 {
        let q = &s[full * 4..];
        let [a, b, c] = [q[0], q[1], q[2]].map(|ch| SEXTET[ch as usize]);
        let c = if pad == 2 { 0 } else { c };
        if (a | b | c) & 0x80 != 0 {
            return None;
        }
        let n = u32::from(a) << 18 | u32::from(b) << 12 | u32::from(c) << 6;
        let [_, b0, b1, b2] = n.to_be_bytes();
        // the bits past the last byte are zero in a canonical spelling
        let stray = if pad == 2 { b1 } else { b2 };
        if stray != 0 {
            return None;
        }
        out[full * 3] = b0;
        out[full * 3 + 1] = b1;
    }
    out.truncate(quads * 3 - pad);
    Some(out)
}

/// A string literal argument that [`unspell`]s becomes a fresh entry of
/// the literal table holding its bytes, never shared with an equal
/// literal, and the kernel gets the entry's payload address and byte
/// count. Anything else is evaluated and the kernel gets a null
/// address, which it answers with a TypeError.
pub(crate) fn try_lower(ctx: &mut LowerCtx<'_>, args: &[ExprId]) -> Option<Operand> {
    let bytes = match args {
        [a] => match ctx.ast.get_expr(*a) {
            Expr::String(s) => unspell(s.as_bytes()),
            _ => None,
        },
        _ => None,
    };
    let ops = match bytes {
        Some(bytes) => {
            let len = bytes.len() as i64;
            let id = StringId((ctx.string_id_base + ctx.new_strings.len()) as u32);
            ctx.new_strings
                .push(StringLiteral::from_latin1_bytes(bytes));
            let cur_block = ctx.cur_block;
            let ptr = ctx
                .f
                .append_inst(cur_block, InstKind::StringRef(id), Type::Ptr, None);
            let bits = ctx.f.append_inst(
                cur_block,
                InstKind::PtrToInt(Operand::Value(ptr)),
                Type::I64,
                None,
            );
            vec![Operand::Value(bits), Operand::ConstI64(len)]
        }
        None => {
            for &a in args {
                let v = ctx.lower_expr(a);
                ctx.release_owned_temp(a, &v);
            }
            vec![Operand::ConstI64(0), Operand::ConstI64(0)]
        }
    };
    let f = ctx
        .fn_table
        .kernel(KERNEL)
        .expect("declared with its kernel");
    let cur_block = ctx.cur_block;
    let v = ctx
        .f
        .append_inst(cur_block, InstKind::call(f, ops), Type::Any, None);
    ctx.emit_throw_check(None);
    Some(Operand::Value(v))
}

#[cfg(test)]
mod tests {
    use super::{spell, unspell};

    #[test]
    fn every_length_and_byte_round_trips() {
        let all: Vec<u8> = (0..=255u8).collect();
        for n in 0..=all.len() {
            let b = &all[..n];
            assert_eq!(
                unspell(spell(b).as_bytes()).as_deref(),
                Some(b),
                "length {n}"
            );
        }
        let high: Vec<u8> = (0..1000u32).map(|i| (i * 131 + 7) as u8 | 0x80).collect();
        assert_eq!(unspell(spell(&high).as_bytes()), Some(high));
    }

    #[test]
    fn spells_the_rfc_4648_vectors() {
        let vectors = [
            ("", ""),
            ("f", "Zg=="),
            ("fo", "Zm8="),
            ("foo", "Zm9v"),
            ("foob", "Zm9vYg=="),
            ("fooba", "Zm9vYmE="),
            ("foobar", "Zm9vYmFy"),
        ];
        for (plain, spelled) in vectors {
            assert_eq!(spell(plain.as_bytes()), spelled);
        }
        assert_eq!(spell(&[0xFB, 0xFF, 0xBF]), "+/+/");
    }

    #[test]
    fn empty_spells_empty() {
        assert_eq!(spell(&[]), "");
        assert_eq!(unspell(b""), Some(Vec::new()));
    }

    #[test]
    fn malformed_spellings_are_refused() {
        for s in [
            &b"QQ"[..],
            b"QQ=",
            b"Q===",
            b"====",
            b"QR==",
            b"QUJ=",
            b"QU=D",
            b"QQ==QUJD",
            b"QUJD\n",
            b"QUJ-",
            b"QUJ_",
            "QU\u{e9}".as_bytes(),
            "Q\u{e9}=".as_bytes(),
        ] {
            assert_eq!(unspell(s), None, "{:?}", String::from_utf8_lossy(s));
        }
        assert_eq!(unspell(b"QQ=="), Some(b"A".to_vec()));
        assert_eq!(unspell(b"QUI="), Some(b"AB".to_vec()));
    }
}
