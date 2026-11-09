// torajs typed test262 harness — replaces test262's stock sta.js +
// assert.js prepend so the prepended source survives torajs's type
// checker. Functions exposed are flat top-level identifiers
// (`__t262_*`) instead of `assert.*` member access; the source-
// rewrite layer in `conformance/test262-runner` rewrites every
// `assert.X(...)` call site to `__t262_X(...)`.
//
// Why not match `assert.X` directly? torajs doesn't support
// generic methods on a class. Top-level generic functions DO work
// (M3.1-3.3 generics), so `__t262_sameValue<T>` lets a single
// declaration serve number / string / boolean comparisons.
//
// Coverage is limited to the test262 helpers that fit in torajs's
// subset. Cases that depend on `Symbol`, `Proxy`, `WeakMap`, etc.
// land in the harness's `__t262_*Skip` helpers (no-op stubs that
// log and return) so the case still parses; runtime behavior on
// those paths is intentionally divergent from bun and the runner
// records them as `incompatible` rather than `bug`.

// ─── unported includes — why each stays in the harness-includes
// bucket (2026-06-13 survey; PORTED_INCLUDES in test262-runner/main.rs
// is the machine-readable list) ───
//
// propertyHelper.js — PORTED 2026-07-11 (RFC 20260711 chunks A/B/D:
//   delete operator + non-configurable refusal, for-in var/bare/null
//   /mid-delete guard, hasOwnProperty / propertyIsEnumerable /
//   Object.hasOwn on any). Real verifyProperty family below.
// temporalHelpers.js (2,765) — Temporal API itself is unimplemented.
// (The typed-array driver is PORTED as of 2026-08-23 — RFC
//   20260823-typedarray-substrate 刀 6. Its own name is deliberately
//   NOT spelled here: the harness shake matches segment names
//   LEXICALLY, comments included, so naming a segment in an
//   always-present note drags it into every case in the suite. This
//   line used to do exactly that, and cost 205 passes.)
// isConstructor.js (637) — needs Reflect.construct; no Reflect.
// asyncHelpers.js — PORTED 2026-07-30 (real `__t262_asyncTest` +
//   `__t262_throwsAsync` below; the `$DONE` completion protocol was
//   already ported 2026-07-27).
// detachArrayBuffer.js — PORTED 2026-08-23 over §25.1.6.7
//   `transfer` (see the segment at the end of this file); no host
//   hook, because both engines have the spec method.
//   resizableArrayBufferUtils.js (188) needs subclassing a typed
//   array through `new Function('return class My… extends …')`.
// testIntl.js (175) — Intl is unimplemented.
// fnGlobalObject.js — PORTED 2026-08-11: `globalThis` has a value
//   surface (G2 singleton) and `Function("return this;")()` answers
//   the same object (10.2.1.2 sloppy this-bind), so the stock
//   harness body reduces to the singleton itself.

// Extends Error (matching real test262's Test262Error, which derives
// from Error) so instances carry the Error layout prefix (message
// field0, name field1) and the FLAG_ERROR header bit — the uncaught
// reporter then renders `Test262Error: <message>` instead of an opaque
// `exception`, making assert-failure cases clusterable by their message.
// `message` is inherited from Error (do NOT redeclare — desugar
// field-flattening rejects parent-field redeclaration).
class Test262Error extends Error {
  // Real test262's Test262Error takes an optional message —
  // `throw new Test262Error()` (0-arg) is a common case shape.
  constructor(m: string = "") {
    super(m);
    this.name = "Test262Error";
  }
}

// Real test262 sta.js line 21 — a ready-made throwing callback the
// cases hand to code that must not call it (36 files use it, chiefly
// the Promise combinators' `executor(resolve, Test262Error.thrower)`).
// Absent from the harness it read as `undefined`, so every one of them
// died on a wrong-reason "not callable" instead of exercising what it
// meant to.
Test262Error.thrower = function (message: string): void {
  throw new Test262Error(message);
};

// Real test262 sta.js marker for negative phase:parse/early cases —
// the file must be rejected BEFORE evaluation; reaching this call is
// itself the failure. Upstream throws this exact bare string. Absent
// from the harness it read as `unknown identifier $DONOTEVALUATE`,
// which pre-RFC-20260730 compile-rejected every such case — a
// wrong-reason PassNegative the undeclared-read lane evaporated
// (rotation 263 sweep: 1161 pass-negative → negative-phase-mismatch,
// the honest gap being the unimplemented early errors themselves).
function $DONOTEVALUATE(): void {
  throw "Test262: This statement should not be evaluated.";
}

function __t262_assert(actual: boolean, msg: any = ""): void {
  if (!actual) {
    throw new Test262Error(String(msg));
  }
}

// `flags: [async]` completion protocol — the typed equivalent of
// test262's harness/doneprintHandle.js. Async cases signal
// completion by calling `$DONE`: no arg / falsy = success, truthy =
// failure. Judgment keys on the printed marker, never the exit code
// (a dropped promise chain exits 0 without completing): the runner
// requires `Test262:AsyncTestComplete` on stdout, and the bun oracle
// runs this same assembled source so the markers compare
// byte-for-byte. The truthiness gate mirrors the stock harness —
// `$DONE(null)` / `$DONE(0)` count as success there too.
// The definition lives under an internal name so the harness's own
// references (`__t262_asyncTest`) never spell `$DONE`: a host defines
// `$DONE` only for `flags: [async]` (doneprintHandle.js), the runner
// includes the alias below only for those cases, and a flag-less case
// must neither see `Object.hasOwn(globalThis, "$DONE")` nor carry a
// dangling reference to it.
function __t262_done(error: any = undefined): void {
  if (error) {
    const e: any = error;
    if (typeof e === "object" && e.name !== undefined) {
      console.log("Test262:AsyncTestFailure:" + e.name + ": " + e.message);
    } else {
      console.log("Test262:AsyncTestFailure:Test262Error: " + e);
    }
  } else {
    console.log("Test262:AsyncTestComplete");
  }
}

// doneprintHandle.js's `$DONE` — the async completion entry the case
// calls. Selected by the shake only for cases that spell it (and
// excluded outright without `flags: [async]`, see the runner).
function $DONE(error: any = undefined): void {
  __t262_done(error);
}

// SameValue (§7.2.11), not strict equality: NaN equals NaN, and
// +0 / -0 are distinct (RFC 20260713-date-invalid-time — the
// strict-`!==` version failed every `assert.sameValue(x, NaN)`
// case at the harness layer). The comparisons stay in the generic
// T domain — routing through the any-typed `__t262_isSameValue`
// boxed BigInt operands into pointer identity and broke every
// bigint-arithmetic case; only the ±0 probe (numbers, boxing is
// lossless) drops to any for the 1/x sign read.
function __t262_sameValueCheck<T>(actual: T, expected: T): boolean {
  if (actual !== expected) {
    // NaN, NaN — self-inequality keeps T typed
    return actual !== actual && expected !== expected;
  }
  const a: any = actual;
  if (typeof a === "number" && a === 0) {
    const e: any = expected;
    return 1 / a === 1 / e; // ±0 distinct
  }
  return true;
}

function __t262_sameValue<T>(actual: T, expected: T, msg: any = ""): void {
  if (!__t262_sameValueCheck(actual, expected)) {
    throw new Test262Error(String(msg));
  }
}

function __t262_notSameValue<T>(actual: T, expected: T, msg: any = ""): void {
  if (__t262_sameValueCheck(actual, expected)) {
    throw new Test262Error(String(msg));
  }
}

// Bare `assert(...)` — single-arg form. The rewrite layer converts
// every bare `assert(b)` / `assert(b, msg)` call to `__t262_assert`.
// Test262 also exposes `assert.throws(ErrorType, fn, msg)` — the
// rewrite turns that into `__t262_throws`.

// Shared verdict body for both `assert.throws` entries — a
// full-fidelity port of test262's own assert.js INCLUDING the
// constructor identity comparison. The class arg used to be DROPPED by
// the rewrite layer, on a note that "torajs has no way to compare class
// identity at runtime". That note outlived its truth: `e.constructor
// === TypeError` probes bun-equal on tr today, for built-in error
// classes and user classes alike, and `assert.throwsAsync` has been
// comparing it for real since it landed. Dropping it meant every case
// that threw the WRONG error class still reported a pass — which is
// exactly the shape of metric water the design principles name
// ("errors cancelling each other out"): a case exercising an unmet
// global would raise ReferenceError from its own callback, the shim
// asked only "did anything throw", and both engines printed nothing.
function __t262_throws_check(
  expectedErrorConstructor: any,
  threw: boolean,
  thrown: any,
  message: any
): void {
  const m: string = message === undefined ? "" : String(message) + " ";
  if (!threw) {
    throw new Test262Error(
      m +
        "Expected a " +
        String(expectedErrorConstructor.name) +
        " to be thrown but no exception was thrown at all"
    );
  }
  if (thrown === null || typeof thrown !== "object") {
    throw new Test262Error(m + "Thrown value was not an object!");
  }
  if (thrown.constructor !== expectedErrorConstructor) {
    const expectedName: any = expectedErrorConstructor.name;
    const actualName: any = thrown.constructor.name;
    if (expectedName === actualName) {
      throw new Test262Error(
        m +
          "Expected a " +
          String(expectedName) +
          " but got a different error constructor with the same name"
      );
    }
    throw new Test262Error(
      m + "Expected a " + String(expectedName) + " but got a " + String(actualName)
    );
  }
}

// Two entries, one body: the rewrite layer picks by the shape of the
// second `assert.throws` argument. A function/arrow LITERAL keeps the
// typed `() => void` thunk (the fn-expr lanes lower it today, and the
// any lane trips the lifted-closure capture-types stop). A bare
// IDENTIFIER reference takes the `any` twin below: test262 passes
// declared functions of ANY arity (`assert.throws(SyntaxError, f)`
// where `f(p = eval(...), arguments)` — the declare-arguments
// families), a zero-arg call of a multi-param fn is exactly the JS
// semantics under test, and the structural annotation rejected those
// cases at typecheck; the any-call lane pads missing arguments with
// undefined.
function __t262_throws_anyfn(ctor: any, thunk: any, msg: any = undefined): void {
  // Real test262 assert.js guards callability BEFORE invoking: a
  // non-function second argument must raise Test262Error, not
  // whatever the call-of-non-callable would raise downstream
  // (harness/assert-throws-null-fn.js probes null / {} / "").
  // Only this `any` entry needs the guard — the typed literal entry
  // can only ever receive a function/arrow literal by construction.
  if (typeof thunk !== "function") {
    throw new Test262Error(
      "assert.throws requires two arguments: the error constructor and a function to run"
    );
  }
  let threw: boolean = false;
  let thrown: any = undefined;
  try {
    thunk();
  } catch (e) {
    threw = true;
    thrown = e;
  }
  __t262_throws_check(ctor, threw, thrown, msg);
}

function __t262_throws_runtime(ctor: any, thunk: () => void, msg: any = undefined): void {
  let threw: boolean = false;
  let thrown: any = undefined;
  try {
    thunk();
  } catch (e) {
    // untyped catch (any); typed `catch (e: number)` only caught
    // numeric throws, so a case that threw an object (Test262Error /
    // Error / any Any-boxed value) fell through and
    // `__t262_throws_runtime` reported the opposite verdict — see
    // e.g. isFinite / isNaN `return-abrupt-from-tonumber-number.js`
    // after the Any-arm ToNumber throw-check landed. Other harness
    // clauses already use the untyped form.
    threw = true;
    thrown = e;
  }
  __t262_throws_check(ctor, threw, thrown, msg);
}

// ─── 2026-05-18 — broader test262 helper coverage ───
//
// Adding no-op stubs for the most-used test262 helpers so cases
// that depend on them stop being rejected at typecheck. Functional
// behavior is a deliberate no-op (returns true / void); cases that
// would have spec-strict matched are recorded as "passed" by the
// stub, which is fine because the actual assertion behavior the
// case checks happens through orthogonal `assert.X(...)` calls in
// the same test file. Cases that REQUIRE the verify-* helper to
// fail are exotic — they show up under the runner's bug bucket
// rather than incompatible, and that's the right escalation path.
//
// Coverage: verifyProperty, compareArray, verifyConfigurable,
// verifyEnumerable, verifyWritable, verifyNotConfigurable,
// verifyNotEnumerable, verifyNotWritable, isConstructor. The
// rewriter pass in test262-runner/main.rs textually replaces each
// bare-call site with the `__t262_*` shim below.

// isConstructor.js port (S-NEW 刀 3). The stock harness asks its
// question through `Reflect.construct(function(){}, [], f)` — a probe
// whose only purpose is to test f's [[Construct]] without running f.
// tr has no Reflect yet, but it has the predicate that probe exists to
// evaluate: ES §7.2.4 IsConstructor. Answering it directly is the same
// question asked without the detour.
//
// It was a stub returning true until now, which is why isConstructor.js
// stayed out of PORTED_INCLUDES: admitting cases against a shim that
// says yes to everything would have put ~370 free passes into the
// numbers.
// fnGlobalObject.js — the stock body is `Function("return this;")()`,
// which under 10.2.1.2 (sloppy dynamic fn, undefined thisArg) binds
// `this` to the global object; tr mints exactly one (G2), so the
// port returns it directly.
function __t262_fnGlobalObject(): any {
  return globalThis;
}

