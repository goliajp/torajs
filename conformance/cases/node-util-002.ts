// node:util: promisify, callbackify, inherits, deprecate, isDeepStrictEqual, types and parseArgs,
// through the namespace and named imports
import * as util from "node:util";
import { callbackify, deprecate, inherits, isDeepStrictEqual, parseArgs, promisify, stripVTControlCharacters } from "node:util";
import { formatWithOptions } from "util";
import * as typesModule from "node:util/types";

const types = util.types;
console.log(types.isDate === typesModule.isDate, typeof typesModule.isPromise);
function nodeStyle(n: number, cb: (err: any, v?: any) => void): void {
  if (n < 0) cb(new RangeError("negative"));
  else cb(null, n * 2);
}
const p = promisify(nodeStyle);
console.log(typeof p, p.name, p.length, p !== nodeStyle);
console.log(promisify(nodeStyle) === promisify(nodeStyle), promisify(p) === p);
function withCustom(): void {}
(withCustom as any)[promisify.custom] = (): Promise<string> => Promise.resolve("custom");
console.log(promisify(withCustom) === (withCustom as any)[promisify.custom], typeof promisify.custom);
async function asyncDouble(n: number): Promise<number> {
  if (n === 0) throw null;
  if (n < 0) throw new Error("neg");
  return n * 2;
}
const cbd = callbackify(asyncDouble);
console.log(cbd.name, cbd.length);
function Animal(this: any, name: string) {
  this.name = name;
}
Animal.prototype.speak = function (this: any): string {
  return this.name + " makes a sound";
};
function Dog(this: any, name: string) {
  Animal.call(this, name);
}
inherits(Dog, Animal);
const dog = new (Dog as any)("Rex");
console.log(dog.speak(), (Dog as any).super_ === Animal, dog instanceof Animal);
try {
  inherits(Dog, null);
} catch (e: any) {
  console.log(e.name, e.code, e.message);
}
try {
  promisify(5 as any);
} catch (e: any) {
  console.log(e.name, e.code, e.message);
}
const old = deprecate((a: number, b: number) => a + b, "add() is deprecated", "DEP_ADD");
console.log(old(1, 2), old(3, 4));
console.log(isDeepStrictEqual({ a: [1, 2] }, { a: [1, 2] }), isDeepStrictEqual([1], ["1"]), isDeepStrictEqual(new Set([1]), new Set([1])));
console.log(isDeepStrictEqual(NaN, NaN), isDeepStrictEqual(0, -0), isDeepStrictEqual({ a: 1 }, { a: 1, b: undefined }));
const samples: any[] = [new Date(), /re/, new Map(), new Set(), new WeakMap(), new WeakSet(), Promise.resolve(1), new TypeError("t"),
  new Uint8Array(1), new Float64Array(1), new ArrayBuffer(1), new DataView(new ArrayBuffer(1)), async () => 1, function* g() {}, Object(1), Object("s"), {}, [], null, 5, Object.create(Date.prototype)];
const names = ["isDate", "isRegExp", "isMap", "isSet", "isWeakMap", "isWeakSet", "isPromise", "isNativeError", "isTypedArray", "isUint8Array",
  "isArrayBuffer", "isAnyArrayBuffer", "isDataView", "isArrayBufferView", "isAsyncFunction", "isGeneratorFunction", "isBoxedPrimitive", "isNumberObject", "isStringObject"];
