// The entries a Map / Set constructor is handed reach a number
// parameter with their fractions intact, whatever shape the iterable
// takes; an all-integer constructor still answers integers. Every
// shape calls its own function, so one shape's widths cannot stand in
// for another's.

function f1(x: number) { console.log("lit", x + 1, typeof x); }
function f2(x: number) { console.log("arrow", x + 1); }
function f3(x: number) { console.log("fresh-set", x + 1); }
function g4(v: number, k: number) { console.log("fresh-map", v + 1, k + 1); }
function f5(x: number) { console.log("untyped", x + 1); }
function g6(v: number, k: number) { console.log("pairs-var", v + 1, k + 1); }
function f7(x: number) { console.log("arr-var", x + 1); }
function g8(v: number, k: number) { console.log("map-copy", v + 1, k + 1); }
function f9(x: number) { console.log("set-copy", x + 1); }
function f10(x: number) { console.log("values", x + 1); }
function f11(x: number) { console.log("keys", x + 1); }
function g12(v: number, k: number) { console.log("map-entries", v + 1, k + 1); }
function g13(v: number, k: number) { console.log("set-entries", v + 1, k + 1); }
function g14(v: number, k: number) { console.log("arr-entries", v + 1, k + 1); }
function f15(x: number) { console.log("arr-values", x + 1); }
function f16(x: number) { console.log("gen", x + 1); }
function g17(v: number, k: number) { console.log("spread", v + 1, k + 1); }
function f18(x: number) { console.log("set-of", x + 1); }
function g19(v: number, k: number) { console.log("ints", v + 1, k + 1); }
function f20(x: number) { console.log("int-set", x + 1); }

const lit: Map<number, number> = new Map([[1, 10], [2, 2.5]]);
lit.forEach(f1);
const lit2: Map<number, number> = new Map([[1, 10], [2, 2.5]]);
lit2.forEach((v) => f2(v));

new Set([3, -0.5]).forEach(f3);
new Map([[1.5, 10], [2, 2.5]]).forEach(g4);

const untyped = new Map([[1, 10], [2, 0.25]]);
untyped.forEach(f5);

const es: [number, number][] = [[1, 10], [2, 2.5]];
new Map(es).forEach(g6);

const xs: number[] = [3, -0.5];
new Set(xs).forEach(f7);

const src: Map<number, number> = new Map();
src.set(2.5, 2.5);
new Map(src).forEach(g8);

const sset: Set<number> = new Set([4, 0.75]);
new Set(sset).forEach(f9);

const vals: Map<number, number> = new Map([[1, 10], [2, 2.5]]);
new Set(vals.values()).forEach(f10);
const keyed: Map<number, number> = new Map([[1.5, 10]]);
new Set(keyed.keys()).forEach(f11);
const ent: Map<number, number> = new Map([[1.5, 0.5]]);
new Map(ent.entries()).forEach(g12);
const sent: Set<number> = new Set([0.25]);
new Map(sent.entries()).forEach(g13);
const arr: number[] = [7, 7.5];
new Map(arr.entries()).forEach(g14);
const arr2: number[] = [8, 8.5];
new Set(arr2.values()).forEach(f15);

function* gen() {
  yield 1;
  yield 1.25;
}
new Set(gen()).forEach(f16);

const es2: [number, number][] = [[1, 10]];
const spread: Map<number, number> = new Map([...es2, [3, 3.5]]);
spread.forEach(g17);

const ofkey: Map<number, number> = new Map([[1.5, 10]]);
for (const [k, v] of ofkey) {
  console.log("of", k + 1, v + 1);
}
const ofset: Set<number> = new Set([4, 0.75]);
for (const v of ofset) {
  f18(v);
}

const ints: Map<number, number> = new Map([[1, 10], [2, 20]]);
ints.forEach(g19);
new Set([5, 6]).forEach(f20);
