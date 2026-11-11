//! Global-bareword ctor / coercion call shapes extracted
//! from [`crate::check_type_of_call::check`]'s top-level
//! `if let Expr::Ident(n) = ast.get_expr(*callee)` cascade
//! (chunk 208 — second sub-batch of check_type_of_call.rs
//! per-shape decomposition; mirrors chunk 207).
//!
//! Covers the 4 bare-Ident global call shapes that route
//! BEFORE the regular ident-callee dispatch table:
//! - `fetch(url)` the injection left free → Promise<Response>, or
//!   refused on a profile without the host global
//! - `Number(x)` / `String(x)` / `Boolean(x)` callable
//!   coercion (NOT `new` — wrapper-object form deferred);
//!   spec §21.1.1 / §22.1.1 / §20.3.1. Per-input type
//!   dispatch covers Number / Boolean / Null / Undefined /
//!   String / Any / Array / Struct / ClassRef (String also
//!   takes Symbol and Function).
//!   Trailing args silently dropped per generic policy.
//! - `BigInt(value)` callable ctor (V3-03); arg type
//!   dispatched (bigint clone / string from_str / number
//!   from_number). Trailing args dropped.
//! - `Symbol(desc?)` ctor (T-13.a); optional String desc;
//!   missing → NULL pointer at runtime, prints "Symbol()".
//!   Trailing args dropped.
//!
//! Returns `Some(Ok(_))` on match success, `Some(Err(_))` on
//! arg shape mismatch within a matched ctor, `None` when
//! none of the 4 names match.

use crate::ast::{Ast, Expr, ExprId};
use crate::check::{Checker, Type};
use crate::check_type_of_ident::host_names;

