//! The callee names `scan_ident_callee` cannot follow through the fixed
//! point because no FnDecl answers to them: the builtin globals whose
//! kernels raise on their own, and the synthetic kernels the desugars
//! mint. Each lowering checks for a pending throw right after the
//! call, so a fn whose only raise is one of these must count as
//! may-throw, or a caller that calls it statically prunes its check.

use crate::ast::ExprId;
use crate::ast_throw_info::Scan;

/// A builtin global the lowering lowers in place whose kernel can raise
/// for these arguments.
pub(super) fn builtin_global_raises(sc: &Scan<'_>, name: &str, args: &[ExprId]) -> bool {
    // `BigInt(x)` throws a real RangeError on a
    // non-integer / non-finite argument (runtime_bigint.c →
    // __torajs_throw_range_error). Conservatively flag every
    // BigInt() call as may-throw: such calls are rare and
    // never hot-path, so the over-approximation costs at
    // most one cold-path throw-check while guaranteeing the
    // RangeError can't be silently swallowed across a fn
    // boundary. `BigInt` is a global ctor, not user-named,
    // so it never enters `out` (called user-fn names).
    if name == "BigInt" {
        return true;
    }
    // §19.2.6 — the URI kernels raise URIError on a
    // malformed input (lone surrogate / bad escape run).
    // Same conservative posture as BigInt: never hot-path,
    // one cold throw-check buys "never silently swallowed".
    if matches!(
        name,
        "encodeURI" | "encodeURIComponent" | "decodeURI" | "decodeURIComponent"
    ) {
        return true;
    }
    // `Number(x)` / `String(x)` over an Any/object argument
    // run OrdinaryToPrimitive at runtime, which records a
    // pending TypeError when both toString/valueOf answer
    // objects (§7.1.4 / §7.1.17) or when a user hook throws.
    // Primitive-typed args take never-throwing typed lanes,
    // so gate on the arg's static type to keep hot numeric
    // code out of `may_throw` (an unknown type flags
    // conservatively — a miss is a silent swallow, a false
    // positive is one cold throw-check).
    // The other globals lowered in place that coerce their argument
    // the same way: `parseInt` (and its radix, §19.2.5), `parseFloat`,
    // `isNaN`, `isFinite`, `escape`, `unescape` (ToString / ToNumber)
    // and `Symbol(d)` (ToString, which also refuses a Symbol). A fn
    // whose only raise was `parseInt(x)` over an object whose
    // `toString` throws was judged never-throwing, and the RangeError
    // escaped its caller's `try`.
    let coerced = match name {
        "parseInt" => 2,
        "Number" | "String" | "Symbol" | "parseFloat" | "isNaN" | "isFinite" | "escape"
        | "unescape" => 1,
        _ => 0,
    };
    if args.iter().take(coerced).any(|a| {
        !matches!(
            sc.expr_types.get(a),
            Some(
                crate::check::Type::Number
                    | crate::check::Type::String
                    | crate::check::Type::Boolean
            )
        )
    }) {
        return true;
    }
    false
}

