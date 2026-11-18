//! ObjectLit layout resolution — registered-layout matching plus the
//! W5-follow-up numeric-width coercion (ann-width RFC §5.4 S3 face).
//!
//! An object literal's field types come from the lowered **values**
//! (`{sum: s}` with an F64 `s` carries an F64 slot), while every
//! reader resolves the **annotated** layout (`type S = {sum: number}`
//! registers `sum: I64` via parse_type). Before this module, a
//! width-mismatched literal silently auto-registered an anonymous
//! twin layout — writer stored f64 bits, reader loaded them as i64,
//! and the value came back as raw-bit garbage (repro S3 /
//! integration-004 after W5 widened accumulator cells to F64).
//!
//! Resolution order:
//! 1. exact match (modulo the `null`-literal Ptr-vs-pointer-shaped
//!    allowance) — the historical fast path, unchanged;
//! 2. numeric-coercible match: every field name matches and the only
//!    disagreements are F64-vs-I64 — the literal coerces to the
//!    registered width. `SiToFp` is lossless for |v| ≤ 2^53. The
//!    narrowing `FpToSi` is admitted only against the declared hint:
//!    a declared slot the width table left I64 has an integral class,
//!    so the value it narrows is integral. The un-hinted scan never
//!    narrows — an F64 literal there means its own verdict floats,
//!    and coercing it into a same-shaped I64 layout
//!    (a `type A = { right: number }` registered at the parse width)
//!    truncated `[{ right: 3.5 }]` to 3;
//! 3. auto-register an anonymous layout (V3-18 P2.4.c, unchanged).

use crate::ast::PropKey;
use crate::ssa::{BlockId, Function, InstKind, Operand, StructId, Type};