pub(crate) fn try_match(
    checker: &mut Checker,
    ast: &Ast,
    (call, callee): (ExprId, &ExprId),
    args: &[ExprId],
) -> Option<Result<Type, String>> {
    // `fetch` the injection left free (`ast::injected_globals`): on a
    // profile without the host global the call is refused, or throws
    // where JavaScript would; otherwise it answers the native response
    if let Expr::Ident(n) = ast.get_expr(*callee)
        && n == "fetch"
    {
        // a program's own `fetch` binding is not the host's, and a
        // written global property is read off the global object: both
        // take the ordinary call of whatever the name holds
        let own = checker.lookup(n).is_some()
            || checker.globals.contains_key(n.as_str())
            || checker.hoisted_closure_lets.contains_key(n.as_str())
            || crate::ast::toplevel_binds(ast, n);
        if own || checker.proto_shadow.writes_global(n) {
            return None;
        }
        if let Some(e) = host_names::unavailable_error(n, ast, *callee) {
            if !host_names::unresolvable_in_javascript(ast, *callee) {
                return Some(Err(e));
            }
            // §13.3.6.1 — the callee's GetValue throws before any
            // argument is evaluated; the lowering's undeclared-callee
            // lane reads it first
            checker.undeclared_reads.insert(*callee, n.clone());
            for a in args {
                if let Err(e) = checker.type_of(ast, *a) {
                    return Some(Err(e));
                }
            }
            return Some(Ok(Type::Any));
        }
        // the host `fetch` left free by the injection: the native
        // response cell (`ast::injected_globals` says when)
        if args.len() != 1 {
            return Some(Err(format!(
                "fetch(url) expects 1 string arg, got {}",
                args.len()
            )));
        }
        let url_ty = match checker.type_of(ast, args[0]) {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        if !matches!(url_ty, Type::String) {
            // the input converts as the value `fetch` converts it: the
            // hand-over asks for the injected helper that takes `any`,
            // and the driver compiles again with it
            use crate::ast::injected_globals::fetch_direct::FetchRead;
            checker.fetch_arg_reads.insert((call, FetchRead::AnyInput));
        }
        return Some(Ok(Type::Promise(Box::new(Type::Object("Response")))));
    }
    if let Expr::Ident(n) = ast.get_expr(*callee)
        && (n == "Number" || n == "String" || n == "Boolean")
    {
        return try_primitive_coercion_ctor(checker, ast, n, args);
    }
    /* V3-03 — `BigInt(value)` callable ctor. One required
     * arg, type-dispatched by ssa_lower:
     *   bigint  → clone
     *   string  → from_str (auto-radix from prefix)
     *   number  → from_number (RangeError on non-integer
     *             / non-finite)
     * Type::Any is deferred (Any-tagged dispatch lands
     * with the test262 push). */
    if let Expr::Ident(n) = ast.get_expr(*callee)
        && n == "BigInt"
    {
        if args.is_empty() {
            return Some(Err("BigInt(value) expects exactly 1 arg, got 0".to_string()));
        }
        let arg_ty = match checker.type_of(ast, args[0]) {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        if !matches!(
            arg_ty,
            Type::BigInt | Type::String | Type::Number | Type::Any
        ) {
            return Some(Err(format!(
                "BigInt(value) — value must be bigint / string / number, got {arg_ty:?}"
            )));
        }
        // S308 — typecheck-and-drop trailing args[1..] per ES
        // §21.2.1 trailing-arg ignore. Spec coerces only args[0];
        // ssa_lower mirror at ~16022 reads only args[0] so
        // args[1..] dropped at lower-time without further
        // change. Mirror requires lower-and-drop in SSA.
        for &a in args.iter().skip(1) {
            if let Err(e) = checker.type_of(ast, a) {
                return Some(Err(e));
            }
        }
        return Some(Ok(Type::BigInt));
    }
    // T-13.a (v0.4.0) — `Symbol(desc?)` constructor call.
    // Returns Type::Symbol. Optional desc; missing (or `undefined`)
    // desc = NULL pointer at runtime, prints `Symbol()`.
    //
    // §20.4.1.1 step 3 is `descString = ? ToString(description)`, so
    // EVERY value shape is legal here — `Symbol(1)` is the description
    // "1". The shape that does fail (a Symbol description) fails
    // because ToString throws, which is a catchable runtime TypeError,
    // not a compile-time reject: `assert.throws(TypeError, () =>
    // Symbol(sym))` is the test262 spelling and it needs the program
    // to compile. So no static gate — only the operand's own typing
    // errors propagate; the lowerer runs the ToString.
    if let Expr::Ident(n) = ast.get_expr(*callee)
        && n == "Symbol"
    {
        if !args.is_empty()
            && let Err(e) = checker.type_of(ast, args[0])
        {
            return Some(Err(e));
        }
        // S308 — typecheck-and-drop trailing args[1..] per ES
        // §20.4.1 trailing-arg ignore (Symbol(desc, ...trailing)
        // — only desc is read; trailing dropped).
        for &a in args.iter().skip(1) {
            if let Err(e) = checker.type_of(ast, a) {
                return Some(Err(e));
            }
        }
        return Some(Ok(Type::Symbol));
    }
    // RFC 20260716 刀 4 — `Object(v)` callable coercion (ES
    // §20.1.1.1 + ToObject §7.1.18). Any arg type is legal:
    // primitives mint a fresh wrapper, heap objects identity,
    // null/undef fresh `{}`. Static result type is Any — the
    // per-input choice can't be tightened without a per-arg
    // switch on the runtime side (Type::Any is what the
    // Number/String/BooleanWrapper checker returns anyway).
    if let Expr::Ident(n) = ast.get_expr(*callee)
        && n == "Object"
    {
        for &a in args.iter() {
            if let Err(e) = checker.type_of(ast, a) {
                return Some(Err(e));
            }
        }
        return Some(Ok(Type::Any));
    }
    None
}

/// V3-18 m1.h.8 — `Number(x)` / `String(x)` / `Boolean(x)` callable
/// coercion (NOT `new` — that's the wrapper-object form, deferred).
/// Spec §21.1.1 Number(value), §22.1.1 String(value), §20.3.1
/// Boolean(value): unconditionally coerce to the named primitive type.
/// ssa_lower's per-input dispatch covers Number+Bool+Null (and String
/// for the String() case); other arg types panic — String/Object →
/// Number ToString-then-parse path lands with the m1.h.9 wedge.
///
/// S251 — Number/String/Boolean(value, ...trailing) per ES §21.1.1 /
/// §22.1.1 / §20.3.1 trailing-arg ignore. Spec coerces only args[0];
/// tora silent-drops trailing per generic trailing-arg-ignore policy.
/// SSA-emit reads args[0] (or empty), so args[1..] dropped at
/// lower-time without further change.
fn try_primitive_coercion_ctor(
    checker: &mut Checker,
    ast: &Ast,
    n: &str,
    args: &[ExprId],
) -> Option<Result<Type, String>> {
    let result_ty = match n {
        "Number" => Type::Number,
        "String" => Type::String,
        "Boolean" => Type::Boolean,
        _ => unreachable!(),
    };
    for &arg in args.iter().skip(1) {
        if let Err(e) = checker.type_of(ast, arg) {
            return Some(Err(e));
        }
    }
    if let Some(a) = args.first() {
        let arg_ty = match checker.type_of(ast, *a) {
            Ok(t) => t,
            Err(e) => return Some(Err(e)),
        };
        let ok = coercion_ctor_admits(n, &arg_ty);
        if !ok {
            return Some(Err(format!(
                "{n}({arg_ty:?}) coercion not yet supported (V3-18 m1.h.9 follow-up)"
            )));
        }
    }
    Some(Ok(result_ty))
}

/// Which argument types the callable `Number(x)` / `String(x)` /
/// `Boolean(x)` admit. `new Number(x)` / `new String(x)` ask the same
/// question (§21.1.1.1 / §22.1.1.1 run the same ToNumeric / ToString on
/// the argument), so the list exists once.
pub(crate) fn coercion_ctor_admits(n: &str, arg_ty: &Type) -> bool {
    match n {
        "Boolean" => true,
        // P1.5 — Number(undefined) === NaN per spec §7.1.4.
        // String(undefined) === "undefined" per §7.1.17.
        // S172 — Number(Array<T>) routes through ToPrimitive("string") =
        // arr.join(",") then ToNumber(String) (bun parity: Number([]) === 0,
        // Number([1]) === 1, Number([1,2]) === NaN).
        "Number" => matches!(
            arg_ty,
            Type::Number
            | Type::Boolean
            | Type::Null
            | Type::Undefined
            | Type::String
            | Type::Any
            | Type::Array(_)
            // §7.1.4 step 8 — an object answers whatever
            // OrdinaryToPrimitive(number) does: its own
            // `valueOf` when it has one, NaN otherwise. The
            // String arm beside this one has admitted both
            // shapes for as long as it has run them.
            | Type::Struct(_)
            | Type::ClassRef(_)
            // §7.1.4 takes every value, and both faces of a
            // `T | undefined` are already on this list — the
            // T, and Undefined itself, which answers NaN.
            // Refusing the union refused the spelling that
            // needs the call most: `Number(q)` on a possibly
            // absent q is how you ask for NaN instead of a
            // crash. The `String` arm below admitted it in an
            // earlier rotation and this one was left behind.
            | Type::Nullable(_, _)
            // §21.1.1.1 step 3 — the explicit Number() call
            // is the one legal BigInt→Number conversion
            // (𝔽(ℝ(value))); implicit ToNumber keeps
            // throwing.
            | Type::BigInt
            // §7.1.4 step 8 again — the heap cells run the
            // same OrdinaryToPrimitive(number) ladder the
            // Struct arm above runs. A Date answers its
            // timestamp through `valueOf`; the rest fall to
            // `toString` and NaN. Same ten as the `String`
            // arm below, minus nothing.
            | Type::RegExp
            | Type::Map(..)
            | Type::Set
            | Type::WeakMap
            | Type::WeakSet
            | Type::WeakRef
            | Type::MapIter(..)
            | Type::ArrIter
            | Type::Date
            | Type::Promise(_)
        ),
        // S137 — `String(arr)` routes to arr_join (ES §22.1.3.30 same path
        // as `arr.toString`); `String(struct)` is the generic Object
        // `[object Object]` per §20.1.4.4. Generic dynobj branch lands when
        // the dynobj-toString substrate ships.
        // rotation 141 — Symbol admitted: §22.1.1 step 1.a, the explicit
        // String() call is the one legal Symbol stringify position
        // (SymbolDescriptiveString).
        // RFC 20260719-fn-tostring-source B5 — Function admitted:
        // ToString(fn) = its toString() = the type-erased source
        // (fn_source_str kernel; the template-substitution String() wrap
        // rides this).
        "String" => matches!(
            arg_ty,
            Type::Number
            | Type::Boolean
            | Type::Null
            | Type::Undefined
            | Type::String
            | Type::Any
            | Type::Array(_)
            | Type::Struct(_)
            | Type::Symbol
            | Type::Function(..)
            // A class instance is an ordinary object here:
            // §7.1.17 runs OrdinaryToPrimitive, which finds
            // the class's own `toString` when it declares one
            // and Object.prototype's otherwise. The any lane
            // already answered both; only the typed spelling
            // was turned away.
            | Type::ClassRef(_)
            // §22.1.1.1 takes ANY value, and both faces of a
            // `T | null` are already on this list — the T,
            // and Null itself. Refusing the union refused the
            // one spelling that needs the call most:
            // `String(q)` on a possibly-null q is how you ask
            // for "null" instead of a crash.
            | Type::Nullable(_, _)
            // §7.1.17 takes every value, and the any lane
            // already answered these four off the same
            // kernel: "10" for a BigInt, "[object Map]" /
            // "[object Set]", the source text of a RegExp.
            // Only the typed spelling was turned away, so
            // `String(10n)` was a compile error while
            // `String(10n as any)` was not.
            | Type::BigInt
            | Type::Map(..)
            | Type::Set
            | Type::RegExp
            // Same sentence, the rest of the heap cells: the
            // kernel reads the header tag, so a Date answers
            // its date string and the weak pair / the two
            // iterators / a Promise answer §20.1.4.4. Adding
            // four of them in one rotation and stopping is
            // how a list like this stays half-written.
            | Type::Date
            | Type::WeakMap
            | Type::WeakSet
            | Type::WeakRef
            | Type::MapIter(..)
            | Type::ArrIter
            | Type::Promise(_)
        ),
        _ => false,
    }
}