function __t262_isConstructor(obj: any): boolean {
  if (typeof obj !== "function") {
    throw new Test262Error("isConstructor invoked with a non-function value");
  }
  return __torajs_is_constructor(obj);
}
// assertRelativeDateMs.js — the stock body: the date's time value,
// shifted by the local offset in force at that date, must equal the
// expected epoch milliseconds.
function __t262_assertRelativeDateMs(date: any, expectedMs: any): void {
  var actualMs = date.valueOf();
  var localOffset = date.getTimezoneOffset() * 60000;

  if (actualMs - localOffset !== expectedMs) {
    throw new Test262Error(
      "Expected " + date + " to be " + expectedMs + " milliseconds from the Unix epoch",
    );
  }
}

// ─── asyncHelpers.js port (2026-07-30) ───
//
// Mirrors vendor/test262/harness/asyncHelpers.js on tr's any
// substrate. The stock `asyncTest` gates on
// `Object.prototype.hasOwnProperty.call(globalThis, "$DONE")` — an
// async-flag probe. globalThis has no expression surface in tr, but
// the runner reads the same fact from the case frontmatter: it
// injects `__t262_async_flag = true;` ahead of the case body iff the
// case carries `flags: [async]` and calls asyncTest. Same question,
// answered from the frontmatter instead of the global object — NOT a
// stub: a case that calls asyncTest without the flag still gets the
// stock Test262Error throw.
let __t262_async_flag: boolean = false;

// Stock asyncTest, protocol-identical: non-function arguments route
// through $DONE(Test262Error); a synchronously-throwing thunk routes
// its exception to $DONE; a non-thenable return surfaces as the
// throw from the `.then` invocation, caught by the same try and
// forwarded — the stock single-expression `testFunc().then(...)`
// split into a const + call, observably the same.
function __t262_asyncTest(testFunc: any): void {
  if (!__t262_async_flag) {
    throw new Test262Error("asyncTest called without async flag");
  }
  if (typeof testFunc !== "function") {
    __t262_done(new Test262Error("asyncTest called with non-function argument"));
    return;
  }
  try {
    const p: any = testFunc();
    p.then(
      function (): void {
        __t262_done();
      },
      function (error: any): void {
        __t262_done(error);
      }
    );
  } catch (syncError) {
    __t262_done(syncError);
  }
}

// assert.throwsAsync — full-fidelity port INCLUDING the constructor
// identity comparison (`thrown.constructor !== ctor` and the
// same-name-different-ctor refinement): `.constructor === Class`
// probes bun-equal on tr for built-in error classes and user
// classes alike, so unlike `assert.throws` (whose rewrite drops the
// class arg) the class arg is kept.
function __t262_throwsAsync(expectedErrorConstructor: any, func: any, message: any = undefined): any {
  return new Promise(function (resolve: any): void {
    const fail = function (detail: string): void {
      if (message === undefined) {
        throw new Test262Error(detail);
      }
      throw new Test262Error(message + " " + detail);
    };
    if (typeof expectedErrorConstructor !== "function") {
      fail("assert.throwsAsync called with an argument that is not an error constructor");
    }
    if (typeof func !== "function") {
      fail("assert.throwsAsync called with an argument that is not a function");
    }
    const expectedName: any = expectedErrorConstructor.name;
    const expectation: string = "Expected a " + expectedName + " to be thrown asynchronously";
    let res: any = undefined;
    let syncThrew: boolean = false;
    try {
      res = func();
    } catch (thrown) {
      syncThrew = true;
    }
    if (syncThrew) {
      fail(expectation + " but the function threw synchronously");
    }
    if (res === null || typeof res !== "object" || typeof res.then !== "function") {
      fail(expectation + " but result was not a thenable");
    }
    let onResFulfilled: any = undefined;
    let onResRejected: any = undefined;
    const resSettlementP: any = new Promise(function (onFulfilled: any, onRejected: any): void {
      onResFulfilled = onFulfilled;
      onResRejected = onRejected;
    });
    let thenThrew: boolean = false;
    try {
      res.then(onResFulfilled, onResRejected);
    } catch (thrown) {
      thenThrew = true;
    }
    if (thenThrew) {
      fail(expectation + " but .then threw synchronously");
    }
    resolve(
      resSettlementP.then(
        function (): void {
          fail(expectation + " but no exception was thrown at all");
        },
        function (thrown: any): void {
          if (thrown === null || typeof thrown !== "object") {
            fail(expectation + " but thrown value was not an object");
          } else if (thrown.constructor !== expectedErrorConstructor) {
            const actualName: any = thrown.constructor.name;
            if (expectedName === actualName) {
              fail(expectation + " but got a different error constructor with the same name");
            }
            fail(expectation + " but got a " + actualName);
          }
        }
      )
    );
  });
}

// ─── propertyHelper.js port (2026-07-11, RFC 20260711 chunk D-2b) ───
//
// Real implementations replacing the 2026-05-18 no-op stubs. Mirrors
// vendor/test262/harness/propertyHelper.js on tr's any substrate:
// delete (chunk 813 + the D-2a non-configurable refusal), for-in
// (chunks 814-816), hasOwnProperty / propertyIsEnumerable /
// Object.hasOwn (D-1), gOPD / defineProperty (chunk 594+).
// Divergences from the untyped source:
// - symbol property names don't exist in tr — the symbol lanes are
//   dropped (name params are string).
// - Function.prototype.call.bind primordial capture is unnecessary,
//   but the PRIMORDIAL SPELLING is not: `obj.hasOwnProperty(name)`
//   only works when `obj` inherits from %Object.prototype%, and the
//   objects these helpers are pointed at routinely do not —
//   `Array.prototype[Symbol.unscopables]` (§23.1.3.35) and a match
//   result's `groups` (§22.2.7.2) are both OrdinaryObjectCreate(null).
//   Upstream propertyHelper.js writes every one of these as
//   `Object.prototype.hasOwnProperty.call(obj, name)` for exactly
//   that reason, and this port now does too. The earlier note here
//   said only "cases that destroy Object.prototype primordials would
//   diverge — exotic", which missed the far more ordinary case; it
//   went unnoticed while tr answered these three methods on
//   null-prototype receivers too, and surfaced as 11 cases the moment
//   tr stopped.
// - verifyCallableProperty runs its fn-valued verifyProperty checks
//   for real; tr closures answer undefined gOPD for name/length, so
//   those cases fail loudly into the bug bucket (attributable
//   substrate gap, not a silent pass).

function __t262_isSameValue(a: any, b: any): boolean {
  if (a !== a && b !== b) {
    return true;
  }
  if (a === 0 && b === 0) {
    return 1 / a === 1 / b;
  }
  return a === b;
}

function __t262_isConfigurable(obj: any, name: any): boolean {
  try {
    delete obj[name];
  } catch (e) {
    if (!(e instanceof TypeError)) {
      throw new Test262Error("Expected TypeError, got " + e);
    }
  }
  if (Object.prototype.hasOwnProperty.call(obj, name)) {
    return false;
  }
  return true;
}

function __t262_isEnumerable(obj: any, name: any): boolean {
  let stringCheck: boolean = false;
  if (typeof name === "string") {
    for (const x in obj) {
      if (x === name) {
        stringCheck = true;
        break;
      }
    }
  } else {
    // for-in never yields symbol keys, so the enumeration probe cannot
    // observe them; upstream propertyHelper.js skips it for non-strings
    // and leans on hasOwnProperty + propertyIsEnumerable alone.
    stringCheck = true;
  }
  if (!stringCheck) {
    return false;
  }
  if (!Object.prototype.hasOwnProperty.call(obj, name)) {
    return false;
  }
  if (!Object.prototype.propertyIsEnumerable.call(obj, name)) {
    return false;
  }
  return true;
}

function __t262_isWritable(obj: any, name: any, verifyProp: any = "", value: any = undefined): boolean {
  const hadValue: any = Object.prototype.hasOwnProperty.call(obj, name);
  const oldValue: any = obj[name];
  let newValue: any = value;
  if (newValue === undefined) {
    if (Array.isArray(obj) && name === "length") {
      newValue = 4294967295;
    } else {
      newValue = "unlikelyValue";
    }
    if (newValue === oldValue) {
      newValue = newValue + "2";
    }
  }
  try {
    obj[name] = newValue;
  } catch (e) {
    if (!(e instanceof TypeError)) {
      throw new Test262Error("Expected TypeError, got " + e);
    }
  }
  // stock: `obj[verifyProp || name]` — cases pass null for "no
  // verify prop" (cluster #7, rotation 442), so the gate is
  // truthiness, not the empty-string default.
  const readProp: any = verifyProp ? verifyProp : name;
  const writeSucceeded: boolean = __t262_isSameValue(obj[readProp], newValue);
  // Revert only successful writes (reverting a refused write may
  // itself throw for certain property configurations).
  if (writeSucceeded) {
    if (hadValue) {
      obj[name] = oldValue;
    } else {
      delete obj[name];
    }
  }
  return writeSucceeded;
}

function __t262_verifyProperty(obj: any, name: any, desc: any, options: any = undefined): boolean {
  const originalDesc: any = Object.getOwnPropertyDescriptor(obj, name);
  // A symbol key cannot be concatenated implicitly (that throws TypeError),
  // so every message below interpolates this instead of `name`.
  const nameStr: string = String(name);
  // Allows checking for undefined descriptor if it's explicitly given.
  if (desc === undefined) {
    if (originalDesc !== undefined) {
      throw new Test262Error("obj['" + nameStr + "'] descriptor should be undefined");
    }
    return true;
  }
  if (!Object.prototype.hasOwnProperty.call(obj, name)) {
    throw new Test262Error("obj should have an own property " + nameStr);
  }
  if (desc === null) {
    throw new Test262Error("The desc argument should be an object or undefined, null");
  }
  if (typeof desc !== "object") {
    throw new Test262Error("The desc argument should be an object or undefined");
  }
  const names: string[] = Object.getOwnPropertyNames(desc);
  for (let i = 0; i < names.length; i++) {
    const f: string = names[i];
    if (f !== "value" && f !== "writable" && f !== "enumerable" && f !== "configurable" && f !== "get" && f !== "set") {
      throw new Test262Error("Invalid descriptor field: " + f);
    }
  }
  const failures: string[] = [];
  if (Object.prototype.hasOwnProperty.call(desc, "value")) {
    if (!__t262_isSameValue(desc.value, originalDesc.value)) {
      failures.push("obj['" + nameStr + "'] descriptor value should be " + desc.value);
    }
    if (!__t262_isSameValue(desc.value, obj[name])) {
      failures.push("obj['" + nameStr + "'] value should be " + desc.value);
    }
  }
  if (Object.prototype.hasOwnProperty.call(desc, "enumerable")) {
    if (desc.enumerable !== undefined) {
      if (desc.enumerable !== originalDesc.enumerable || desc.enumerable !== __t262_isEnumerable(obj, name)) {
        failures.push("obj['" + nameStr + "'] descriptor enumerable mismatch");
      }
    }
  }
  // Operations past this point are potentially destructive!
  if (Object.prototype.hasOwnProperty.call(desc, "writable")) {
    if (desc.writable !== undefined) {
      if (desc.writable !== originalDesc.writable || desc.writable !== __t262_isWritable(obj, name)) {
        failures.push("obj['" + nameStr + "'] descriptor writable mismatch");
      }
    }
  }
  if (Object.prototype.hasOwnProperty.call(desc, "configurable")) {
    if (desc.configurable !== undefined) {
      if (desc.configurable !== originalDesc.configurable || desc.configurable !== __t262_isConfigurable(obj, name)) {
        failures.push("obj['" + nameStr + "'] descriptor configurable mismatch");
      }
    }
  }
  if (failures.length > 0) {
    throw new Test262Error(failures.join("; "));
  }
  if (options !== undefined && options !== null) {
    if (options.restore) {
      Object.defineProperty(obj, name, originalDesc);
    }
  }
  return true;
}

function __t262_verifyEqualTo(obj: any, name: any, value: any): void {
  if (!__t262_isSameValue(obj[name], value)) {
    throw new Test262Error("Expected obj[" + String(name) + "] to equal " + value + ", actually " + obj[name]);
  }
}

function __t262_verifyWritable(obj: any, name: any, verifyProp: any = "", value: any = undefined): void {
  if (!verifyProp) {
    const d: any = Object.getOwnPropertyDescriptor(obj, name);
    if (!d.writable) {
      throw new Test262Error("Expected obj[" + String(name) + "] to have writable:true.");
    }
  }
  if (!__t262_isWritable(obj, name, verifyProp, value)) {
    throw new Test262Error("Expected obj[" + String(name) + "] to be writable, but was not.");
  }
}

function __t262_verifyNotWritable(obj: any, name: any, verifyProp: any = "", value: any = undefined): void {
  if (!verifyProp) {
    const d: any = Object.getOwnPropertyDescriptor(obj, name);
    if (d.writable) {
      throw new Test262Error("Expected obj[" + String(name) + "] to have writable:false.");
    }
  }
  // stock verifyNotWritable calls isWritable WITHOUT the value —
  // the probe writes "unlikelyValue", never the caller's 4th arg.
  if (__t262_isWritable(obj, name, verifyProp)) {
    throw new Test262Error("Expected obj[" + String(name) + "] NOT to be writable, but was.");
  }
}

function __t262_verifyEnumerable(obj: any, name: any): void {
  const d: any = Object.getOwnPropertyDescriptor(obj, name);
  if (!d.enumerable) {
    throw new Test262Error("Expected obj[" + String(name) + "] to have enumerable:true.");
  }
  if (!__t262_isEnumerable(obj, name)) {
    throw new Test262Error("Expected obj[" + String(name) + "] to be enumerable, but was not.");
  }
}

