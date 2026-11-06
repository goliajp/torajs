// node:assert: every check passing and failing, through the three import forms
import assert, { AssertionError } from "node:assert";
import { strictEqual } from "node:assert/strict";
import * as a from "assert";

function show(label: string, f: () => void): void {
  try {
    f();
    console.log(label, "ok");
  } catch (e: any) {
    const first = String(e.message).split("\n")[0];
    console.log(label, e.name, e.code, first, e.operator, e instanceof assert.AssertionError);
  }
}

class Point {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
}

show("assert", () => assert(1 > 0));
show("assert-fail", () => assert(0));
show("ok", () => assert.ok("x"));
show("ok-fail", () => assert.ok(false));
show("ok-message", () => assert.ok(null, "custom message"));
show("ok-error", () => assert.ok(false, new TypeError("thrown as is")));
show("equal", () => assert.equal(1, 1));
show("equal-nan", () => assert.equal(NaN, NaN));
show("equal-fail", () => assert.equal(1, 2));
show("equal-fail-str", () => assert.equal("a", "b"));
show("equal-fail-obj", () => assert.equal({ a: 1 }, 2));
show("notEqual", () => assert.notEqual(1, 2));
show("notEqual-fail", () => assert.notEqual(1, "1"));
show("strictEqual", () => assert.strictEqual("s", "s"));
show("strictEqual-fail", () => assert.strictEqual(1, 2));
show("strictEqual-fail-zero", () => assert.strictEqual(0, -0));
show("strictEqual-fail-same", () => assert.strictEqual({ a: 1 }, { a: 1 }));
show("strictEqual-fail-ref", () => assert.strictEqual([1, 2], [1, 3]));
show("strictEqual-fail-message", () => assert.strictEqual(1, 2, "mine"));
show("notStrictEqual", () => assert.notStrictEqual(1, "1"));
show("notStrictEqual-fail", () => assert.notStrictEqual("a", "a"));
show("notStrictEqual-fail-long", () => assert.notStrictEqual("hello", "hello"));
show("notStrictEqual-fail-obj", () => {
  const o = { k: 1 };
  assert.notStrictEqual(o, o);
});
show("deepEqual", () => assert.deepEqual({ a: [1, 2], b: { c: 3 } }, { a: [1, 2], b: { c: 3 } }));
show("deepEqual-proto", () => assert.deepEqual(new Point(1), { x: 1 }));
show("deepEqual-fail", () => assert.deepEqual({ a: 1 }, { a: 2 }));
show("notDeepEqual", () => assert.notDeepEqual({ a: 1 }, { a: 2 }));
show("notDeepEqual-fail", () => assert.notDeepEqual([], []));
show("deepStrictEqual", () => assert.deepStrictEqual({ a: [1, { b: 2 }] }, { a: [1, { b: 2 }] }));
show("deepStrictEqual-nan", () => assert.deepStrictEqual(NaN, NaN));
show("deepStrictEqual-map", () => assert.deepStrictEqual(new Map([["k", [1]]]), new Map([["k", [1]]])));
show("deepStrictEqual-set", () => assert.deepStrictEqual(new Set([{ a: 1 }, 2]), new Set([2, { a: 1 }])));
show("deepStrictEqual-date", () => assert.deepStrictEqual(new Date(5), new Date(5)));
show("deepStrictEqual-regexp", () => assert.deepStrictEqual(/a+/g, /a+/g));
show("deepStrictEqual-cycle", () => {
  const x: any = { v: 1 };
  x.self = x;
  const y: any = { v: 1 };
  y.self = y;
  assert.deepStrictEqual(x, y);
});
show("deepStrictEqual-fail", () => assert.deepStrictEqual([1, 2], [1, 3]));
show("deepStrictEqual-fail-prim", () => assert.deepStrictEqual(1, 2));
show("deepStrictEqual-fail-proto", () => assert.deepStrictEqual(new Point(1), { x: 1 }));
show("deepStrictEqual-fail-map", () => assert.deepStrictEqual(new Map([[1, 2]]), new Map([[1, 3]])));
show("deepStrictEqual-fail-set", () => assert.deepStrictEqual(new Set([1]), new Set([2])));
show("deepStrictEqual-fail-date", () => assert.deepStrictEqual(new Date(0), new Date(1)));
show("deepStrictEqual-fail-regexp", () => assert.deepStrictEqual(/a/g, /a/i));
show("deepStrictEqual-fail-cycle", () => {
  const x: any = { v: 1 };
  x.self = x;
  const y: any = { v: 2 };
  y.self = y;
  assert.deepStrictEqual(x, y);
});
show("deepStrictEqual-fail-symbol", () => assert.deepStrictEqual({ s: Symbol("s") }, { s: Symbol("s") }));
const sym = Symbol("k");
show("deepStrictEqual-symbol-key", () => assert.deepStrictEqual({ [sym]: 1 }, { [sym]: 1 }));
show("deepStrictEqual-fail-symbol-key", () => assert.deepStrictEqual({ [sym]: 1 }, { [sym]: 2 }));
show("deepStrictEqual-fail-symbol-key-missing", () => assert.deepStrictEqual({ [sym]: 1 }, {}));
show("deepStrictEqual-fail-nonenumerable", () => {
  const b: any = {};
  Object.defineProperty(b, "a", { value: 1, enumerable: false });
  assert.deepStrictEqual({ a: 1 }, b);
});
show("deepStrictEqual-boxed", () => assert.deepStrictEqual(new Number(1), new Number(1)));
show("deepStrictEqual-fail-boxed-number", () => assert.deepStrictEqual(new Number(1), new Number(2)));
show("deepEqual-fail-boxed-boolean", () => assert.deepEqual(new Boolean(true), new Boolean(false)));
show("deepEqual-fail-boxed-string", () => assert.deepEqual(new String("a"), new String("b")));
show("deepEqual-fail-boxed-vs-object", () => assert.deepEqual(new Number(1), {}));
const bytes = (xs: number[]): ArrayBuffer => new Uint8Array(xs).buffer;
show("deepStrictEqual-arraybuffer", () => assert.deepStrictEqual(bytes([1, 2]), bytes([1, 2])));
show("deepStrictEqual-fail-arraybuffer", () => assert.deepStrictEqual(bytes([1, 2]), bytes([1, 3])));
show("deepEqual-fail-arraybuffer", () => assert.deepEqual(bytes([1]), bytes([2])));
show("deepStrictEqual-dataview", () => assert.deepStrictEqual(new DataView(bytes([1])), new DataView(bytes([1]))));
show("deepStrictEqual-fail-dataview", () => assert.deepStrictEqual(new DataView(bytes([1])), new DataView(bytes([2]))));
show("deepEqual-fail-typedarray-kind", () => assert.deepEqual(new Uint8Array([1]), new Int8Array([1])));
show("deepStrictEqual-fail-typedarray", () => assert.deepStrictEqual(new Uint8Array([1, 2]), new Uint8Array([1, 3])));
show("deepEqual-float-zero", () => assert.deepEqual(new Float64Array([0]), new Float64Array([-0])));
show("deepStrictEqual-fail-float-zero", () => assert.deepStrictEqual(new Float64Array([0]), new Float64Array([-0])));
show("deepStrictEqual-error-cause", () => assert.deepStrictEqual(new Error("x", { cause: 1 }), new Error("x", { cause: 1 })));
show("deepStrictEqual-fail-error-cause", () =>
  assert.deepStrictEqual(new Error("x", { cause: 1 }), new Error("x", { cause: 2 })),
);
show("deepStrictEqual-fail-error-cause-missing", () => assert.deepStrictEqual(new Error("x", { cause: 1 }), new Error("x")));
show("deepEqual-fail-error-cause", () => assert.deepEqual(new Error("x", { cause: 1 }), new Error("x", { cause: 2 })));
show("throws-null", () =>
  assert.throws(() => {
    throw new Error("x");
  }, null as any),
);
show("notDeepStrictEqual", () => assert.notDeepStrictEqual({ a: 1 }, { a: "1" }));
show("notDeepStrictEqual-fail", () => assert.notDeepStrictEqual({ a: 1 }, { a: 1 }));
show("notDeepStrictEqual-fail-empty", () => assert.notDeepStrictEqual({}, {}));
show("throws", () =>
  assert.throws(() => {
    throw new TypeError("bad");
  }),
);
show("throws-class", () =>
  assert.throws(() => {
    throw new TypeError("bad");
  }, TypeError),
);
show("throws-regexp", () =>
  assert.throws(() => {
    throw new Error("bad value");
  }, /value/),
);
show("throws-object", () =>
  assert.throws(
    () => {
      throw new RangeError("out of range");
    },
    { name: "RangeError", message: /range/ },
  ),
);
show("throws-validate", () =>
  assert.throws(
    () => {
      throw new Error("x");
    },
    (e: unknown) => e instanceof Error,
  ),
);
show("throws-fail-none", () => assert.throws(() => {}));
show("throws-fail-none-message", () => assert.throws(() => {}, "need one"));
show("throws-fail-none-class", () => assert.throws(() => {}, TypeError));
show("throws-fail-class", () =>
  assert.throws(() => {
    throw new Error("plain");
  }, TypeError),
);
show("throws-fail-regexp", () =>
  assert.throws(() => {
    throw new Error("x");
  }, /y/),
);
show("throws-fail-object", () =>
  assert.throws(
    () => {
      throw new TypeError("x");
    },
    { name: "RangeError" },
  ),
);
show("throws-fail-validate", () =>
  assert.throws(
    () => {
      throw new Error("x");
    },
    function check(e: unknown) {
      return false;
    },
  ),
);
show("doesNotThrow", () => assert.doesNotThrow(() => 1));
show("doesNotThrow-fail", () =>
  assert.doesNotThrow(() => {
    throw new Error("boom");
  }),
);
show("doesNotThrow-fail-message", () =>
  assert.doesNotThrow(() => {
    throw new Error("boom");
  }, "why"),
);
show("doesNotThrow-other", () =>
  assert.doesNotThrow(() => {
    throw new TypeError("passes through");
  }, RangeError),
);
show("fail", () => assert.fail());
show("fail-message", () => assert.fail("boom"));
show("fail-error", () => assert.fail(new RangeError("as is")));
show("match", () => assert.match("abc", /b/));
show("match-fail", () => assert.match("abc", /x/));
show("match-fail-message", () => assert.match("abc", /x/, "mine"));
show("doesNotMatch", () => assert.doesNotMatch("abc", /x/));
show("doesNotMatch-fail", () => assert.doesNotMatch("abc", /b/));
show("ifError", () => assert.ifError(null));
show("ifError-undefined", () => assert.ifError(undefined));
show("ifError-fail", () => assert.ifError(new Error("e1")));
show("ifError-fail-string", () => assert.ifError("bad"));
show("ifError-fail-object", () => assert.ifError({ a: 1 }));

