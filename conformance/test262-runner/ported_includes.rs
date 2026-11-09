//! Which stock harness includes the typed harness ports, and which
//! top-level names each port defines.

pub(crate) const PORTED_INCLUDES: &[&str] = &[
    "compareArray.js",
    "dateConstants.js",
    "propertyHelper.js",
    "decimalToHexString.js",
    "nans.js",
    "promiseHelper.js",
    "regExpUtils.js",
    "tcoHelper.js",
    // S-NEW 刀 3 — real `isConstructor`, once `__t262_isConstructor`
    // stopped being a stub that answered true to everything.
    "isConstructor.js",
    // 2026-07-30 — real `__t262_asyncTest` + `__t262_throwsAsync`
    // (constructor comparison kept, see the harness port note).
    "asyncHelpers.js",
    // 2026-08-11 — real global object: the stock body's
    // `Function("return this;")()` runs on tr and answers the G2
    // globalThis singleton, so the port returns it directly.
    "fnGlobalObject.js",
    // 2026-08-12 — real NativeFunction-grammar validator
    // (ASCII-narrowed identifier classes; builtin names are
    // ASCII, non-ASCII fails loud).
    "nativeFunctionMatcher.js",
    // 2026-08-19 — real structural equality (`__t262_deCompare`
    // chain: optionality → primitive → object with cycle cache);
    // the stock lazy-template format() is a depth-capped renderer
    // (failure-message only, bun runs the same port).
    "deepEqual.js",
    // 2026-08-23 — real `allowProxyTraps` (RFC
    // 20260823-proxy-substrate 刀 7): a full 14-trap handler
    // whose unspecified traps throw Test262Error naming
    // themselves, so a case asserts "this must not reach the
    // handler" by leaving the trap out.
    "proxyTrapsHelper.js",
    // 2026-08-23 — real typed-array test driver (RFC
    // 20260823-typedarray-substrate 刀 6). The single largest
    // unported gate in the suite: 2064 cases sat behind it.
    "testTypedArray.js",
    // 2026-08-23 — `$DETACHBUFFER` over §25.1.6.7 `transfer`
    // rather than a host hook: `transfer` empties its receiver,
    // which is the whole job, and both engines have it.
    "detachArrayBuffer.js",
    // 2026-08-23 — resizable-buffer helper constants/functions,
    // now that the TypedArray subclasses it builds
    // (`class My… extends …`) construct for real. The stock
    // `new Function('return class …')` capability probe becomes
    // three static class declarations in the port.
    "resizableArrayBufferUtils.js",
    // 2026-09-08 — `assert.compareIterator`: the rewrite table
    // had pointed at `__t262_compareIterator` all along, only the
    // body was missing.
    "compareIterator.js",
    // 2026-09-08 — sm's `assertThrowsValue`, a same-name
    // top-level definition (the decimalToHexString family's
    // shape). It compares the thrown VALUE, not its constructor,
    // which is the whole reason the sm suite reaches for it.
    "sm/assertThrowsValue.js",
    // 2026-09-08 — sm's Math shell: `assertNear` plus the two
    // epsilon constants. Ported faithfully, self-checks included
    // — the helper's whole value is that it compares by
    // representable-values-apart rather than by an absolute
    // epsilon, so a loosened port would answer a different
    // question than the cases ask.
    "sm/non262-Math-shell.js",
    // 2026-11-10 — the stock body; the `__t262_*` rewrite already
    // pointed every call site at it.
    "assertRelativeDateMs.js",
    // 2026-11-10 — Iterator.zip / zipKeyed drivers, every
    // property-attribute check kept.
    "iteratorZipUtils.js",
    // 2026-11-10 — the stock `new Function("return " + source)`
    // evaluator becomes a switch over the table's source strings,
    // still inside the try/catch that leaves a failing entry
    // undefined.
    "wellKnownIntrinsicObjects.js",
];

// Names defined BY an includable harness file: selectable only
// when the case's frontmatter declared that include (see
// `minimal_for`'s gate).
// `$262` is part of the detachArrayBuffer.js port — and its lead
// comment spells `$DETACHBUFFER`, so leaving it selectable would
// drag the gated segment back in through the dep closure.
pub(crate) const INCLUDE_DEFINES: &[(&str, &[&str])] = &[
    ("detachArrayBuffer.js", &["$DETACHBUFFER", "$262"]),
    ("assertRelativeDateMs.js", &["__t262_assertRelativeDateMs"]),
    // sm/non262-generators-shell.js defines its own
    // `assertIteratorResult`; only a zip case may get this one.
    (
        "iteratorZipUtils.js",
        &[
            "assertIteratorResult",
            "assertIsPackedArray",
            "_assertIsNullProtoMutableObject",
            "assertZipped",
            "assertZippedKeyed",
            "forEachSequenceCombination",
            "forEachSequenceCombinationKeyed",
        ],
    ),
    (
        "wellKnownIntrinsicObjects.js",
        &[
            "__t262_wkioEval",
            "WellKnownIntrinsicObjects",
            "getWellKnownIntrinsicObject",
        ],
    ),
];