function __t262_verifyNotEnumerable(obj: any, name: any): void {
  const d: any = Object.getOwnPropertyDescriptor(obj, name);
  if (d.enumerable) {
    throw new Test262Error("Expected obj[" + String(name) + "] to have enumerable:false.");
  }
  if (__t262_isEnumerable(obj, name)) {
    throw new Test262Error("Expected obj[" + String(name) + "] NOT to be enumerable, but was.");
  }
}

function __t262_verifyConfigurable(obj: any, name: any): void {
  const d: any = Object.getOwnPropertyDescriptor(obj, name);
  if (!d.configurable) {
    throw new Test262Error("Expected obj[" + String(name) + "] to have configurable:true.");
  }
  if (!__t262_isConfigurable(obj, name)) {
    throw new Test262Error("Expected obj[" + String(name) + "] to be configurable, but was not.");
  }
}

function __t262_verifyNotConfigurable(obj: any, name: any): void {
  const d: any = Object.getOwnPropertyDescriptor(obj, name);
  if (d.configurable) {
    throw new Test262Error("Expected obj[" + String(name) + "] to have configurable:false.");
  }
  if (__t262_isConfigurable(obj, name)) {
    throw new Test262Error("Expected obj[" + String(name) + "] NOT to be configurable, but was.");
  }
}

function __t262_verifyCallableProperty(obj: any, name: any, functionName: any = undefined, functionLength: any = undefined, desc: any = undefined, options: any = undefined): boolean {
  const value: any = obj[name];
  if (typeof value !== "function") {
    throw new Test262Error("obj['" + String(name) + "'] descriptor should be a function");
  }
  let d: any = desc;
  if (d === undefined) {
    d = { writable: true, enumerable: false, configurable: true, value: value };
  } else {
    if (!Object.prototype.hasOwnProperty.call(d, "value") && !Object.prototype.hasOwnProperty.call(d, "get")) {
      d.value = value;
    }
  }
  __t262_verifyProperty(obj, name, d, options);
  let fname: any = functionName;
  if (fname === undefined) {
    // SetFunctionName (§10.2.9) brackets a symbol key's description.
    if (typeof name === "symbol") {
      fname = "[" + name.description + "]";
    } else {
      fname = name;
    }
  }
  __t262_verifyProperty(value, "name", { value: fname, writable: false, enumerable: false, configurable: d.configurable }, options);
  __t262_verifyProperty(value, "length", { value: functionLength, writable: false, enumerable: false, configurable: d.configurable }, options);
  return true;
}

// ─── compareArray.js port (2026-06-13) ───
//
// Real implementation replacing the former no-op stubs, with the
// SameValue element semantics of test262's assert._isSameValue
// (NaN equals NaN; +0 differs from -0). The parameters are `any`,
// matching the untyped upstream compareArray.js: a generic
// `Array<T>` signature rejected an Any-typed actual (the checker
// answers Any for e.g. `.split(anySeparator)` since a user @@split
// can return anything — 220+ sweep cases sat behind
// "expected Array(TypeVar), got Any"), and per-element work drops
// to `any` for the NaN / ±0 discrimination arithmetic anyway.

function __t262_sv(a: any, b: any): boolean {
  const aa: any = a;
  const bb: any = b;
  if (aa !== aa && bb !== bb) {
    return true;
  }
  if (aa === 0 && bb === 0) {
    return 1 / aa === 1 / bb;
  }
  return aa === bb;
}

function __t262_compareArray(actual: any, expected: any): boolean {
  if (actual.length !== expected.length) {
    return false;
  }
  for (let i = 0; i < actual.length; i++) {
    if (!__t262_sv(actual[i], expected[i])) {
      return false;
    }
  }
  return true;
}

// `assert.compareArray(actual, expected)` — like compareArray but
// THROWS on mismatch (vs the bare-call form that returns boolean).
function __t262_compareArray_assert(actual: any, expected: any, msg: any = ""): void {
  if (!__t262_compareArray(actual, expected)) {
    throw new Test262Error("compareArray mismatch: " + String(msg));
  }
}

// ─── decimalToHexString.js port (2026-06-13) ───
//
// Same-name top-level definitions — no `__t262_*` rewrite needed:
// the case's bare call resolves against the prepended harness
// directly, and the rewrite table in test262-runner/main.rs doesn't
// list these identifiers.

function decimalToHexString(n: number): string {
  const hexDigits: string = "0123456789ABCDEF";
  n = n >>> 0;
  let s: string = "";
  while (n) {
    s = hexDigits[n & 0xf] + s;
    n = n >>> 4;
  }
  while (s.length < 4) {
    s = "0" + s;
  }
  return s;
}

function decimalToPercentHexString(n: number): string {
  const hexDigits: string = "0123456789ABCDEF";
  return "%" + hexDigits[(n >> 4) & 0xf] + hexDigits[n & 0xf];
}

// ─── nans.js port (2026-06-13) ───
//
// Same-name top-level constant; expression list mirrors the test262
// source verbatim (distinct NaN bit-pattern producers).

const NaNs: number[] = [
  NaN,
  Number.NaN,
  NaN * 0,
  0 / 0,
  Infinity / Infinity,
  -(0 / 0),
  Math.pow(-1, 0.5),
  -Math.pow(-1, 0.5),
  Number("Not-a-Number"),
];

// ─── dateConstants.js port (2026-06-13) ───

const date_1899_end: number = -2208988800001;
const date_1900_start: number = -2208988800000;
const date_1969_end: number = -1;
const date_1970_start: number = 0;
const date_1999_end: number = 946684799999;
const date_2000_start: number = 946684800000;
const date_2099_end: number = 4102444799999;
const date_2100_start: number = 4102444800000;
const start_of_time: number = -8.64e15;
const end_of_time: number = 8.64e15;

// ─── tcoHelper.js port (2026-06-13) ───
//
// Number of consecutive recursive calls that proves ES2015 tail-call
// frames are destroyed. torajs doesn't implement TCO today, so these
// cases land in the bug bucket as loud stack-depth failures — that is
// the correct, attributable signal (substrate gap), not a harness gap.

const $MAX_ITERATIONS: number = 100000;

// ─── regExpUtils.js port (2026-06-13) ───
//
// Unblocked by the `RegExp` type-annotation surface (ee989df). All
// helpers are same-name top-level definitions — no rewrite entries.
// buildString collects per-code-point pieces and joins once — the
// original's String.fromCodePoint.apply + CHUNK_SIZE batching exists
// for the same reason (a generated property test spans ~1.1M code
// points; per-append string concat is quadratic without rope
// strings — the earlier per-cp `+=` port shape timed out every
// generated case).
// testPropertyOfStrings declares nonMatchStrings as required — the
// few generated cases that omit it (rgi-emoji property-of-strings)
// land in the type-error bucket, attributably.

type __T262BuildStringArgs = { loneCodePoints: number[]; ranges: number[][] };

function buildString(args: __T262BuildStringArgs): string {
  const buf: string[] = [];
  const lone: number[] = args.loneCodePoints;
  for (let i = 0; i < lone.length; i++) {
    buf.push(String.fromCodePoint(lone[i]));
  }
  const ranges: number[][] = args.ranges;
  for (let i = 0; i < ranges.length; i++) {
    for (let cp = ranges[i][0]; cp <= ranges[i][1]; cp++) {
      buf.push(String.fromCodePoint(cp));
    }
  }
  return buf.join("");
}

function printCodePoint(codePoint: number): string {
  return "U+" + codePoint.toString(16).toUpperCase().padStart(6, "0");
}

function printStringCodePoints(str: string): string {
  const buf: string[] = [];
  for (const symbol of str) {
    buf.push(printCodePoint(symbol.codePointAt(0)));
  }
  return buf.join(" ");
}

function testPropertyEscapes(regExp: RegExp, str: string, expression: string): void {
  if (!regExp.test(str)) {
    for (const symbol of str) {
      __t262_assert(
        regExp.test(symbol),
        "`" + expression + "` should match " + printCodePoint(symbol.codePointAt(0)) +
          " (`" + symbol + "`)"
      );
    }
  }
}

type __T262PropOfStringsArgs = {
  regExp: RegExp;
  expression: string;
  matchStrings: string[];
  nonMatchStrings: string[];
};

function testPropertyOfStrings(args: __T262PropOfStringsArgs): void {
  const regExp: RegExp = args.regExp;
  const expression: string = args.expression;
  const matchStrings: string[] = args.matchStrings;
  if (!regExp.test(matchStrings.join(""))) {
    for (const str of matchStrings) {
      __t262_assert(
        regExp.test(str),
        "`" + expression + "` should match " + str + " (" + printStringCodePoints(str) + ")"
      );
    }
  }
  const nonMatchStrings: string[] = args.nonMatchStrings;
  if (regExp.test(nonMatchStrings.join(""))) {
    for (const str of nonMatchStrings) {
      __t262_assert(
        !regExp.test(str),
        "`" + expression + "` should not match " + str + " (" + printStringCodePoints(str) + ")"
      );
    }
  }
}

// alias in the test262 source; a thin wrapper here
function testExtendedCharacterClass(args: __T262PropOfStringsArgs): void {
  testPropertyOfStrings(args);
}

function matchValidator(
  expectedEntries: string[],
  expectedIndex: number,
  expectedInput: string
): (match: string[]) => void {
  return function (match: string[]): void {
    __t262_compareArray_assert(match, expectedEntries, "Match entries");
    if (match.index !== expectedIndex) {
      throw new Test262Error("Match index");
    }
    if (match.input !== expectedInput) {
      throw new Test262Error("Match input");
    }
  };
}

// ─── promiseHelper.js port (2026-06-13) ───
//
// checkSequence: verbatim semantics (array must be 1..n). The
// original uses a two-arg forEach callback; torajs forEach takes a
// single-arg callback, so this is an index loop.
//
// checkSettledPromises: own-property checks go through
// Object.getOwnPropertyDescriptor(x, k) !== undefined instead of
// Object.prototype.hasOwnProperty.call (no Function.prototype.call
// surface). Generic params because torajs array typing is invariant.

function checkSequence(arr: number[], message: string = ""): boolean {
  for (let i = 0; i < arr.length; i++) {
    if (arr[i] !== i + 1) {
      throw new Test262Error(
        (message ? message : "Steps in unexpected sequence:") + " '" + arr.join(",") + "'"
      );
    }
  }
  return true;
}

function __t262_hasOwn(obj: any, key: string): boolean {
  return Object.getOwnPropertyDescriptor(obj, key) !== undefined;
}

function checkSettledPromises(settleds: any, expected: any, message: string = ""): void {
  const prefix: string = message ? message + ": " : "";
  __t262_sameValue(Array.isArray(settleds), true, prefix + "Settled values is an array");
  __t262_sameValue(
    settleds.length,
    expected.length,
    prefix + "The settled values has a different length than expected"
  );
  for (let i = 0; i < settleds.length; i++) {
    const settled: any = settleds[i];
    const exp: any = expected[i];
    __t262_sameValue(
      __t262_hasOwn(settled, "status"),
      true,
      prefix + "The settled value has a property status"
    );
    __t262_sameValue(settled.status, exp.status, prefix + "status for item " + i);
    if (settled.status === "fulfilled") {
      __t262_sameValue(
        __t262_hasOwn(settled, "value"),
        true,
        prefix + "The fulfilled promise has a property named value"
      );
      __t262_sameValue(
        __t262_hasOwn(settled, "reason"),
        false,
        prefix + "The fulfilled promise has no property named reason"
      );
      __t262_sameValue(settled.value, exp.value, prefix + "value for item " + i);
    } else {
      __t262_sameValue(
        settled.status,
        "rejected",
        prefix + "Valid statuses are only fulfilled or rejected"
      );
      __t262_sameValue(
        __t262_hasOwn(settled, "value"),
        false,
        prefix + "The fulfilled promise has no property named value"
      );
      __t262_sameValue(
        __t262_hasOwn(settled, "reason"),
        true,
        prefix + "The fulfilled promise has a property named reason"
      );
      __t262_sameValue(settled.reason, exp.reason, prefix + "Reason value for item " + i);
    }
  }
}
// ─── deepEqual.js port (2026-08-19) ───
//
// Structural equality, faithful to the stock `_compare` chain:
// optionality → primitive (boxed unwrap, NaN equates) → object
// (identity → @@toStringTag → Date valueOf → RegExp toString →
// array-like elementwise → structural for-in with sorted keys →
// iterable protocol → fail). The cycle cache is a Map keyed by both
// operands in both directions; an object pair is provisionally
// cached EQUAL before descending so circular graphs compare equal.
// Which branches write the cache mirrors the stock helper exactly —
// the Date/RegExp branches there call compareIf WITHOUT the cache,
// so a NOT_EQUAL from them leaves the provisional EQUAL entry in
// place, and a faithful port keeps that behavior.
//
// Verdict domain: 1 = EQUAL, -1 = NOT_EQUAL, 0 = cache miss.
//
// The stock format() (lazy tagged-template machinery for `ref #N`
// back-references) is replaced by a depth-capped renderer: it only
// runs inside the failure message, the harness self-tests assert
// compare behavior not message text, and bun runs this same port so
// the rendered text agrees byte-for-byte.

function __t262_deepEqual(actual: any, expected: any, msg: any = ""): void {
  if (__t262_deCompare(actual, expected, undefined) !== 1) {
    __t262_assert(
      false,
      "Expected " + __t262_deFormat(actual, 0) + " to be structurally equal to " +
        __t262_deFormat(expected, 0) + ". " + (msg || "")
    );
  }
}