for (const n of names) {
  const f = (types as any)[n];
  console.log(n, samples.map((s: any) => (f(s) ? 1 : 0)).join(""));
}
function* gen() {}
console.log(types.isGeneratorObject(gen()), types.isGeneratorObject({}), types.isMapIterator(new Map().keys()), types.isSetIterator(new Set().values()));
class SubPromise extends Promise<number> {}
const rejected = Promise.reject(new Error("late"));
console.log(types.isPromise(rejected), types.isPromise(new SubPromise((r) => r(1))), types.isPromise(Promise.prototype), types.isPromise({ then() {} }));
rejected.catch((e: any) => console.log("late catch", e.message));
console.log(types.isRegExp(RegExp.prototype), types.isRegExp(/x/), types.isRegExp(Object.create(RegExp.prototype)));
async function asyncDecl(): Promise<void> {}
const asyncShort = { async m(): Promise<void> {} };
async function* asyncGen(): AsyncGenerator<number> {}
class WithStatic {
  static async s(): Promise<void> {}
}
console.log(types.isAsyncFunction(asyncDecl), types.isAsyncFunction(asyncShort.m), types.isAsyncFunction(asyncGen), types.isAsyncFunction(WithStatic.s));
console.log(types.isGeneratorFunction(asyncDecl), types.isGeneratorFunction(asyncShort.m), types.isGeneratorFunction(asyncGen), types.isGeneratorFunction(WithStatic.s));
console.log(types.isGeneratorFunction(gen), types.isAsyncFunction(gen), types.isGeneratorObject(gen), isDeepStrictEqual(gen, gen));
console.log(JSON.stringify(stripVTControlCharacters("\u001b[31mred\u001b[39m plain \u001b[1mbold\u001b[22m")));
console.log(formatWithOptions({ compact: false }, "%O and %s", { a: 1 }, "s"));
try {
  formatWithOptions(null as any, "x");
} catch (e: any) {
  console.log(e.code, e.message);
}
p(21).then((v: any) => console.log("promisified", v));
p(-1).catch((e: any) => console.log("promisified err", e.name, e.message));
cbd(5, (err: any, v: any) => console.log("callbackified", err, v));
cbd(-1, (err: any, v: any) => console.log("callbackified err", err.message, v));
cbd(0, (err: any) => console.log("falsy", err.code, err.reason));
const opts: any = {
  verbose: { type: "boolean", short: "v" },
  name: { type: "string", short: "n", default: "anon" },
  tag: { type: "string", short: "t", multiple: true },
  level: { type: "boolean", short: "l", multiple: true },
  color: { type: "boolean" },
};
function run(label: string, config: any): void {
  try {
    const r = parseArgs(config);
    const values = Object.keys(r.values).map((k: string) => k + "=" + JSON.stringify(r.values[k]));
    console.log(label, values.join(" "), JSON.stringify(r.positionals), r.tokens ? JSON.stringify(r.tokens) : "", Object.getPrototypeOf(r.values) === null);
  } catch (e: any) {
    // the configuration checks word their messages differently in Node and Bun
    console.log(label, e.name, e.code, e.code.startsWith("ERR_PARSE_ARGS") ? JSON.stringify(e.message) : "");
  }
}
run("basic", { args: ["-v", "--name", "bob", "-t", "a", "--tag=b"], options: opts });
run("group", { args: ["-vlln", "x"], options: opts });
run("inline-short", { args: ["-nZed", "-tq"], options: opts });
run("positional", { args: ["file.txt", "-v"], options: opts, allowPositionals: true });
run("no-positional", { args: ["file.txt"], options: opts });
run("terminator", { args: ["-v", "--", "-n", "x"], options: opts, allowPositionals: true });
run("unknown", { args: ["--nope"], options: opts });
run("unknown-pos", { args: ["--nope"], options: opts, allowPositionals: true });
run("missing", { args: ["--name"], options: opts });
run("bool-arg", { args: ["--verbose=yes"], options: opts });
run("ambiguous", { args: ["--name", "-x"], options: opts });
run("ambiguous-short", { args: ["-n", "-x"], options: opts });
run("loose", { args: ["--anything", "-q", "pos", "--k=v"], strict: false });
run("tokens", { args: ["-v", "--name=n", "p", "--", "q"], options: opts, tokens: true, allowPositionals: true });
run("negative", { args: ["--no-color", "--verbose"], options: opts, allowNegative: true });
run("negative-bad", { args: ["--no-name"], options: opts, allowNegative: true });
run("bad-type", { args: [], options: { x: { type: "number" } } });
run("bad-short", { args: [], options: { x: { type: "string", short: "xy" } } });
run("bad-default", { args: [], options: { x: { type: "string", default: 1 } } });
run("bad-default-multi", { args: [], options: { x: { type: "boolean", multiple: true, default: [true, "no"] } } });
run("bad-args", { args: "x" });
run("bad-strict", { args: [], strict: "yes" });
run("defaults-multi", { args: [], options: { x: { type: "string", multiple: true, default: ["a", "b"] } } });
