//! Cascade segment 2/6 of [`crate::check_type_of_call::check`]'s
//! early-route chain. Wedge order preserved verbatim from the
//! pre-split cascade; segment boundaries are mechanical
//! (consecutive), NOT semantic regroupings — relative order of
//! every arm is unchanged.
//!
//! Covers: generic_ident / console / json_stringify / to_string_radix /
//! bare_globals / math_hypot / undef_widen_1arg / array_isarray_of /
//! string_from_var / string_concat / math_unary_0arg /
//! math_pow_atan2_imul / math_min_max

use crate::ast::{Ast, ExprId};
use crate::check::{Checker, Type};

pub(crate) fn try_route(
    checker: &mut Checker,
    ast: &Ast,
    eid: ExprId,
    callee: &ExprId,
    args: &Vec<ExprId>,
) -> Option<Result<Type, String>> {
    // M3 — generic call inference for bare-Ident callee
    // naming a generic FnDecl — see
    // [`crate::check_type_of_call_generic_ident`] (chunk 219
    // — thirteenth sub-batch). T-28 trailing-typevar-Any
    // padding + regular unify path; side-table records the
    // inferred substitution so ssa_lower can monomorphize.
    if let Some(r) =
        crate::check_type_of_call_generic_ident::try_match(checker, ast, eid, callee, args)
    {
        return Some(r);
    }
    // `console.{log,error,warn,info,debug}(...)` varargs-
    // widening arm — see [`crate::check_type_of_call_console`]
    // (chunk 216 — tenth sub-batch). S328 WHATWG console
    // §1.1.{2,4}; widens past the fixed-arity Type::Function
    // sig so any arg count is acceptable.
    if let Some(r) = crate::check_type_of_call_console::try_match(checker, ast, eid, callee, args) {
        return Some(r);
    }
    // `JSON.stringify(value, replacer?, indent?)` varargs-
    // widening arm — see
    // [`crate::check_type_of_call_json_stringify`] (chunk 217
    // — eleventh sub-batch). S311 ES §25.5.2 silent trailing-
    // arg ignore; runtime keeps consuming only the indent
    // shape for now.
    if let Some(r) = crate::check_type_of_call_json_stringify::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // `n.toString(radix?)` primitive arms (BigInt + Number
    // receivers) — see
    // [`crate::check_type_of_call_to_string_radix`] (chunk
    // 218 — twelfth sub-batch). S247 BigInt trailing-arg
    // ignore + S229/S244 Number radix + trailing-arg handling.
    if let Some(r) =
        crate::check_type_of_call_to_string_radix::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // (`Number(x)` / `String(x)` callable coercion is fully
    // covered by `check_type_of_call_global_ctors` chunk 208 —
    // the Number|String|Boolean arm there is more permissive
    // (S251 trailing-arg ignore + Boolean) and fires earlier
    // in this cascade, so the previously-duplicated narrow
    // arm here was dead code; removed chunk 220.)

    // Bare-Ident JS globals dispatch
    // (parseInt / parseFloat / isNaN / isFinite /
    // queueMicrotask) — see
    // [`crate::check_type_of_call_bare_globals`] (chunk 221
    // — fourteenth sub-batch). Each branch returns the
    // spec-aligned result type after typechecking arg shape;
    // global isNaN / isFinite coerce via ToNumber (vs the
    // strict Number.X namespaced methods).
    if let Some(r) = crate::check_type_of_call_bare_globals::try_match(checker, ast, callee, args) {
        return Some(r);
    }
    // Math.hypot variadic arm — see
    // [`crate::check_type_of_call_math_hypot`] (chunk 222
    // — fifteenth sub-batch). Spec §21.3.2.18; widens past
    // the fixed-arity Type::Function sig. S271 accepts
    // Undefined alongside Number per ToNumber(undefined)=NaN.
    if let Some(r) = crate::check_type_of_call_math_hypot::try_match(checker, ast, callee, args) {
        return Some(r);
    }
    // Explicit-Undefined / Any 1-arg spec-corner widen arms
    // (Date.parse / Math.<unary> / String.fromCharCode /
    // String.fromCodePoint) — see
    // [`crate::check_type_of_call_undef_widen_1arg`] (chunk
    // 223 — sixteenth sub-batch). Each pattern widens past
    // the static-sig rejection of explicit Undefined / Any
    // 1-arg so ssa_lower can fold the spec-aligned result.
    if let Some(r) =
        crate::check_type_of_call_undef_widen_1arg::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // (Math.<unary>(undefined) handled by chunk 223 sibling.)
    // S231 — `String.fromCharCode(undefined)` per ES §22.1.2.1:
    // each arg is converted via ToUint16; ToUint16(undefined) = 0,
    // so the single-arg undef shape yields "\\0" (a one-char string whose char IS U+0000 — spelled
    // ESCAPED here on purpose: a raw NUL byte in this file made
    // `grep -r` classify it as binary and skip it SILENTLY, which
    // reads exactly like "no match". Four checker arms wired from
    // this very cascade were mis-read as dead code that way
    // (rotation 678); it was the only such file in crates/.
    // The standard
    // Type::Function arm (vec![Type::Number]) rejects the typed
    // Undefined operand with "argument 0: expected Number, got
    // Undefined"; widen here so ssa_lower's mirror substitutes
    // ConstI64(0) into the helper call. fromCodePoint diverges
    // here — bun throws a RangeError at runtime for undefined,
    // so its throw-shape alignment stays L3b.
    // (String.fromCharCode 1-arg undef/Any handled by chunk 223 sibling.)
    // S340 — `String.fromCodePoint(Any)` per ES §22.1.2.2 step 2:
    // ToNumber accepts arbitrary-typed input; RangeError throw
    // shape (non-integer / out-of-range [0, 0x10FFFF]) is
    // enforced by the runtime helper `str_from_code_point`
    // (pending throw + emit_throw_check propagates), so the
    // Any path inherits the same throw semantics for free.
    // Sister to S329 (fromCharCode Any).
    // (String.fromCodePoint 1-arg Any handled by chunk 223 sibling.)
    // `String.fromCharCode(...codes)` — variadic. Each code is a
    // Number; result is a String. The single-arg case still goes
    // through the general type table for the intrinsic call; we
    // only intercept when the arity is ≠ 1.
    // `Array.isArray()` 0-arg + `Array.of(...vals)` variadic
    // arms — see
    // [`crate::check_type_of_call_array_isarray_of`] (chunk
    // 224 — seventeenth sub-batch). S204 isArray 0-arg
    // statically-false predicate (sig table rejects no-arg) +
    // Array.of variadic factory anchoring element type on
    // first arg.
    if let Some(r) =
        crate::check_type_of_call_array_isarray_of::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // `String.fromCharCode(...)` + `String.fromCodePoint(...)`
    // variadic arms (arity ≠ 1) — see
    // [`crate::check_type_of_call_string_from_var`] (chunk
    // 225 — eighteenth sub-batch). S340 variadic Any per ES
    // §22.1.2.{1,2} step 2; the arity-1 case stays on the
    // general Type::Function table for the intrinsic call.
    if let Some(r) =
        crate::check_type_of_call_string_from_var::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // `s.concat(...others)` arms — see
    // [`crate::check_type_of_call_string_concat`] (chunk
    // 226 — nineteenth sub-batch). arity ≠ 1 variadic +
    // S212 arity-1 typed-Undefined widen, both gated on
    // Type::String receiver. The arity-1 non-Undefined case
    // stays on the general Type::Function table.
    if let Some(r) = crate::check_type_of_call_string_concat::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // S203 — `Math.<unary>()` 0-arg arms — see
    // [`crate::check_type_of_call_math_unary_0arg`] (chunk
    // 227 — twentieth sub-batch). Accept the no-arg form
    // rejected by `vec![Type::Number]` at the generic arity
    // gate; ssa_lower emits the static NaN return.
    if let Some(r) =
        crate::check_type_of_call_math_unary_0arg::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // `Math.{pow,atan2,imul}` short-arity (S205) + 2-arg
    // undef widen (S228) arms — see
    // [`crate::check_type_of_call_math_pow_atan2_imul`]
    // (chunk 228 — twenty-first sub-batch). Disjoint from
    // `Math.{min,max}` arm just below; placing the sibling
    // here preserves cascade semantics (B can never match
    // pow/atan2/imul).
    if let Some(r) =
        crate::check_type_of_call_math_pow_atan2_imul::try_match(checker, ast, callee, args)
    {
        return Some(r);
    }
    // `Math.{min,max}(...)` variadic arm — see
    // [`crate::check_type_of_call_math_min_max`] (chunk 229
    // — twenty-second sub-batch). V3-18 m1.h.24 drops the
    // artificial 2-arg minimum; S228 Undefined + S342 Any
    // arg propagation.
    if let Some(r) = crate::check_type_of_call_math_min_max::try_match(checker, ast, callee, args) {
        return Some(r);
    }
    None
}