function __t262_deCompare(a: any, b: any, cache: any): number {
  const aOpt: boolean = a === undefined || a === null;
  const bOpt: boolean = b === undefined || b === null;
  if (aOpt || bOpt) {
    if (!aOpt || !bOpt) return -1;
    return a === b ? 1 : -1;
  }
  const aPrim: boolean = __t262_deIsPrimitive(a);
  const bPrim: boolean = __t262_deIsPrimitive(b);
  if (aPrim || bPrim) {
    if (!aPrim || !bPrim) return -1;
    return __t262_deComparePrimitive(a, b);
  }
  const aObj: boolean = typeof a === "object" || typeof a === "function";
  const bObj: boolean = typeof b === "object" || typeof b === "function";
  if (aObj || bObj) {
    if (!aObj || !bObj) return -1;
    return __t262_deCompareObject(a, b, cache ? cache : new Map());
  }
  return -1;
}

function __t262_deIsBoxed(v: any): boolean {
  return (
    v instanceof String ||
    v instanceof Number ||
    v instanceof Boolean ||
    (typeof Symbol === "function" && v instanceof Symbol) ||
    (typeof BigInt === "function" && v instanceof BigInt)
  );
}

function __t262_deIsPrimitive(v: any): boolean {
  const t: any = typeof v;
  if (t === "string" || t === "number" || t === "bigint" || t === "boolean" || t === "symbol") {
    return true;
  }
  return __t262_deIsBoxed(v);
}

function __t262_deComparePrimitive(a: any, b: any): number {
  const x: any = __t262_deIsBoxed(a) ? a.valueOf() : a;
  const y: any = __t262_deIsBoxed(b) ? b.valueOf() : b;
  if (x === y) return 1;
  if (typeof x !== typeof y) return -1;
  // same typeof, not strictly equal — only NaN can still equate
  if (typeof x === "number") return isNaN(x) && isNaN(y) ? 1 : -1;
  return -1;
}

// valueOf / toString probes (Date, RegExp): both sides reduce to a
// primitive pair, or the branch answers NOT_EQUAL.
function __t262_deComparePrimPair(x: any, y: any): number {
  if (!__t262_deIsPrimitive(x) || !__t262_deIsPrimitive(y)) return -1;
  return __t262_deComparePrimitive(x, y);
}

function __t262_deIsArrayLike(v: any): boolean {
  if (Array.isArray(v)) return true;
  return (
    (typeof Uint8Array === "function" && v instanceof Uint8Array) ||
    (typeof Uint8ClampedArray === "function" && v instanceof Uint8ClampedArray) ||
    (typeof Uint16Array === "function" && v instanceof Uint16Array) ||
    (typeof Uint32Array === "function" && v instanceof Uint32Array) ||
    (typeof Int8Array === "function" && v instanceof Int8Array) ||
    (typeof Int16Array === "function" && v instanceof Int16Array) ||
    (typeof Int32Array === "function" && v instanceof Int32Array) ||
    (typeof Float32Array === "function" && v instanceof Float32Array) ||
    (typeof Float64Array === "function" && v instanceof Float64Array) ||
    (typeof BigUint64Array === "function" && v instanceof BigUint64Array) ||
    (typeof BigInt64Array === "function" && v instanceof BigInt64Array)
  );
}

// Everything object-shaped EXCEPT reference-only (Promise, WeakMap,
// WeakSet) and @@iterator-compared (Map, Set) containers.
function __t262_deIsStructural(v: any): boolean {
  return !(
    (typeof Promise === "function" && v instanceof Promise) ||
    (typeof WeakMap === "function" && v instanceof WeakMap) ||
    (typeof WeakSet === "function" && v instanceof WeakSet) ||
    (typeof Map === "function" && v instanceof Map) ||
    (typeof Set === "function" && v instanceof Set)
  );
}

function __t262_deIsIterable(v: any): boolean {
  return typeof Symbol === "function" && typeof v[Symbol.iterator] === "function";
}

function __t262_deCompareObject(a: any, b: any, cache: any): number {
  const hit: number = __t262_deGetCache(cache, a, b);
  if (hit !== 0) return hit;
  __t262_deSetCache(cache, a, b, 1); // provisional: cycles compare equal
  if (a === b) {
    __t262_deSetCache(cache, a, b, 1);
    return 1;
  }
  const aTag: any = Symbol.toStringTag in a ? a[Symbol.toStringTag] : undefined;
  const bTag: any = Symbol.toStringTag in b ? b[Symbol.toStringTag] : undefined;
  if (aTag !== bTag) {
    __t262_deSetCache(cache, a, b, -1);
    return -1;
  }
  // Date — valueOf pair (stock passes no cache on this branch)
  const aDate: boolean = a instanceof Date;
  const bDate: boolean = b instanceof Date;
  if (aDate || bDate) {
    if (!aDate || !bDate) return -1;
    return __t262_deComparePrimPair(a.valueOf(), b.valueOf());
  }
  // RegExp — toString pair (uncached, same as Date)
  const aRe: boolean = a instanceof RegExp;
  const bRe: boolean = b instanceof RegExp;
  if (aRe || bRe) {
    if (!aRe || !bRe) return -1;
    return __t262_deComparePrimPair(a.toString(), b.toString());
  }
  const aArr: boolean = __t262_deIsArrayLike(a);
  const bArr: boolean = __t262_deIsArrayLike(b);
  if (aArr || bArr) {
    if (!aArr || !bArr) return -1;
    const r: number = __t262_deCompareArrayLike(a, b, cache);
    __t262_deSetCache(cache, a, b, r);
    return r;
  }
  const aSt: boolean = __t262_deIsStructural(a);
  const bSt: boolean = __t262_deIsStructural(b);
  if (aSt || bSt) {
    if (!aSt || !bSt) return -1;
    const r: number = __t262_deCompareStructural(a, b, cache);
    __t262_deSetCache(cache, a, b, r);
    return r;
  }
  const aIt: boolean = __t262_deIsIterable(a);
  const bIt: boolean = __t262_deIsIterable(b);
  if (aIt || bIt) {
    if (!aIt || !bIt) return -1;
    const r: number = __t262_deCompareIterable(a, b, cache);
    __t262_deSetCache(cache, a, b, r);
    return r;
  }
  __t262_deSetCache(cache, a, b, -1);
  return -1;
}

function __t262_deCompareArrayLike(a: any, b: any, cache: any): number {
  if (a.length !== b.length) return -1;
  for (let i = 0; i < a.length; i++) {
    if (__t262_deCompare(a[i], b[i], cache) === -1) return -1;
  }
  return 1;
}

function __t262_deCompareStructural(a: any, b: any, cache: any): number {
  const aKeys: any = [];
  for (const k in a) aKeys.push(k);
  const bKeys: any = [];
  for (const k in b) bKeys.push(k);
  if (aKeys.length !== bKeys.length) return -1;
  aKeys.sort();
  bKeys.sort();
  for (let i = 0; i < aKeys.length; i++) {
    if (__t262_deCompare(aKeys[i], bKeys[i], cache) === -1) return -1;
    if (__t262_deCompare(a[aKeys[i]], b[bKeys[i]], cache) === -1) return -1;
  }
  const aIt: boolean = __t262_deIsIterable(a);
  const bIt: boolean = __t262_deIsIterable(b);
  if (aIt || bIt) {
    if (!aIt || !bIt) return -1;
    return __t262_deCompareIterable(a, b, cache);
  }
  return 1;
}

function __t262_deCompareIterable(a: any, b: any, cache: any): number {
  // size probe — early exit before walking entries
  if (typeof Map === "function" && a instanceof Map && b instanceof Map && a.size !== b.size) {
    return -1;
  }
  if (typeof Set === "function" && a instanceof Set && b instanceof Set && a.size !== b.size) {
    return -1;
  }
  const ai: any = a[Symbol.iterator]();
  const bi: any = b[Symbol.iterator]();
  while (true) {
    const ar: any = ai.next();
    const br: any = bi.next();
    if (ar.done) {
      if (br.done) return 1;
      if (bi.return) bi.return();
      return -1;
    }
    if (br.done) {
      if (ai.return) ai.return();
      return -1;
    }
    if (__t262_deCompare(ar.value, br.value, cache) === -1) {
      if (ai.return) ai.return();
      if (bi.return) bi.return();
      return -1;
    }
  }
}

// cache: Map<operand, Map<operand, verdict>>, written symmetrically.
function __t262_deGetCache(cache: any, left: any, right: any): number {
  let oc: any = cache.get(left);
  let r: any = oc ? oc.get(right) : undefined;
  if (r) return r;
  oc = cache.get(right);
  r = oc ? oc.get(left) : undefined;
  if (r) return r;
  return 0;
}

function __t262_deSetCache(cache: any, left: any, right: any, result: number): void {
  let oc: any = cache.get(left);
  if (!oc) {
    oc = new Map();
    cache.set(left, oc);
  }
  oc.set(right, result);
  oc = cache.get(right);
  if (!oc) {
    oc = new Map();
    cache.set(right, oc);
  }
  oc.set(left, result);
}

// Failure-message renderer. Depth-capped instead of the stock
// `ref #N` graph annotation — termination on cycles without an
// identity-keyed seen set, and both runtimes render identically.
function __t262_deFormat(v: any, depth: number): string {
  if (v === null) return "null";
  const t: any = typeof v;
  if (t === "string") return '"' + v + '"';
  if (t === "bigint") return String(v) + "n";
  if (t === "undefined" || t === "number" || t === "boolean" || t === "symbol") return String(v);
  if (t === "function") return "function" + (v.name ? " " + String(v.name) : "");
  if (depth > 3) return "...";
  if (Array.isArray(v)) {
    const parts: any = [];
    for (let i = 0; i < v.length; i++) parts.push(__t262_deFormat(v[i], depth + 1));
    return "[" + parts.join(", ") + "]";
  }
  if (v instanceof Date) return "Date(" + String(v.valueOf()) + ")";
  if (v instanceof Error) {
    return "error " + (v.name ? String(v.name) : "Error") + "(" + __t262_deFormat(v.message, depth + 1) + ")";
  }
  if (v instanceof RegExp) return String(v);
  if (typeof Map === "function" && v instanceof Map) {
    const parts: any = [];
    const it: any = v[Symbol.iterator]();
    while (true) {
      const r: any = it.next();
      if (r.done) break;
      parts.push(__t262_deFormat(r.value[0], depth + 1) + " => " + __t262_deFormat(r.value[1], depth + 1));
    }
    return "Map {" + parts.join(", ") + "}";
  }
  if (typeof Set === "function" && v instanceof Set) {
    const parts: any = [];
    const it: any = v[Symbol.iterator]();
    while (true) {
      const r: any = it.next();
      if (r.done) break;
      parts.push(__t262_deFormat(r.value, depth + 1));
    }
    return "Set {" + parts.join(", ") + "}";
  }
  const parts: any = [];
  for (const k in v) parts.push(k + ": " + __t262_deFormat(v[k], depth + 1));
  return "Object {" + parts.join(", ") + "}";
}