/// Pick (or register) the layout for an object literal whose lowered
/// field types are `field_tys`, then bring `field_tys` / `field_vals`
/// in line with the canonical registered widths so downstream
/// Store-typing emits the right slot types.
///
/// `declared_hint` (chunk 780) pins the annotated let-decl layout
/// when the init is a direct ObjectLit: two same-shaped literals
/// under different declared struct types (`Box<number>` vs
/// `Box<string>` generic instantiations both lower `{v:
/// undefined-ptr, label: str}`) would otherwise first-match into
/// whichever compatible layout registered first — the writer then
/// stores the wrong slot repr for the reader's declared layout.
/// The hint only wins when it is itself compatible; anything else
/// falls back to the scan (checker already rejected true
/// mismatches, so this is belt-and-braces, not a bypass).
pub(crate) fn resolve_objlit_layout(
    layouts: &mut Vec<Vec<(PropKey, Type)>>,
    f: &mut Function,
    cur_block: BlockId,
    field_tys: &mut [(PropKey, Type)],
    field_vals: &mut [Operand],
    declared_hint: Option<StructId>,
    undef_lits: &[bool],
) -> StructId {
    // An `undefined` the literal spelled, or a member it left out, is
    // the lowered null pointer; an optional `number` member's f64 slot
    // takes it as its sentinel (the ObjectLit caller re-materializes it
    // after resolution), so such a field fits that slot everywhere a
    // pointer-shaped one fits.
    let undef_into_f64 =
        |i: usize, rt: &Type, lt: &Type| undef_lits[i] && *lt == Type::Ptr && *rt == Type::F64;
    let exact = |reg: &Vec<(PropKey, Type)>| -> bool {
        reg.len() == field_tys.len()
            && reg
                .iter()
                .zip(field_tys.iter())
                .enumerate()
                .all(|(i, ((rn, rt), (ln, lt)))| {
                    rn == ln
                        && (rt == lt
                            || (*lt == Type::Ptr && rt.is_pointer_shaped())
                            || undef_into_f64(i, rt, lt))
                })
    };
    let coercible = |reg: &Vec<(PropKey, Type)>, narrow: bool| -> bool {
        reg.len() == field_tys.len()
            && reg
                .iter()
                .zip(field_tys.iter())
                .enumerate()
                .all(|(i, ((rn, rt), (ln, lt)))| {
                    rn == ln
                        && (rt == lt
                            || (*lt == Type::Ptr && rt.is_pointer_shaped())
                            || undef_into_f64(i, rt, lt)
                            || (narrow && *lt == Type::F64 && *rt == Type::I64)
                            || (narrow && closure_into_closure(rt, lt))
                            || (narrow && closure_into_any(rt, lt))
                            || (*lt == Type::I64 && *rt == Type::F64)
                            // RFC 20260710 C4 — a declared-Any slot
                            // (`__undef(number|boolean)` optional
                            // field, plain `any` field) admits a raw
                            // scalar literal value; the caller boxes
                            // it after layout resolution (only a
                            // retype happens here).
                            || (*rt == Type::Any
                                && matches!(*lt, Type::I64 | Type::I32 | Type::F64 | Type::Bool)))
                })
    };

    // Unbox mirror of the C4 arm, HINT-ONLY: a declared slot T taking
    // an Any-valued field expr (`{ value: x }` with `x: any` under a
    // `{ value: number }` declared layout). The slot retypes to T here
    // and the ObjectLit caller unboxes the value after resolution —
    // same division of labor as C4's box direction. Deliberately NOT
    // part of `coercible`: in the un-hinted fallback scan this arm
    // would let an anon literal adsorb onto any same-named typed
    // layout and silently change existing layout selection.
    let coercible_unbox = |reg: &Vec<(PropKey, Type)>| -> bool {
        reg.len() == field_tys.len()
            && reg
                .iter()
                .zip(field_tys.iter())
                .all(|((rn, rt), (ln, lt))| {
                    rn == ln
                        && (rt == lt
                            || (*lt == Type::Ptr && rt.is_pointer_shaped())
                            || (*lt == Type::F64 && *rt == Type::I64)
                            || (*lt == Type::I64 && *rt == Type::F64)
                            || (*rt == Type::Any
                                && matches!(*lt, Type::I64 | Type::I32 | Type::F64 | Type::Bool))
                            || closure_into_closure(rt, lt)
                            || closure_into_any(rt, lt)
                            || (*lt == Type::Any
                                && matches!(
                                    *rt,
                                    Type::I64 | Type::F64 | Type::Bool | Type::Str | Type::BigInt
                                )))
                })
    };
    // HINT-ONLY, like the unbox mirror: a slot taking the `undefined` /
    // `null` LITERAL (a `ConstPtrNull`) — what a class factory's
    // zero-init spells for every `any` and pointer-shaped field — is
    // admitted whatever the literal's own type says. The literal
    // carries no signature: `undefined` for a closure field lowers as
    // `Closure(SigId(0))`, and the declared slot's `Closure(SigId(n))`
    // is the same slot with the program's real signature — `n`
    // moves with every signature minted before it, so `exact` rejected
    // the declared layout in one program and accepted it in another.
    // Rejected, the class literal took the un-hinted scan (or minted a
    // fresh layout with `Ptr` slots) and its `any` fields' `undefined`
    // lowered to the generic undefined CELL: an async generator's
    // `__q` read back as a non-undefined object and `__agen_enqueue`
    // pushed onto it, in exactly the programs whose signature count
    // happened to shift. A declared-Any slot boxes the literal after
    // resolution (the ObjectLit caller's C4 arm), a pointer-shaped one
    // takes its own sentinel there.
    let null_lits: Vec<bool> = field_vals
        .iter()
        .map(|v| matches!(v, Operand::ConstPtrNull))
        .collect();
    let coercible_null_lit = |reg: &Vec<(PropKey, Type)>| -> bool {
        reg.len() == field_tys.len()
            && reg
                .iter()
                .zip(field_tys.iter())
                .enumerate()
                .all(|(i, ((rn, rt), (ln, lt)))| {
                    rn == ln
                        && (rt == lt
                            || (*lt == Type::Ptr && rt.is_pointer_shaped())
                            || (*lt == Type::F64 && *rt == Type::I64)
                            || (*lt == Type::I64 && *rt == Type::F64)
                            || (*rt == Type::Any
                                && matches!(*lt, Type::I64 | Type::I32 | Type::F64 | Type::Bool))
                            || (null_lits[i] && (*rt == Type::Any || rt.is_pointer_shaped()))
                            || closure_into_closure(rt, lt)
                            || closure_into_any(rt, lt)
                            || undef_into_f64(i, rt, lt))
                })
    };
    let hinted = declared_hint.filter(|sid| {
        layouts.get(sid.0 as usize).is_some_and(|reg| {
            exact(reg) || coercible(reg, true) || coercible_unbox(reg) || coercible_null_lit(reg)
        })
    });
    let sid = match hinted.or_else(|| {
        layouts
            .iter()
            .position(exact)
            .or_else(|| layouts.iter().position(|reg| coercible(reg, false)))
            .map(|i| StructId(i as u32))
    }) {
        Some(sid) => sid,
        None => {
            let new_id = StructId(layouts.len() as u32);
            layouts.push(field_tys.to_vec());
            new_id
        }
    };

    canonicalize(
        &layouts[sid.0 as usize],
        (f, cur_block),
        field_tys,
        field_vals,
    );
    sid
}

