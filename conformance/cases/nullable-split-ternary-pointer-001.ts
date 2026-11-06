// a conditional choosing between a pointer value and `undefined` (or
// `null`) under a declared pointer type keeps both spellings: the
// undefined arm reads back as undefined, the live arm as itself
const far = process.argv.length > 99;
const near = !far;
class K {
  v = 1;
}
function show(tag: string, isU: boolean, x: unknown) {
  console.log(tag, isU, typeof x);
}
const m: Map<string, number> | undefined = far ? new Map<string, number>() : undefined;
show("map", m === undefined, m);
console.log(m ? "t" : "f", m ? m.size : -1);
const s: Set<number> | undefined = far ? new Set<number>() : undefined;
show("set", s === undefined, s);
const d: Date | undefined = far ? new Date(0) : undefined;
show("date", d === undefined, d);
const r: RegExp | undefined = far ? /a/ : undefined;
show("re", r === undefined, r);
const a: number[] | undefined = far ? [1] : undefined;
show("arr", a === undefined, a);
const o: { v: number } | undefined = far ? { v: 1 } : undefined;
show("obj", o === undefined, o);
const k: K | undefined = far ? new K() : undefined;
show("cls", k === undefined, k);
const f: ((n: number) => number) | undefined = far ? (n: number) => n : undefined;
show("fn", f === undefined, f);
const m2: Map<string, number> | undefined = !far ? undefined : new Map<string, number>();
show("map2", m2 === undefined, m2);

const lm: Map<string, number> | undefined = near ? new Map<string, number>() : undefined;
if (lm) {
  lm.set("a", 1.5);
  lm.set("b", 2);
  console.log("live-map", lm.get("a"), lm.get("b"), lm.size, lm.get("zz"));
}
const la: number[] | undefined = near ? [] : undefined;
if (la) {
  la.push(1.5);
  la.push(2);
  console.log("live-arr", la[0], la[1], la.length);
}
const la2: number[] | undefined = near ? [3, 4] : undefined;
if (la2) {
  la2.push(0.5);
  console.log("live-arr2", la2.join(","));
}
const ls: string[] | undefined = near ? ["x"] : undefined;
console.log("live-sarr", ls ? ls.length : -1, ls ? ls[0] : "-");
const ld: Date | undefined = near ? new Date(0) : undefined;
console.log("live-date", ld ? ld.getTime() : -1);
const nm: Map<string, number> | null = near ? new Map<string, number>() : null;
if (nm) {
  nm.set("q", 0.25);
  console.log("live-null-map", nm.get("q"), nm === null);
}
const nn: Map<string, number> | null = far ? new Map<string, number>() : null;
console.log("null-map", nn === null, nn === undefined, typeof nn);

function take(q: Map<string, number> | undefined): string {
  return q === undefined ? "u" : "m" + q.size;
}
console.log("arg", take(far ? new Map<string, number>() : undefined));
function ret(): Date | undefined {
  return far ? new Date(0) : undefined;
}
console.log("ret", ret() === undefined);
const box = { m: far ? new Map<string, number>() : undefined };
console.log("field", box.m === undefined);
const arr: (Map<string, number> | undefined)[] = [new Map<string, number>()];
arr[0] = far ? new Map<string, number>() : undefined;
console.log("index", arr[0] === undefined);
let x: Map<string, number> | undefined;
x = far ? new Map<string, number>() : undefined;
console.log("assign", x === undefined, typeof x);
x = new Map<string, number>([["a", 1]]);
x = far ? undefined : x;
console.log("assign-live", x === undefined, x ? x.size : -1);