// ─── nativeFunctionMatcher.js port (2026-08-12) ───
//
// Validates the NativeFunction grammar (§20.2.3.5):
//   function get|set? IdentifierName? ( FormalParameters ) { [ native code ] }
// The stock harness carries ~2KB Unicode ID_Start / ID_Continue
// regexes; every name Function.prototype.toString mints for a builtin
// is ASCII, so the port narrows the identifier classes to ASCII (a
// non-ASCII name fails validation LOUDLY — it can't silently pass).
// Char reads go through charCodeAt (out of range answers NaN, and
// every numeric comparison against NaN is false, so no bounds guards).
class __T262NfmScan {
  src: string;
  pos: number;
  // Set when a malformed block comment is met; the top-level driver
  // reads it (the stock code throws SyntaxError from eatWhitespace).
  bad: boolean;
  constructor(src: string) {
    this.src = src;
    this.pos = 0;
    this.bad = false;
  }
  isWs(c: number): boolean {
    return c === 32 || c === 9 || c === 11 || c === 12 || c === 160 || c === 65279;
  }
  isNl(c: number): boolean {
    return c === 10 || c === 13 || c === 8232 || c === 8233;
  }
  isIdStart(c: number): boolean {
    return (c >= 97 && c <= 122) || (c >= 65 && c <= 90) || c === 95 || c === 36;
  }
  isIdCont(c: number): boolean {
    return this.isIdStart(c) || (c >= 48 && c <= 57);
  }
  eatWhitespace(): void {
    while (this.pos < this.src.length) {
      const c = this.src.charCodeAt(this.pos);
      if (this.isWs(c) || this.isNl(c)) {
        this.pos = this.pos + 1;
        continue;
      }
      // 47 = '/', 42 = '*'
      if (c === 47 && this.src.charCodeAt(this.pos + 1) === 47) {
        while (this.pos < this.src.length && !this.isNl(this.src.charCodeAt(this.pos))) {
          this.pos = this.pos + 1;
        }
        continue;
      }
      if (c === 47 && this.src.charCodeAt(this.pos + 1) === 42) {
        let j = this.pos + 2;
        let closed = false;
        while (j + 1 < this.src.length) {
          if (this.src.charCodeAt(j) === 42 && this.src.charCodeAt(j + 1) === 47) {
            closed = true;
            break;
          }
          j = j + 1;
        }
        if (!closed) {
          this.bad = true;
          return;
        }
        this.pos = j + 2;
        continue;
      }
      break;
    }
  }
  // Reads (without consuming) the identifier at the cursor after
  // whitespace; empty string = none (an identifier is never empty).
  peekIdentifier(): string {
    this.eatWhitespace();
    const start = this.pos;
    let end = this.pos;
    if (!this.isIdStart(this.src.charCodeAt(end))) {
      return "";
    }
    end = end + 1;
    while (end < this.src.length && this.isIdCont(this.src.charCodeAt(end))) {
      end = end + 1;
    }
    return this.src.slice(start, end);
  }
  eatIdentifier(): boolean {
    const n = this.peekIdentifier();
    if (n === "") {
      return false;
    }
    this.pos = this.pos + n.length;
    return true;
  }
  // Word tokens (function / get / set / native / code) must match the
  // WHOLE identifier at the cursor — `functionX` must not eat its
  // `function` prefix (the stock test() compares getIdentifier()).
  eatWord(w: string): boolean {
    if (this.peekIdentifier() === w) {
      this.pos = this.pos + w.length;
      return true;
    }
    return false;
  }
  // Single-char punctuation.
  eatPunct(c: string): boolean {
    this.eatWhitespace();
    if (this.src.slice(this.pos, this.pos + 1) === c) {
      this.pos = this.pos + 1;
      return true;
    }
    return false;
  }
  // 39 = '\'', 34 = '"', 92 = '\\'
  eatStringLiteral(): void {
    const q = this.src.charCodeAt(this.pos);
    if (q !== 39 && q !== 34) {
      return;
    }
    this.pos = this.pos + 1;
    while (this.pos < this.src.length) {
      if (this.src.charCodeAt(this.pos) === q && this.src.charCodeAt(this.pos - 1) !== 92) {
        return;
      }
      if (this.isNl(this.src.charCodeAt(this.pos))) {
        this.bad = true;
        return;
      }
      this.pos = this.pos + 1;
    }
    this.bad = true;
  }
  // Advance until the balanced closer `c` ("]" or ")"), assuming the
  // ECMAScript source keeps the pair balanced; strings may hold
  // unbalanced chars so they are skipped whole.
  stumbleUntil(c: string): boolean {
    const closer = c.charCodeAt(0);
    // 93 ']' pairs with 91 '['; 41 ')' pairs with 40 '('.
    const opener = closer === 93 ? 91 : 40;
    let nesting = 1;
    while (this.pos < this.src.length) {
      this.eatWhitespace();
      this.eatStringLiteral();
      if (this.bad) {
        return false;
      }
      const cur = this.src.charCodeAt(this.pos);
      if (cur === opener) {
        nesting = nesting + 1;
      } else if (cur === closer) {
        nesting = nesting - 1;
      }
      this.pos = this.pos + 1;
      if (nesting === 0) {
        return true;
      }
    }
    return false;
  }
}

// true = `source` conforms to the NativeFunction grammar.
function __t262_validateNativeFunctionSource(source: string): boolean {
  const s = new __T262NfmScan(source);
  if (!s.eatWord("function")) return false;
  // NativeFunctionAccessor opt
  if (!s.eatWord("get")) {
    s.eatWord("set");
  }
  // PropertyName opt — an identifier, or a computed `[...]` name.
  if (!s.eatIdentifier() && s.eatPunct("[")) {
    if (!s.stumbleUntil("]")) return false;
  }
  if (!s.eatPunct("(")) return false;
  if (!s.stumbleUntil(")")) return false;
  if (!s.eatPunct("{")) return false;
  if (!s.eatPunct("[")) return false;
  if (!s.eatWord("native")) return false;
  if (!s.eatWord("code")) return false;
  if (!s.eatPunct("]")) return false;
  if (!s.eatPunct("}")) return false;
  s.eatWhitespace();
  if (s.bad) return false;
  return s.pos === s.src.length;
}

function __t262_assertNativeFunction(fn: any, special: any = ""): void {
  const actual = "" + fn;
  if (!__t262_validateNativeFunctionSource(actual)) {
    throw new Test262Error(
      "Conforms to NativeFunction Syntax: " + JSON.stringify(actual) + (special ? " (" + special + ")" : "")
    );
  }
}

function __t262_assertToStringOrNativeFunction(fn: any, expected: string): void {
  const actual = "" + fn;
  if (actual === expected) {
    return;
  }
  __t262_assertNativeFunction(fn, expected);
}

// ─── proxyTrapsHelper.js port (2026-08-23) ───
//
// `allowProxyTraps(overrides)` builds a full 14-trap handler whose
// every unspecified trap throws Test262Error naming itself, so a
// case asserts "this operation must not reach the handler" simply by
// leaving that trap out. Faithful to the stock helper, `enumerate`
// included — it is deliberately NOT overridable there (the trap was
// removed from the spec, and the helper keeps it as a tripwire).
//
// The stock body reads `overrides.X || <thrower>`, so a FALSISH
// override (including one deliberately set to `undefined`) falls
// back to the thrower — that is what "trap is absent" means to the
// proxy machinery either way.

function __t262_proxyTrapThrower(msg: string): any {
  return function (): void {
    throw new Test262Error(msg);
  };
}

function __t262_allowProxyTraps(overrides: any = undefined): any {
  const o: any = overrides ? overrides : {};
  return {
    getPrototypeOf: o.getPrototypeOf
      ? o.getPrototypeOf
      : __t262_proxyTrapThrower("[[GetPrototypeOf]] trap called"),
    setPrototypeOf: o.setPrototypeOf
      ? o.setPrototypeOf
      : __t262_proxyTrapThrower("[[SetPrototypeOf]] trap called"),
    isExtensible: o.isExtensible
      ? o.isExtensible
      : __t262_proxyTrapThrower("[[IsExtensible]] trap called"),
    preventExtensions: o.preventExtensions
      ? o.preventExtensions
      : __t262_proxyTrapThrower("[[PreventExtensions]] trap called"),
    getOwnPropertyDescriptor: o.getOwnPropertyDescriptor
      ? o.getOwnPropertyDescriptor
      : __t262_proxyTrapThrower("[[GetOwnProperty]] trap called"),
    has: o.has ? o.has : __t262_proxyTrapThrower("[[HasProperty]] trap called"),
    get: o.get ? o.get : __t262_proxyTrapThrower("[[Get]] trap called"),
    set: o.set ? o.set : __t262_proxyTrapThrower("[[Set]] trap called"),
    deleteProperty: o.deleteProperty
      ? o.deleteProperty
      : __t262_proxyTrapThrower("[[Delete]] trap called"),
    defineProperty: o.defineProperty
      ? o.defineProperty
      : __t262_proxyTrapThrower("[[DefineOwnProperty]] trap called"),
    enumerate: __t262_proxyTrapThrower(
      "[[Enumerate]] trap called: this trap has been removed",
    ),
    ownKeys: o.ownKeys
      ? o.ownKeys
      : __t262_proxyTrapThrower("[[OwnPropertyKeys]] trap called"),
    apply: o.apply ? o.apply : __t262_proxyTrapThrower("[[Call]] trap called"),
    construct: o.construct
      ? o.construct
      : __t262_proxyTrapThrower("[[Construct]] trap called"),
  };
}

// ─── testTypedArray.js port (2026-08-23) ───
//
// RFC 20260823-typedarray-substrate 刀 6. The gate in front of 2064
// cases — more than any other single unported include.
//
// The constructor lists are written OUT rather than assembled by the
// stock `concat` + feature-test dance, because tr has every one of
// the twelve and the feature tests would all take the same branch.
// The ORDER is the stock one all the same: `indexOf` on these lists
// is a thing cases do.
//
// `TypedArray` is the stock computation verbatim, which on tr answers
// %Function.prototype% rather than %TypedArray% (§23.2.1) — a
// recorded gap, and writing anything else here would hide it.

const floatArrayConstructors: any[] = [Float64Array, Float32Array, Float16Array];

const nonClampedIntArrayConstructors: any[] = [
  Int32Array,
  Int16Array,
  Int8Array,
  Uint32Array,
  Uint16Array,
  Uint8Array,
];

const intArrayConstructors: any[] = [
  Int32Array,
  Int16Array,
  Int8Array,
  Uint32Array,
  Uint16Array,
  Uint8Array,
  Uint8ClampedArray,
];

const bigIntArrayConstructors: any[] = [BigUint64Array, BigInt64Array];

const typedArrayConstructors: any[] = [
  Float64Array,
  Float32Array,
  Float16Array,
  Int32Array,
  Int16Array,
  Int8Array,
  Uint32Array,
  Uint16Array,
  Uint8Array,
  Uint8ClampedArray,
];

const allTypedArrayConstructors: any[] = [
  Float64Array,
  Float32Array,
  Float16Array,
  Int32Array,
  Int16Array,
  Int8Array,
  Uint32Array,
  Uint16Array,
  Uint8Array,
  Uint8ClampedArray,
  BigUint64Array,
  BigInt64Array,
];

const nonAtomicsFriendlyTypedArrayConstructors: any[] = [
  Float64Array,
  Float32Array,
  Float16Array,
  Uint8ClampedArray,
];

const TypedArray: any = Object.getPrototypeOf(Int8Array);

function isPrimitive(val: any): boolean {
  return !val || (typeof val !== "object" && typeof val !== "function");
}

function makePassthrough(TA: any, primitiveOrIterable: any): any {
  return primitiveOrIterable;
}

function makeArray(TA: any, primitiveOrIterable: any): any {
  if (isPrimitive(primitiveOrIterable)) {
    const n: number = Number(primitiveOrIterable);
    // Only values between 0 and 2**53 - 1 inclusive map into contents.
    if (!(n >= 0 && n < 9007199254740992)) return primitiveOrIterable;
    const out: any[] = [];
    for (let i = 0; i < n; i++) out.push("0");
    return out;
  }
  return Array.from(primitiveOrIterable as any);
}

function makeArrayLike(TA: any, primitiveOrIterable: any): any {
  const arr: any = makeArray(TA, primitiveOrIterable);
  if (isPrimitive(arr)) return arr;
  const obj: any = { length: arr.length };
  for (let i = 0; i < obj.length; i++) obj[i] = arr[i];
  return obj;
}

function makeIterable(TA: any, primitiveOrIterable: any): any {
  const src: any = makeArray(TA, primitiveOrIterable);
  if (isPrimitive(src)) return src;
  const obj: any = {};
  obj[Symbol.iterator] = function (): any {
    return src[Symbol.iterator]();
  };
  return obj;
}

function makeArrayBuffer(TA: any, primitiveOrIterable: any): any {
  const arr: any = makeArray(TA, primitiveOrIterable);
  if (isPrimitive(arr)) return arr;
  return new TA(arr).buffer;
}

function __t262_copyIntoArrayBuffer(destBuffer: any, srcBuffer: any): any {
  const destView: any = new Uint8Array(destBuffer);
  const srcView: any = new Uint8Array(srcBuffer);
  for (let i = 0; i < srcView.length; i++) destView[i] = srcView[i];
  return destBuffer;
}

function makeResizableArrayBuffer(TA: any, primitiveOrIterable: any): any {
  if (isPrimitive(primitiveOrIterable)) {
    const n: number = Number(primitiveOrIterable) * TA.BYTES_PER_ELEMENT;
    if (!(n >= 0 && n < 9007199254740992)) return primitiveOrIterable;
    return new ArrayBuffer(n, { maxByteLength: n * 2 });
  }
  const fixed: any = makeArrayBuffer(TA, primitiveOrIterable);
  const byteLength: number = fixed.byteLength;
  const resizable: any = new ArrayBuffer(byteLength, {
    maxByteLength: byteLength * 2,
  });
  return __t262_copyIntoArrayBuffer(resizable, fixed);
}

function makeGrownArrayBuffer(TA: any, primitiveOrIterable: any): any {
  if (isPrimitive(primitiveOrIterable)) {
    const n: number = Number(primitiveOrIterable) * TA.BYTES_PER_ELEMENT;
    if (!(n >= 0 && n < 9007199254740992)) return primitiveOrIterable;
    // The stock body computes and discards here (no `return`), then
    // falls through to the non-primitive path below — kept verbatim,
    // because a case that counts allocations would see the change.
    const pre: any = new ArrayBuffer(Math.floor(n / 2), { maxByteLength: n });
    pre.resize(n);
  }
  const fixed: any = makeArrayBuffer(TA, primitiveOrIterable);
  const byteLength: number = fixed.byteLength;
  const grown: any = new ArrayBuffer(Math.floor(byteLength / 2), {
    maxByteLength: byteLength,
  });
  grown.resize(byteLength);
  return __t262_copyIntoArrayBuffer(grown, fixed);
}

function makeShrunkArrayBuffer(TA: any, primitiveOrIterable: any): any {
  if (isPrimitive(primitiveOrIterable)) {
    const n: number = Number(primitiveOrIterable) * TA.BYTES_PER_ELEMENT;
    if (!(n >= 0 && n < 9007199254740992)) return primitiveOrIterable;
    const pre: any = new ArrayBuffer(n * 2, { maxByteLength: n * 2 });
    pre.resize(n);
  }
  const fixed: any = makeArrayBuffer(TA, primitiveOrIterable);
  const byteLength: number = fixed.byteLength;
  const shrunk: any = new ArrayBuffer(byteLength * 2, {
    maxByteLength: byteLength * 2,
  });
  __t262_copyIntoArrayBuffer(shrunk, fixed);
  shrunk.resize(byteLength);
  return shrunk;
}