/// A synthetic kernel a desugar mints, which may leave a pending throw.
pub(super) fn synthetic_kernel_raises(name: &str, args: &[ExprId]) -> bool {
    // The
    // no-super ReferenceError raiser the class desugar
    // appends to super-less derived ctors records a pending
    // throw; without this bit the ctor (and its factory /
    // `new` site) is judged never-throwing and the pending
    // throw is silently stranded.
    // So does an exotic subclass's `super(v)` kernel (the builtin ctor's checks).
    // The dead-zone raiser always records one.
    if name == "__torajs_this_binding_throw"
        || name == crate::ast::dflt_param_tdz::TDZ_RAISE
        || name.contains("_subclass_super")
    {
        return true;
    }
    // §10.2.2 step 13.c:
    // the pick records a TypeError when a DERIVED constructor
    // answers a non-object. Without this bit the ctor, its
    // factory and the `new` site are all judged
    // never-throwing, and the factory's own throw path
    // (`ret 0`) hands the caller a zero that reads back as an
    // unknown any tag while the `catch` never runs.
    if name == "__torajs_ctor_ret_value" {
        return true;
    }
    // The injected Error ctor's body kernel runs ToString(message), the
    // prototype's `name` read and the `options.cause` [[Get]], any of
    // which can raise (a Symbol message is the §7.1.17 TypeError).
    if name == "__torajs_error_ctor_init" {
        return true;
    }
    // §10.4.4.6 step 21 — the strict `arguments.callee`
    // thrower the arguments desugar mints (read / write /
    // delete positions) ALWAYS records a TypeError; without
    // this bit a fn whose only throw source is a callee
    // touch is judged never-throwing, the caller prunes its
    // check, and the pending throw strands into the next
    // read (the S10.6_A3_T4 SIGSEGV).
    if name == "__torajs_arguments_callee" {
        return true;
    }
    // The injected `crypto` object's kernels record a TypeError (an
    // argument that is no ArrayBufferView, the entropy source failing).
    // Without this bit the method around them is judged never-throwing
    // and the caller's `catch` misses the throw.
    if name == crate::ssa_lower_call_class_synth::crypto::RANDOM_FILL
        || name == crate::ssa_lower_call_class_synth::crypto::RANDOM_UUID
    {
        return true;
    }
    // The injected `URL` class's parse kernel records its TypeErrors (an
    // input that is not a URL, a domain the parser cannot decide).
    if crate::ssa_lower_call_class_synth::url::raises(name) {
        return true;
    }
    // the text codec classes' kernels record a TypeError (no
    // Uint8Array / BufferSource, a fatal decoder's ill-formed input)
    if crate::ssa_lower_call_class_synth::text_codec::raises(name) {
        return true;
    }
    // `crypto.subtle.digest`'s kernel records a TypeError for data that
    // is no BufferSource; the injected method turns it into a rejection
    if crate::ssa_lower_call_class_synth::subtle::raises(name) {
        return true;
    }
    // the compression stream kernels record a TypeError for a chunk that
    // is no BufferSource and for malformed compressed data
    if crate::ssa_lower_call_class_synth::flate::raises(name) {
        return true;
    }
    // The parser's synthetic relational calls
    // throw: `in` records a §13.10.1 step-5 TypeError on a
    // non-Object rhs, and the `#x in o` brand check does the
    // same. Without this bit a fn whose ONLY throw source is
    // a bare `return #x in o` is judged never-throwing, the
    // caller prunes its check, and the pending throw strands
    // — poisoning the NEXT checked call into a bogus early
    // return (probe answered `false` for a receiver that
    // carries the field).
    if name == "__torajs_in_op" || name == "__torajs_priv_in_op" {
        return true;
    }
    // The private brand kernels the class desugar mints raise a
    // TypeError: the check when the receiver has no such element yet
    // (§7.3.31, a base constructor reaching a subclass method before
    // `super()` returned), the install on a second add (§7.3.33).
    // Without this bit a method whose only raise is `this.#m()` is
    // judged never-throwing and a caller that calls it statically
    // drops the pending throw.
    if name == crate::ast::private_brand::CHECK || name == crate::ast::private_brand::INSTALL {
        return true;
    }
    // The SuperProperty kernels (`super[k]`, `super[k] = v`,
    // `super[k](…)`, `super[k]++`) and the two any-world operand kernels
    // that share their lowering. A static method whose only raise was
    // `super[k]()` on a missing key was judged never-throwing, and the
    // TypeError escaped the `try` around `B.m(k)`.
    if crate::ssa_lower_call_super_prop::is_kernel(name)
        || name == crate::ast::private_brand::PUBLIC_FIELD_DEFINE
    {
        return true;
    }
    // `super.m()` resolved on a builtin prototype: the re-dispatch
    // raises the not-a-function TypeError for a name the builtin lacks,
    // and whatever the builtin method raises. A method whose only raise
    // was that call was judged never-throwing, so `this.m()` from a
    // sibling method ran on past it.
    if name.starts_with(crate::ssa_lower_call_super_builtin::PREFIX) {
        return true;
    }
    // A Script inside
    // a function: its preflight kernels record §16.1.7's
    // SyntaxError / TypeError and its declare kernels the
    // DefinePropertyOrThrow one. Without this bit the
    // synthesized `__script_<id>` is judged never-throwing,
    // every caller prunes its check, and the refusal strands
    // (probe: `try { v() } catch` printed nothing, exit 0).
    if crate::check_type_of_call_script_decl::is_script_decl_synthetic(name, args.len()) {
        return true;
    }
    false
}