/// Canonicalize the literal to the registered layout `canon`. A numeric
/// width mismatch emits the cast inline (case 2 of
/// [`resolve_objlit_layout`]); everything else (the Ptr null-literal
/// allowance, the C4 declared-Any slot) just retypes the slot — the
/// ObjectLit caller boxes raw values behind Any-typed slots after
/// resolution (it owns the LowerCtx the box helpers need).
fn canonicalize(
    canon: &[(PropKey, Type)],
    (f, cur_block): (&mut Function, BlockId),
    field_tys: &mut [(PropKey, Type)],
    field_vals: &mut [Operand],
) {
    for (i, (_, reg_ty)) in canon.iter().enumerate() {
        let lit_ty = field_tys[i].1;
        if lit_ty == Type::F64 && *reg_ty == Type::I64 {
            let c = f.append_inst(cur_block, InstKind::FpToSi(field_vals[i]), Type::I64, None);
            field_vals[i] = Operand::Value(c);
        } else if lit_ty == Type::I64 && *reg_ty == Type::F64 {
            let c = f.append_inst(cur_block, InstKind::SiToFp(field_vals[i]), Type::F64, None);
            field_vals[i] = Operand::Value(c);
        }
        field_tys[i].1 = *reg_ty;
    }
}

/// HINT-ONLY: a closure value meets a declared closure slot of another
/// signature (`(x?: number) => number` declared, a body that lowered
/// to `(any) -> any` stored). Both are env cells: every reader calls
/// through the declared slot's signature, and a signature the checker
/// sees as different was booked for the boxed entry when the literal's
/// stores were recorded (`face_slots::record_objlit_stores`). Rejected, the literal minted a layout of its own whose
/// other slots (an `any` beside the closure) stayed raw while every
/// reader read the declared layout. Without a hint the literal's own
/// signature is the only one its readers know, so it never adopts a
/// layout of another.
fn closure_into_closure(rt: &Type, lt: &Type) -> bool {
    matches!((rt, lt), (Type::Closure(_), Type::Closure(_)))
}

/// HINT-ONLY: a closure value meets a declared `any` slot (a function
/// member the program also stores a value of any kind into). A closure
/// is a heap cell, its pointer its own box, so the slot takes it as it
/// is. Rejected, the literal minted a layout of its own and every other
/// member that needed bringing into its declared slot (an `any` value
/// into a `number` slot) kept the literal's representation while every
/// reader read the declared layout. Without a hint a literal never
/// adopts a layout whose slot is `any` for its closure.
fn closure_into_any(rt: &Type, lt: &Type) -> bool {
    *rt == Type::Any && matches!(lt, Type::Closure(_))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ssa::SigId;

    fn resolve(
        layouts: &mut Vec<Vec<(PropKey, Type)>>,
        lit: &[(PropKey, Type)],
        hint: Option<StructId>,
    ) -> StructId {
        let mut f = Function::new("t", Type::Void);
        let b = f.add_block();
        let mut tys = lit.to_vec();
        let mut vals = vec![Operand::ConstI64(0); lit.len()];
        let undef = vec![false; lit.len()];
        resolve_objlit_layout(layouts, &mut f, b, &mut tys, &mut vals, hint, &undef)
    }

    #[test]
    fn a_closure_into_a_declared_any_slot_takes_the_hint() {
        let g = || PropKey::from("g");
        let n = || PropKey::from("n");
        let mut layouts = vec![vec![(g(), Type::Any), (n(), Type::F64)]];
        // beside an `any` value headed for the number slot
        let lit = [(g(), Type::Closure(SigId(3))), (n(), Type::Any)];
        assert_eq!(resolve(&mut layouts, &lit, Some(StructId(0))), StructId(0));
        // beside a number literal of the other width
        let lit = [(g(), Type::Closure(SigId(3))), (n(), Type::I64)];
        assert_eq!(resolve(&mut layouts, &lit, Some(StructId(0))), StructId(0));
        assert_eq!(layouts.len(), 1);
    }

    #[test]
    fn without_a_hint_a_closure_never_adopts_an_any_slot() {
        let g = PropKey::from("g");
        let mut layouts = vec![vec![(g.clone(), Type::Any)]];
        let lit = [(g, Type::Closure(SigId(3)))];
        assert_eq!(resolve(&mut layouts, &lit, None), StructId(1));
    }
}