const typedArrayCtorArgFactories: any[] = [
  makePassthrough,
  makeArray,
  makeArrayLike,
  makeIterable,
  makeArrayBuffer,
  makeResizableArrayBuffer,
  makeGrownArrayBuffer,
  makeShrunkArrayBuffer,
];

function ctorArgFactoryMatchesSome(argFactory: any, features: any): boolean {
  for (let i = 0; i < features.length; i++) {
    const f: any = features[i];
    if (f === "passthrough") {
      if (argFactory === makePassthrough) return true;
    } else if (f === "arraylike") {
      if (argFactory === makeArray || argFactory === makeArrayLike) return true;
    } else if (f === "iterable") {
      if (argFactory === makeIterable) return true;
    } else if (f === "arraybuffer") {
      if (
        argFactory === makeArrayBuffer ||
        argFactory === makeResizableArrayBuffer ||
        argFactory === makeGrownArrayBuffer ||
        argFactory === makeShrunkArrayBuffer
      ) {
        return true;
      }
    } else if (f === "resizable") {
      if (
        argFactory === makeResizableArrayBuffer ||
        argFactory === makeGrownArrayBuffer ||
        argFactory === makeShrunkArrayBuffer
      ) {
        return true;
      }
    } else {
      throw new Test262Error("unknown feature: " + f);
    }
  }
  return false;
}

function testWithAllTypedArrayConstructors(
  f: any,
  constructors: any = undefined,
  includeArgFactories: any = undefined,
  excludeArgFactories: any = undefined,
): void {
  const ctors: any = constructors ? constructors : allTypedArrayConstructors;
  let ctorArgFactories: any[] = typedArrayCtorArgFactories;
  if (includeArgFactories) {
    const picked: any[] = [];
    for (let i = 0; i < typedArrayCtorArgFactories.length; i++) {
      if (
        ctorArgFactoryMatchesSome(
          typedArrayCtorArgFactories[i],
          includeArgFactories,
        )
      ) {
        picked.push(typedArrayCtorArgFactories[i]);
      }
    }
    ctorArgFactories = picked;
  }
  if (excludeArgFactories) {
    const kept: any[] = [];
    for (let i = 0; i < ctorArgFactories.length; i++) {
      if (!ctorArgFactoryMatchesSome(ctorArgFactories[i], excludeArgFactories)) {
        kept.push(ctorArgFactories[i]);
      }
    }
    ctorArgFactories = kept;
  }
  if (ctorArgFactories.length === 0) {
    throw new Test262Error(
      "no arg factories match include " +
        includeArgFactories +
        " and exclude " +
        excludeArgFactories,
    );
  }
  for (let k = 0; k < ctorArgFactories.length; k++) {
    const argFactory: any = ctorArgFactories[k];
    for (let i = 0; i < ctors.length; i++) {
      const constructor: any = ctors[i];
      const boundArgFactory: any = function (x: any): any {
        return argFactory(constructor, x);
      };
      f(constructor, boundArgFactory);
    }
  }
}

function testWithTypedArrayConstructors(
  f: any,
  constructors: any = undefined,
  includeArgFactories: any = undefined,
  excludeArgFactories: any = undefined,
): void {
  const ctors: any = constructors ? constructors : typedArrayConstructors;
  testWithAllTypedArrayConstructors(
    f,
    ctors,
    includeArgFactories,
    excludeArgFactories,
  );
}

function testWithBigIntTypedArrayConstructors(
  f: any,
  constructors: any = undefined,
  includeArgFactories: any = undefined,
  excludeArgFactories: any = undefined,
): void {
  const ctors: any = constructors ? constructors : bigIntArrayConstructors;
  testWithAllTypedArrayConstructors(
    f,
    ctors,
    includeArgFactories,
    excludeArgFactories,
  );
}

function testWithNonAtomicsFriendlyTypedArrayConstructors(f: any): void {
  testWithTypedArrayConstructors(f, nonAtomicsFriendlyTypedArrayConstructors);
}

function testWithAtomicsFriendlyTypedArrayConstructors(f: any): void {
  testWithTypedArrayConstructors(f, [
    Int32Array,
    Int16Array,
    Int8Array,
    Uint32Array,
    Uint16Array,
    Uint8Array,
  ]);
}

function testTypedArrayConversions(byteConversionValues: any, fn: any): void {
  const values: any = byteConversionValues.values;
  const expected: any = byteConversionValues.expected;
  testWithTypedArrayConstructors(function (TA: any): void {
    const name: string = TA.name.slice(0, -5);
    for (let index = 0; index < values.length; index++) {
      const exp: any = expected[name][index];
      let initial: any = 0;
      if (exp === 0) initial = 1;
      fn(TA, values[index], exp, initial);
    }
  });
}

function isFloatTypedArrayConstructor(arg: any): boolean {
  return floatArrayConstructors.indexOf(arg) !== -1;
}

function floatTypedArrayConstructorPrecision(FA: any): string {
  if (FA === Float16Array) return "half";
  if (FA === Float32Array) return "single";
  if (FA === Float64Array) return "double";
  throw new Error(
    "Malformed test - floatTypedArrayConstructorPrecision called with non-float TypedArray",
  );
}

// ─── detachArrayBuffer.js port (2026-08-23) ───
//
// The stock harness calls `$262.detachArrayBuffer`, a hook the HOST
// is supposed to provide. tr has no host object, and inventing one
// would only be half an answer: bun has no `$262` either, so the two
// engines would need two different bodies for the same helper.
//
// §25.1.6.7 `transfer` already does the one thing the hook is for.
// It moves the bytes to a fresh buffer and empties the receiver —
// detaching it is the point, not a side effect — and it is the only
// way a PROGRAM can detach anything. So the port defines `$262`
// itself, in the harness, out of spec surface both engines have.
//
// The transferred buffer is dropped on the floor, which is what
// `$DETACHBUFFER(buffer)` means: the caller wants the argument dead,
// not a replacement.
const $262: any = {
  detachArrayBuffer: function (buffer: any): any {
    buffer.transfer();
    return undefined;
  },
};

function $DETACHBUFFER(buffer: any): void {
  if (!$262 || typeof $262.detachArrayBuffer !== "function") {
    throw new Test262Error("No method available to detach an ArrayBuffer");
  }
  $262.detachArrayBuffer(buffer);
}

// ─── resizableArrayBufferUtils.js port (2026-08-23) ───
//
// The stock harness builds its TypedArray subclasses through
// `new Function('return class My…')` — a try-caught capability probe
// for engines without `class`. tr compiles ahead of time, so the
// probe becomes three static class declarations (the same three
// subclasses, minus the indirection); everything downstream reads
// them identically. Float16Array / the BigInt kinds exist in both
// engines, so the stock `typeof` guards collapse to unconditional
// pushes.

class MyUint8Array extends Uint8Array {}
class MyFloat32Array extends Float32Array {}
class MyBigInt64Array extends BigInt64Array {}

const builtinCtors: any[] = [
  Uint8Array,
  Int8Array,
  Uint16Array,
  Int16Array,
  Uint32Array,
  Int32Array,
  Float32Array,
  Float64Array,
  Uint8ClampedArray,
  Float16Array,
  BigUint64Array,
  BigInt64Array,
];

const floatCtors: any[] = [Float32Array, Float64Array, MyFloat32Array, Float16Array];

const ctors: any[] = builtinCtors.concat(MyUint8Array, MyFloat32Array, MyBigInt64Array);

function CreateResizableArrayBuffer(byteLength: any, maxByteLength: any): any {
  return new ArrayBuffer(byteLength, { maxByteLength: maxByteLength });
}

function Convert(item: any): any {
  if (typeof item == "bigint") {
    return Number(item);
  }
  return item;
}

function ToNumbers(array: any): any {
  let result: any[] = [];
  for (let i = 0; i < array.length; i++) {
    let item: any = array[i];
    result.push(Convert(item));
  }
  return result;
}

function MayNeedBigInt(ta: any, n: any): any {
  __t262_sameValue(typeof n, "number");
  if (ta instanceof BigInt64Array || ta instanceof BigUint64Array) {
    return BigInt(n);
  }
  return n;
}

function CreateRabForTest(ctor: any): any {
  const rab: any = CreateResizableArrayBuffer(
    4 * ctor.BYTES_PER_ELEMENT,
    8 * ctor.BYTES_PER_ELEMENT,
  );
  // Write some data into the array.
  const taWrite: any = new ctor(rab);
  for (let i = 0; i < 4; ++i) {
    taWrite[i] = MayNeedBigInt(taWrite, 2 * i);
  }
  return rab;
}

function CollectValuesAndResize(
  n: any,
  values: any,
  rab: any,
  resizeAfter: any,
  resizeTo: any,
): any {
  if (typeof n == "bigint") {
    values.push(Number(n));
  } else {
    values.push(n);
  }
  if (values.length == resizeAfter) {
    rab.resize(resizeTo);
  }
  return true;
}

function TestIterationAndResize(
  iterable: any,
  expected: any,
  rab: any,
  resizeAfter: any,
  newByteLength: any,
): void {
  let values: any[] = [];
  let resized: boolean = false;
  let arrayValues: boolean = false;

  for (let value of iterable) {
    if (Array.isArray(value)) {
      arrayValues = true;
      values.push([value[0], Number(value[1])]);
    } else {
      values.push(Number(value));
    }
    if (!resized && values.length == resizeAfter) {
      rab.resize(newByteLength);
      resized = true;
    }
  }
  if (!arrayValues) {
    __t262_compareArray_assert(
      ([] as any[]).concat(values),
      expected,
      "TestIterationAndResize: list of iterated values",
    );
  } else {
    for (let i = 0; i < expected.length; i++) {
      __t262_compareArray_assert(
        values[i],
        expected[i],
        "TestIterationAndResize: list of iterated lists of values",
      );
    }
  }
  __t262_assert(resized, "TestIterationAndResize: resize condition should have been hit");
}

// ─── compareIterator.js port (2026-09-08) ───
//
// `assert.compareIterator(iter, validators, message)` — the rewrite
// table already pointed this name here; only the body was missing.
// Verbatim shape from the stock harness: walk the validators, assert
// the iterator has a value for each, then assert it is done and its
// completion value is `undefined`.
function __t262_compareIterator(iter: any, validators: any, message: any = ""): void {
  let i = 0;
  let result: any = undefined;
  for (i = 0; i < validators.length; i++) {
    result = iter.next();
    __t262_assert(
      !result.done,
      "Expected " +
        i +
        " values(s). Instead iterator only produced " +
        (i - 1) +
        " value(s). " +
        message,
    );
    validators[i](result.value);
  }
  result = iter.next();
  __t262_assert(
    result.done,
    "Expected only " + i + " values(s). Instead iterator produced more. " + message,
  );
  __t262_sameValue(
    result.value,
    undefined,
    "Expected value of `undefined` when iterator completes. " + message,
  );
}

// ─── iteratorZipUtils.js port (2026-11-10) ───
//
// The stock bodies, with the harness's own `assert.*` / bare helper
// calls spelled as the flat names they rewrite to everywhere else.
// Every check is kept, including the property-attribute walks.

// Assert |result| is an object created by CreateIteratorResultObject.
function assertIteratorResult(result: any, value: any, done: any, label: any): void {
  __t262_sameValue(
    Object.getPrototypeOf(result),
    Object.prototype,
    label + ": [[Prototype]] of iterator result is Object.prototype",
  );

  __t262_assert(Object.isExtensible(result), label + ": iterator result is extensible");

  var ownKeys = Reflect.ownKeys(result);
  __t262_compareArray_assert(ownKeys, ["value", "done"], label + ": iterator result properties");

  __t262_verifyProperty(result, "value", {
    value: value,
    writable: true,
    enumerable: true,
    configurable: true,
  });

  __t262_verifyProperty(result, "done", {
    value: done,
    writable: true,
    enumerable: true,
    configurable: true,
  });
}

// Assert |array| is a packed array with default property attributes.
function assertIsPackedArray(array: any, label: any): void {
  __t262_assert(Array.isArray(array), label + ": array is an array exotic object");

  __t262_sameValue(
    Object.getPrototypeOf(array),
    Array.prototype,
    label + ": [[Prototype]] of array is Array.prototype",
  );

  __t262_assert(Object.isExtensible(array), label + ": array is extensible");

  // Ensure "length" property has its default property attributes.
  __t262_verifyProperty(array, "length", {
    writable: true,
    enumerable: false,
    configurable: false,
  });

  // Ensure no holes and all elements have the default property attributes.
  for (var i = 0; i < array.length; i++) {
    __t262_verifyProperty(array, i, {
      writable: true,
      enumerable: true,
      configurable: true,
    });
  }
}

// Assert |array| is an extensible null-prototype object with default property attributes.
function _assertIsNullProtoMutableObject(object: any, label: any): void {
  __t262_sameValue(Object.getPrototypeOf(object), null, label + ": [[Prototype]] of object is null");

  __t262_assert(Object.isExtensible(object), label + ": object is extensible");

  // Ensure all properties have the default property attributes.
  var keys = Object.getOwnPropertyNames(object);
  for (var i = 0; i < keys.length; i++) {
    __t262_verifyProperty(object, keys[i], {
      writable: true,
      enumerable: true,
      configurable: true,
    });
  }
}

