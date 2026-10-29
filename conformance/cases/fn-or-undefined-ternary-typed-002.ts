// A function-or-undefined choice read in every kind of position.
type F = (x: number) => number;
function inc(x: number): number { return x + 1; }
function sq(x: number) { return x * x; }
function nullish(o?: F): number { const h = o ?? inc; return h(1); }
let n = 0;
for (let i = 0; i < 9; i++) n += nullish(i % 3 === 0 ? undefined : sq);
console.log(n);
const yes = Math.random() < 2;
const no = !yes;
const k = 4;
const cap = (x: number) => x + k;
console.log(typeof (yes ? inc : undefined), typeof (no ? inc : undefined));
console.log((yes ? inc : undefined) === inc, (no ? inc : undefined) === undefined);
console.log(yes ? cap : undefined, no ? cap : undefined);
const arr = [yes ? sq : undefined, no ? sq : undefined];
console.log(arr.length, arr[0]?.(3), arr[1]);
const box = { f: yes ? cap : undefined, g: no ? cap : undefined };
console.log(box.f?.(1), box.g === undefined);
function anyIn(v: any) { return typeof v === "function" ? v(10) : String(v); }
console.log(anyIn(yes ? sq : undefined), anyIn(no ? sq : undefined));
function id<T>(v: T): T { return v; }
const got = id(yes ? inc : undefined);
console.log(got === inc, got?.(41));
const viaNull = yes ? undefined : null;
console.log(viaNull, (no ? cap : undefined) ?? "fallback");
let acc = 0;
for (let i = 0; i < 4; i++) {
  const pick = i % 2 === 0 ? cap : undefined;
  acc += pick ? pick(i) : 100;
}
console.log(acc);