// the strict forms
show("named-strict", () => strictEqual(1, 1));
show("named-strict-fail", () => strictEqual(1, 2));
show("strict-equal-fail", () => assert.strict.equal(1, "1"));
show("strict-deepEqual-fail", () => assert.strict.deepEqual({ a: 1 }, { a: "1" }));
show("strict-notEqual-fail", () => assert.strict.notEqual(1, 1));
show("namespace", () => a.strictEqual(2, 2));
show("namespace-fail", () => a.deepStrictEqual([1], [2]));
show("namespace-default-fail", () => a.default(false));

const err = new AssertionError({ actual: 1, expected: 2, operator: "strictEqual" });
console.log(err.name, err.code, err.generatedMessage, err.actual, err.expected, err.operator);
console.log(err instanceof Error, String(err).split("\n")[0]);
const own = new AssertionError({ message: "own text" });
console.log(own.message, own.generatedMessage, own.operator);
console.log(assert.strict === assert.strict.strict, typeof assert.strictEqual);

async function promises(): Promise<void> {
  const cases: [string, () => Promise<void>][] = [
    ["rejects", () => assert.rejects(Promise.reject(new TypeError("no")))],
    ["rejects-fn", () => assert.rejects(async () => {
      throw new TypeError("no");
    }, TypeError)],
    ["rejects-fail", () => assert.rejects(async () => {})],
    ["rejects-fail-message", () => assert.rejects(Promise.resolve(1), "need one")],
    ["rejects-fail-class", () => assert.rejects(async () => {
      throw new TypeError("x");
    }, RangeError)],
    ["doesNotReject", () => assert.doesNotReject(Promise.resolve(2))],
    ["doesNotReject-fail", () => assert.doesNotReject(async () => {
      throw new Error("x");
    })],
  ];
  for (const [label, f] of cases) {
    try {
      await f();
      console.log(label, "ok");
    } catch (e: any) {
      const first = String(e.message).split("\n")[0];
      console.log(label, e.name, e.code, first, e.operator, e instanceof assert.AssertionError);
    }
  }
}
promises();