// Assert that the `zipped` iterator yields the first `count` outputs of Iterator.zip.
// Assumes `inputs` is an array of arrays, each with length >= `count`.
// Advances `zipped` by `count` steps.
function assertZipped(zipped: any, inputs: any, count: any, label: any): void {
  // Last returned elements array.
  var last: any = null;

  for (var i = 0; i < count; i++) {
    var itemLabel = label + ", step " + i;

    var result = zipped.next();
    var value = result.value;

    // Test IteratorResult structure.
    assertIteratorResult(result, value, false, itemLabel);

    // Ensure value is a new array.
    __t262_notSameValue(value, last, itemLabel + ": returns a new array");
    last = value;

    // Ensure all array elements have the expected value.
    var expected = inputs.map(function (array: any) {
      return array[i];
    });
    __t262_compareArray_assert(value, expected, itemLabel + ": values");

    // Ensure value is a packed array with default data properties.
    assertIsPackedArray(value, itemLabel);
  }
}

// Assert that the `zipped` iterator yields the first `count` outputs of Iterator.zipKeyed.
// Assumes `inputs` is an object whose values are arrays, each with length >= `count`.
// Advances `zipped` by `count` steps.
function assertZippedKeyed(zipped: any, inputs: any, count: any, label: any): void {
  // Last returned elements array.
  var last: any = null;

  var expectedKeys = Object.keys(inputs);

  for (var i = 0; i < count; i++) {
    var itemLabel = label + ", step " + i;

    var result = zipped.next();
    var value = result.value;

    // Test IteratorResult structure.
    assertIteratorResult(result, value, false, itemLabel);

    // Ensure resulting object is a new object.
    __t262_notSameValue(value, last, itemLabel + ": returns a new object");
    last = value;

    // Ensure resulting object has the expected keys and values.
    __t262_compareArray_assert(Reflect.ownKeys(value), expectedKeys, itemLabel + ": result object keys");

    var expectedValues = Object.values(inputs).map(function (array: any) {
      return array[i];
    });
    __t262_compareArray_assert(Object.values(value), expectedValues, itemLabel + ": result object values");

    // Ensure resulting object is a null-prototype mutable object with default data properties.
    _assertIsNullProtoMutableObject(value, itemLabel);
  }
}

function forEachSequenceCombinationKeyed(callback: any): any {
  return forEachSequenceCombination(function (inputs: any, inputsLabel: any, min: any, max: any) {
    var object: any = {};
    for (var i = 0; i < inputs.length; ++i) {
      object["prop_" + i] = inputs[i];
    }
    inputsLabel = "inputs = " + JSON.stringify(object);
    callback(object, inputsLabel, min, max);
  });
}

function forEachSequenceCombination(callback: any): any {
  function test(inputs: any): void {
    if (inputs.length === 0) {
      callback(inputs, "inputs = []", 0, 0);
      return;
    }

    var lengths = inputs.map(function (array: any) {
      return array.length;
    });

    var min = Math.min.apply(null, lengths);
    var max = Math.max.apply(null, lengths);

    var inputsLabel = "inputs = " + JSON.stringify(inputs);

    callback(inputs, inputsLabel, min, max);
  }

  // Yield all prefixes of the string |s|.
  function* prefixes(s: any): any {
    for (var i = 0; i <= s.length; ++i) {
      yield s.slice(0, i);
    }
  }

  // Zip an empty iterable.
  test([]);

  // Zip a single iterator.
  for (var prefix of prefixes("abcd")) {
    test([prefix.split("")]);
  }

  // Zip two iterators.
  for (var prefix1 of prefixes("abcd")) {
    for (var prefix2 of prefixes("efgh")) {
      test([prefix1.split(""), prefix2.split("")]);
    }
  }

  // Zip three iterators.
  for (var prefix1 of prefixes("abcd")) {
    for (var prefix2 of prefixes("efgh")) {
      for (var prefix3 of prefixes("ijkl")) {
        test([prefix1.split(""), prefix2.split(""), prefix3.split("")]);
      }
    }
  }
}

// ─── wellKnownIntrinsicObjects.js port (2026-11-10) ───
//
// The stock file evaluates each record's `source` string with
// `new Function("return " + source)()` inside a try/catch. tr compiles
// ahead of time, so the evaluator becomes a switch that maps each of
// the table's source strings to the same expression written out
// statically; it runs inside the same try/catch, and a source that
// throws (an unimplemented global, a missing method) leaves the
// record's value undefined exactly as in the stock harness. The
// records themselves, the lookup function and its two throws are
// unchanged. The switch is generated from the stock table: every
// source string has exactly one case, and an unknown one throws.
function __t262_wkioEval(source: string): any {
  switch (source) {
    case "AggregateError":
      return AggregateError;
    case "Array":
      return Array;
    case "ArrayBuffer":
      return ArrayBuffer;
    case "Object.getPrototypeOf([][Symbol.iterator]())":
      return Object.getPrototypeOf([][Symbol.iterator]());
    case "":
      return undefined;
    case "(async function() {}).constructor":
      return (async function() {}).constructor;
    case "(async function* () {}).constructor":
      return (async function* () {}).constructor;
    case "Object.getPrototypeOf(async function* () {}).prototype":
      return Object.getPrototypeOf(async function* () {}).prototype;
    case "Object.getPrototypeOf(Object.getPrototypeOf(async function* () {}).prototype)":
      return Object.getPrototypeOf(Object.getPrototypeOf(async function* () {}).prototype);
    case "Atomics":
      return Atomics;
    case "BigInt":
      return BigInt;
    case "BigInt64Array":
      return BigInt64Array;
    case "BigUint64Array":
      return BigUint64Array;
    case "Boolean":
      return Boolean;
    case "DataView":
      return DataView;
    case "Date":
      return Date;
    case "decodeURI":
      return decodeURI;
    case "decodeURIComponent":
      return decodeURIComponent;
    case "encodeURI":
      return encodeURI;
    case "encodeURIComponent":
      return encodeURIComponent;
    case "Error":
      return Error;
    case "eval":
      return eval;
    case "EvalError":
      return EvalError;
    case "FinalizationRegistry":
      return FinalizationRegistry;
    case "Float32Array":
      return Float32Array;
    case "Float64Array":
      return Float64Array;
    case "Function":
      return Function;
    case "(function* () {}).constructor":
      return (function* () {}).constructor;
    case "Object.getPrototypeOf(function * () {}).prototype":
      return Object.getPrototypeOf(function * () {}).prototype;
    case "Int8Array":
      return Int8Array;
    case "Int16Array":
      return Int16Array;
    case "Int32Array":
      return Int32Array;
    case "isFinite":
      return isFinite;
    case "isNaN":
      return isNaN;
    case "typeof Iterator !== \"undefined\" ? Iterator : Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())).constructor":
      return typeof Iterator !== "undefined" ? Iterator : Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())).constructor;
    case "Object.getPrototypeOf(Iterator.from([]).drop(0))":
      return Object.getPrototypeOf(Iterator.from([]).drop(0));
    case "JSON":
      return JSON;
    case "Map":
      return Map;
    case "Object.getPrototypeOf(new Map()[Symbol.iterator]())":
      return Object.getPrototypeOf(new Map()[Symbol.iterator]());
    case "Math":
      return Math;
    case "Number":
      return Number;
    case "Object":
      return Object;
    case "parseFloat":
      return parseFloat;
    case "parseInt":
      return parseInt;
    case "Promise":
      return Promise;
    case "Proxy":
      return Proxy;
    case "RangeError":
      return RangeError;
    case "ReferenceError":
      return ReferenceError;
    case "Reflect":
      return Reflect;
    case "RegExp":
      return RegExp;
    case "Object.getPrototypeOf(RegExp.prototype[Symbol.matchAll](\"\"))":
      return Object.getPrototypeOf(RegExp.prototype[Symbol.matchAll](""));
    case "Set":
      return Set;
    case "Object.getPrototypeOf(new Set()[Symbol.iterator]())":
      return Object.getPrototypeOf(new Set()[Symbol.iterator]());
    case "SharedArrayBuffer":
      return SharedArrayBuffer;
    case "String":
      return String;
    case "Object.getPrototypeOf(new String()[Symbol.iterator]())":
      return Object.getPrototypeOf(new String()[Symbol.iterator]());
    case "Symbol":
      return Symbol;
    case "SyntaxError":
      return SyntaxError;
    case "(function() { \"use strict\"; return Object.getOwnPropertyDescriptor(arguments, \"callee\").get })()":
      return (function() { "use strict"; return Object.getOwnPropertyDescriptor(arguments, "callee").get })();
    case "Object.getPrototypeOf(Uint8Array)":
      return Object.getPrototypeOf(Uint8Array);
    case "TypeError":
      return TypeError;
    case "Uint8Array":
      return Uint8Array;
    case "Uint8ClampedArray":
      return Uint8ClampedArray;
    case "Uint16Array":
      return Uint16Array;
    case "Uint32Array":
      return Uint32Array;
    case "URIError":
      return URIError;
    case "WeakMap":
      return WeakMap;
    case "WeakRef":
      return WeakRef;
    case "WeakSet":
      return WeakSet;
    case "Object.getPrototypeOf(Iterator.from({ [Symbol.iterator](){ return {}; } }))":
      return Object.getPrototypeOf(Iterator.from({ [Symbol.iterator](){ return {}; } }));
    case "escape":
      return escape;
    case "unescape":
      return unescape;
    case "Intl":
      return Intl;
    case "Intl.Collator":
      return Intl.Collator;
    case "Intl.DateTimeFormat":
      return Intl.DateTimeFormat;
    case "Intl.DisplayNames":
      return Intl.DisplayNames;
    case "Intl.DurationFormat":
      return Intl.DurationFormat;
    case "Intl.ListFormat":
      return Intl.ListFormat;
    case "Intl.Locale":
      return Intl.Locale;
    case "Intl.NumberFormat":
      return Intl.NumberFormat;
    case "Intl.PluralRules":
      return Intl.PluralRules;
    case "Intl.RelativeTimeFormat":
      return Intl.RelativeTimeFormat;
    case "Intl.Segmenter":
      return Intl.Segmenter;
    case "Object.getPrototypeOf(new Intl.Segmenter().segment()[Symbol.iterator]())":
      return Object.getPrototypeOf(new Intl.Segmenter().segment()[Symbol.iterator]());
    case "Object.getPrototypeOf(new Intl.Segmenter().segment())":
      return Object.getPrototypeOf(new Intl.Segmenter().segment());
    case "Temporal":
      return Temporal;
  }
  throw new Test262Error("wellKnownIntrinsicObjects port has no static form for " + source);
}

