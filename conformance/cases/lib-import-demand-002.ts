// the properties a built-in module stores on its exports while it
// evaluates are there for whoever reads the export they are stored on
import { strict, deepStrictEqual, AssertionError } from "node:assert";
import { promisify, inspect, types } from "node:util";

const s: any = strict;
console.log(s.equal === s.strictEqual, s.deepEqual === deepStrictEqual, s.strict === strict);
console.log(typeof s.throws, typeof s.rejects, typeof s.match, typeof s.ifError, typeof s.fail);
console.log(s.AssertionError === AssertionError, Object.keys(s).includes("notDeepEqual"));

s.deepEqual([1, { a: "x" }], [1, { a: "x" }]);
s.ok(1);
try {
  s.equal(1, "1");
} catch (e: any) {
  console.log(e.name, e.operator, e instanceof s.AssertionError);
}
try {
  s.throws(() => {
    throw new TypeError("boom");
  }, RangeError);
} catch (e: any) {
  console.log(e.name, e.message);
}
s.doesNotMatch("abc", /x/);

console.log(typeof promisify.custom, String(promisify.custom));
console.log(String(inspect.custom), typeof inspect.defaultOptions, inspect.defaultOptions.depth);
console.log(types.isDate(new Date(0)), types.isRegExp(/x/), types.isMap(new Set()), Object.keys(types).length > 20);

const later = promisify((n: number, cb: (err: Error | null, v?: number) => void) => cb(null, n * 2));
later(21).then((v: number) => console.log("promisified", v));
