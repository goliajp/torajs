// a conditional choosing between a bigint, symbol or promise and
// `undefined` (or `null`) under its declared type keeps both arms
const far = process.argv.length > 99;
const near = !far;
const b: bigint | undefined = far ? 7n : undefined;
console.log("big-u", b === undefined, typeof b);
const lb: bigint | undefined = near ? 7n : undefined;
console.log("big-live", lb === undefined, typeof lb, lb !== undefined ? lb + 1n : -1n);
const nb: bigint | null = far ? 3n : null;
console.log("big-null", nb === null, nb === undefined, typeof nb);
const ab: bigint | null | undefined = near ? undefined : 2n;
console.log("big-both", ab === undefined, ab === null);
const sy: symbol | undefined = far ? Symbol("s") : undefined;
console.log("sym-u", sy === undefined, typeof sy);
const ls: symbol | undefined = near ? Symbol("t") : undefined;
console.log("sym-live", ls === undefined, typeof ls, ls !== undefined ? ls.toString() : "-");
const p: Promise<number> | undefined = far ? Promise.resolve(1) : undefined;
console.log("prom-u", p === undefined, typeof p);
const lp: Promise<number> | undefined = near ? Promise.resolve(4) : undefined;
if (lp) lp.then((v) => console.log("prom-live", v));
function pick(q: boolean): bigint | undefined {
  return q ? 9n : undefined;
}
console.log("ret", pick(far) === undefined, pick(near));