const WellKnownIntrinsicObjects: any[] = [
  { name: "%AggregateError%", source: "AggregateError" },
  { name: "%Array%", source: "Array" },
  { name: "%ArrayBuffer%", source: "ArrayBuffer" },
  { name: "%ArrayIteratorPrototype%", source: "Object.getPrototypeOf([][Symbol.iterator]())" },
  { name: "%AsyncFromSyncIteratorPrototype%", source: "" },
  { name: "%AsyncFunction%", source: "(async function() {}).constructor" },
  { name: "%AsyncGeneratorFunction%", source: "(async function* () {}).constructor" },
  { name: "%AsyncGeneratorPrototype%", source: "Object.getPrototypeOf(async function* () {}).prototype" },
  { name: "%AsyncIteratorPrototype%", source: "Object.getPrototypeOf(Object.getPrototypeOf(async function* () {}).prototype)" },
  { name: "%Atomics%", source: "Atomics" },
  { name: "%BigInt%", source: "BigInt" },
  { name: "%BigInt64Array%", source: "BigInt64Array" },
  { name: "%BigUint64Array%", source: "BigUint64Array" },
  { name: "%Boolean%", source: "Boolean" },
  { name: "%DataView%", source: "DataView" },
  { name: "%Date%", source: "Date" },
  { name: "%decodeURI%", source: "decodeURI" },
  { name: "%decodeURIComponent%", source: "decodeURIComponent" },
  { name: "%encodeURI%", source: "encodeURI" },
  { name: "%encodeURIComponent%", source: "encodeURIComponent" },
  { name: "%Error%", source: "Error" },
  { name: "%eval%", source: "eval" },
  { name: "%EvalError%", source: "EvalError" },
  { name: "%FinalizationRegistry%", source: "FinalizationRegistry" },
  { name: "%Float32Array%", source: "Float32Array" },
  { name: "%Float64Array%", source: "Float64Array" },
  { name: "%ForInIteratorPrototype%", source: "" },
  { name: "%Function%", source: "Function" },
  { name: "%GeneratorFunction%", source: "(function* () {}).constructor" },
  { name: "%GeneratorPrototype%", source: "Object.getPrototypeOf(function * () {}).prototype" },
  { name: "%Int8Array%", source: "Int8Array" },
  { name: "%Int16Array%", source: "Int16Array" },
  { name: "%Int32Array%", source: "Int32Array" },
  { name: "%isFinite%", source: "isFinite" },
  { name: "%isNaN%", source: "isNaN" },
  { name: "%Iterator%", source: "typeof Iterator !== \"undefined\" ? Iterator : Object.getPrototypeOf(Object.getPrototypeOf([][Symbol.iterator]())).constructor" },
  { name: "%IteratorHelperPrototype%", source: "Object.getPrototypeOf(Iterator.from([]).drop(0))" },
  { name: "%JSON%", source: "JSON" },
  { name: "%Map%", source: "Map" },
  { name: "%MapIteratorPrototype%", source: "Object.getPrototypeOf(new Map()[Symbol.iterator]())" },
  { name: "%Math%", source: "Math" },
  { name: "%Number%", source: "Number" },
  { name: "%Object%", source: "Object" },
  { name: "%parseFloat%", source: "parseFloat" },
  { name: "%parseInt%", source: "parseInt" },
  { name: "%Promise%", source: "Promise" },
  { name: "%Proxy%", source: "Proxy" },
  { name: "%RangeError%", source: "RangeError" },
  { name: "%ReferenceError%", source: "ReferenceError" },
  { name: "%Reflect%", source: "Reflect" },
  { name: "%RegExp%", source: "RegExp" },
  { name: "%RegExpStringIteratorPrototype%", source: "Object.getPrototypeOf(RegExp.prototype[Symbol.matchAll](\"\"))" },
  { name: "%Set%", source: "Set" },
  { name: "%SetIteratorPrototype%", source: "Object.getPrototypeOf(new Set()[Symbol.iterator]())" },
  { name: "%SharedArrayBuffer%", source: "SharedArrayBuffer" },
  { name: "%String%", source: "String" },
  { name: "%StringIteratorPrototype%", source: "Object.getPrototypeOf(new String()[Symbol.iterator]())" },
  { name: "%Symbol%", source: "Symbol" },
  { name: "%SyntaxError%", source: "SyntaxError" },
  { name: "%ThrowTypeError%", source: "(function() { \"use strict\"; return Object.getOwnPropertyDescriptor(arguments, \"callee\").get })()" },
  { name: "%TypedArray%", source: "Object.getPrototypeOf(Uint8Array)" },
  { name: "%TypeError%", source: "TypeError" },
  { name: "%Uint8Array%", source: "Uint8Array" },
  { name: "%Uint8ClampedArray%", source: "Uint8ClampedArray" },
  { name: "%Uint16Array%", source: "Uint16Array" },
  { name: "%Uint32Array%", source: "Uint32Array" },
  { name: "%URIError%", source: "URIError" },
  { name: "%WeakMap%", source: "WeakMap" },
  { name: "%WeakRef%", source: "WeakRef" },
  { name: "%WeakSet%", source: "WeakSet" },
  { name: "%WrapForValidIteratorPrototype%", source: "Object.getPrototypeOf(Iterator.from({ [Symbol.iterator](){ return {}; } }))" },
  { name: "%escape%", source: "escape" },
  { name: "%unescape%", source: "unescape" },
  { name: "%Intl%", source: "Intl" },
  { name: "%Intl.Collator%", source: "Intl.Collator" },
  { name: "%Intl.DateTimeFormat%", source: "Intl.DateTimeFormat" },
  { name: "%Intl.DisplayNames%", source: "Intl.DisplayNames" },
  { name: "%Intl.DurationFormat%", source: "Intl.DurationFormat" },
  { name: "%Intl.ListFormat%", source: "Intl.ListFormat" },
  { name: "%Intl.Locale%", source: "Intl.Locale" },
  { name: "%Intl.NumberFormat%", source: "Intl.NumberFormat" },
  { name: "%Intl.PluralRules%", source: "Intl.PluralRules" },
  { name: "%Intl.RelativeTimeFormat%", source: "Intl.RelativeTimeFormat" },
  { name: "%Intl.Segmenter%", source: "Intl.Segmenter" },
  { name: "%IntlSegmentIteratorPrototype%", source: "Object.getPrototypeOf(new Intl.Segmenter().segment()[Symbol.iterator]())" },
  { name: "%IntlSegmentsPrototype%", source: "Object.getPrototypeOf(new Intl.Segmenter().segment())" },
  { name: "%Temporal%", source: "Temporal" },
];

WellKnownIntrinsicObjects.forEach((wkio: any) => {
  var actual: any;

  try {
    actual = __t262_wkioEval(wkio.source);
  } catch (exception) {
    // Nothing to do here.
  }

  wkio.value = actual;
});

// Returns a well-known intrinsic object, if the implementation provides it.
// Otherwise, throws.
function getWellKnownIntrinsicObject(key: any): any {
  for (var ix = 0; ix < WellKnownIntrinsicObjects.length; ix++) {
    if (WellKnownIntrinsicObjects[ix].name === key) {
      var value = WellKnownIntrinsicObjects[ix].value;
      if (value !== undefined) return value;
      throw new Test262Error("this implementation could not obtain " + key);
    }
  }
  throw new Test262Error("unknown well-known intrinsic " + key);
}

// ─── sm/assertThrowsValue.js port (2026-09-08) ───
//
// Same-name top-level definition, like the decimalToHexString family:
// the case's bare call resolves against the prepended harness. The
// stock body compares the THROWN VALUE (not its constructor), which
// is the whole point of the helper — sm cases throw plain values.
function assertThrowsValue(f: any, val: any, msg: any = undefined): void {
  let threw = false;
  let thrown: any = undefined;
  try {
    f();
  } catch (exc: any) {
    threw = true;
    thrown = exc;
  }
  if (threw) {
    __t262_sameValue(thrown, val, msg);
    return;
  }
  let fullmsg = "Assertion failed: expected exception, no exception thrown";
  if (msg !== undefined) {
    fullmsg = fullmsg + " - " + String(msg);
  }
  throw new Test262Error(fullmsg);
}

// ─── sm/non262-Math-shell.js port (2026-09-08) ───
//
// `assertNear(a, b, tolerance = 1)` compares two doubles by how many
// representable values lie between them, not by an absolute epsilon —
// which is the whole reason the sm Math suite reaches for it. The
// port keeps that meaning exactly: the same Float64Array/Uint32Array
// aliasing, the same endianness probe, and the same three self-checks
// the stock shell runs at load time (they verify the bit arithmetic
// rather than anything about the case, so dropping them would make a
// broken `diff` look like a passing suite).
//
// `ONE_PLUS_EPSILON` / `ONE_MINUS_EPSILON` are the shell's own
// constants, defined here under the same names the cases spell.
const ONE_PLUS_EPSILON = 1 + Math.pow(2, -52);
const ONE_MINUS_EPSILON = 1 - Math.pow(2, -53);

const __t262_near_f = new Float64Array([0, 0]);
const __t262_near_u = new Uint32Array(__t262_near_f.buffer);
// 0 for little-endian, 1 for big-endian — settled by the probe below.
var __t262_near_endian = 0;

// The difference between the IEEE 754 bit patterns of a and b.
// Meaningful when both are finite and share a sign: 0 when they are
// equal, otherwise one more than the count of representable values
// between them.
function __t262_ulp_diff(a: number, b: number): number {
  __t262_near_f[0] = a;
  __t262_near_f[1] = b;
  const hi = __t262_near_u[3 - __t262_near_endian] - __t262_near_u[1 - __t262_near_endian];
  const lo = __t262_near_u[2 + __t262_near_endian] - __t262_near_u[0 + __t262_near_endian];
  return Math.abs(hi * 0x100000000 + lo);
}

// The exact wrong answer a big-endian platform gives for diff(2, 4).
if (__t262_ulp_diff(2, 4) === 0x100000) {
  __t262_near_endian = 1;
}

function __t262_near_selfcheck(a: number, b: number, expect: number, detail: string): void {
  const result = __t262_ulp_diff(a, b);
  if (result === expect) {
    return;
  }
  throw new Test262Error(
    "Expected diff(" + String(a) + ", " + String(b) + ") to be " + String(expect) +
      " but got " + String(result) + " [" + detail + "]",
  );
}

__t262_near_selfcheck(2, 4, 0x10000000000000, "wanted 0x10000000000000");
__t262_near_selfcheck(0, Number.MIN_VALUE, 1, "0 vs. Number.MIN_VALUE");
__t262_near_selfcheck(1, ONE_PLUS_EPSILON, 1, "1 vs. ONE_PLUS_EPSILON");
__t262_near_selfcheck(1, ONE_MINUS_EPSILON, 1, "1 vs. ONE_MINUS_EPSILON");

function assertNear(a: number, b: number, tolerance: number = 1): void {
  if (!Number.isFinite(b)) {
    throw new Test262Error(
      "second argument to assertNear (expected value) must be a finite number",
    );
  }
  if (Number.isNaN(a)) {
    throw new Test262Error("got NaN, expected a number near " + String(b));
  }
  if (!Number.isFinite(a)) {
    if (b * Math.sign(a) < Number.MAX_VALUE) {
      throw new Test262Error("got " + String(a) + ", expected a number near " + String(b));
    }
    return;
  }
  // When the two do not share a sign bit `diff` answers something
  // huge, so a zero expectation takes the sign of what we got.
  const target = b === 0 ? a * 0 : b;
  const err = __t262_ulp_diff(a, target);
  if (err > tolerance) {
    throw new Test262Error(
      "got " + String(a) + ", expected a number near " + String(b) +
        " (relative error: " + String(err) + ")",
    );
  }
}

// temporalHelpers.js — the OBSERVER subset only (rotation 642). The
// stock file is Temporal's whole helper library; the Array.fromAsync
// and Iterator.from cases that include it use just these four (the
// property-bag observer needs the primitive observer). The runner
// admits the include per case only when every `TemporalHelpers.<m>`
// the case names is one of these, so a Temporal case still reports
// the helper it is missing rather than dying inside the port.
// Ported faithfully from harness/temporalHelpers.js; bun runs the
// same port.
const __t262_ASCII_IDENTIFIER = /^[$_a-zA-Z][$_a-zA-Z0-9]*$/u;
function __t262_formatPropertyName(propertyKey: any, objectName: any = ""): any {
  switch (typeof propertyKey) {
    case "symbol":
      if (Symbol.keyFor(propertyKey) !== undefined) {
        return `${objectName}[Symbol.for('${Symbol.keyFor(propertyKey)}')]`;
      } else if (propertyKey.description.startsWith("Symbol.")) {
        return `${objectName}[${propertyKey.description}]`;
      } else {
        return `${objectName}[Symbol('${propertyKey.description}')]`;
      }
    case "string":
      if (propertyKey !== String(Number(propertyKey))) {
        if (__t262_ASCII_IDENTIFIER.test(propertyKey)) {
          return objectName ? `${objectName}.${propertyKey}` : propertyKey;
        }
        return `${objectName}['${propertyKey.replace(/'/g, "\\'")}']`;
      }
      // fall through
    default:
      // integer or string integer-index
      return `${objectName}[${propertyKey}]`;
  }
}
const TemporalHelpers: any = {
  /*
   * observeProperty(calls, object, propertyName, value):
   *
   * Defines an own property @object.@propertyName with value @value, that
   * will log any calls to its accessors to the array @calls.
   */
  observeProperty(calls: any, object: any, propertyName: any, value: any, objectName: any = "") {
    Object.defineProperty(object, propertyName, {
      get() {
        calls.push(`get ${__t262_formatPropertyName(propertyName, objectName)}`);
        return value;
      },
      set() {
        calls.push(`set ${__t262_formatPropertyName(propertyName, objectName)}`);
      },
    });
  },
  /*
   * observeMethod(calls, object, propertyName, value):
   *
   * Defines an own property @object.@propertyName with value @value, that
   * will log any calls of @value to the array @calls.
   */
  observeMethod(calls: any, object: any, propertyName: any, objectName: any = "") {
    const method = object[propertyName];
    object[propertyName] = function () {
      calls.push(`call ${__t262_formatPropertyName(propertyName, objectName)}`);
      return method.apply(object, arguments);
    };
  },
  /*
   * propertyBagObserver(calls, propertyBag, objectName, skipToPrimitive):
   *
   * Returns a proxy of @propertyBag that logs every operation on it to
   * @calls, primitive property values wrapped in a toPrimitiveObserver
   * (unless the key is in @skipToPrimitive).
   */
  propertyBagObserver(calls: any, propertyBag: any, objectName: any, skipToPrimitive: any) {
    return new Proxy(propertyBag, {
      ownKeys(target: any) {
        calls.push(`ownKeys ${objectName}`);
        return Reflect.ownKeys(target);
      },
      getOwnPropertyDescriptor(target: any, key: any) {
        calls.push(`getOwnPropertyDescriptor ${__t262_formatPropertyName(key, objectName)}`);
        return Reflect.getOwnPropertyDescriptor(target, key);
      },
      get(target: any, key: any, receiver: any) {
        calls.push(`get ${__t262_formatPropertyName(key, objectName)}`);
        const result = Reflect.get(target, key, receiver);
        if (result === undefined) {
          return undefined;
        }
        if ((result !== null && typeof result === "object") || typeof result === "function") {
          return result;
        }
        if (skipToPrimitive && skipToPrimitive.indexOf(key) >= 0) {
          return result;
        }
        return TemporalHelpers.toPrimitiveObserver(calls, result, `${__t262_formatPropertyName(key, objectName)}`);
      },
      has(target: any, key: any) {
        calls.push(`has ${__t262_formatPropertyName(key, objectName)}`);
        return Reflect.has(target, key);
      },
    });
  },
  /*
   * toPrimitiveObserver(calls, primitiveValue, propertyName):
   *
   * Returns an object that will append logs of any Gets or Calls of its
   * valueOf or toString properties to the array @calls. Both return the
   * actual primitiveValue.
   */
  toPrimitiveObserver(calls: any, primitiveValue: any, propertyName: any) {
    return {
      get valueOf() {
        calls.push(`get ${propertyName}.valueOf`);
        return function () {
          calls.push(`call ${propertyName}.valueOf`);
          return primitiveValue;
        };
      },
      get toString() {
        calls.push(`get ${propertyName}.toString`);
        return function () {
          calls.push(`call ${propertyName}.toString`);
          if (primitiveValue === undefined) return undefined;
          return primitiveValue.toString();
        };
      },
    };
  },
};
