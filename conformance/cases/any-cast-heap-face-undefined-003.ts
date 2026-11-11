// an `undefined` asserted out of `any` into a Map, a Set, an array or
// a class instance reads as undefined in every binding it lands in
class Foo {
  size = 3;
}
const u: any = process.argv.length > 100 ? 1 : undefined;

const cm = u as Map<string, number>;
const cs = u as Set<number>;
const ca = u as number[];
const cf = u as Foo;
console.log("const map", cm === undefined, typeof cm, cm ?? "fallback", cm?.size);
console.log("const set", cs === undefined, typeof cs, cs ?? "fallback", cs?.size);
console.log("const arr", ca === undefined, typeof ca, ca ?? "fallback", ca?.length);
console.log("const foo", cf === undefined, typeof cf, cf ?? "fallback", cf?.size);

let lm = u as Map<string, number>;
let ls = u as Set<number>;
let la = u as number[];
let lf = u as Foo;
console.log("let map", lm === undefined, typeof lm, lm ?? "fallback", lm?.size);
console.log("let set", ls === undefined, typeof ls, ls ?? "fallback", ls?.size);
console.log("let arr", la === undefined, typeof la, la ?? "fallback", la?.length);
console.log("let foo", lf === undefined, typeof lf, lf ?? "fallback", lf?.size);

function readsTop(): void {
  console.log("fn const map", cm === undefined, typeof cm, cm ?? "fallback", cm?.size);
  console.log("fn const set", cs === undefined, typeof cs, cs ?? "fallback", cs?.size);
  console.log("fn const arr", ca === undefined, typeof ca, ca ?? "fallback", ca?.length);
  console.log("fn const foo", cf === undefined, typeof cf, cf ?? "fallback", cf?.size);
  console.log("fn let map", lm === undefined, typeof lm, lm ?? "fallback", lm?.size);
  console.log("fn let set", ls === undefined, typeof ls, ls ?? "fallback", ls?.size);
  console.log("fn let arr", la === undefined, typeof la, la ?? "fallback", la?.length);
  console.log("fn let foo", lf === undefined, typeof lf, lf ?? "fallback", lf?.size);
}
readsTop();

function locals(): void {
  const m = u as Map<string, number>;
  const s = u as Set<number>;
  const a = u as number[];
  const f = u as Foo;
  console.log("local map", m === undefined, typeof m, m ?? "fallback", m?.size);
  console.log("local set", s === undefined, typeof s, s ?? "fallback", s?.size);
  console.log("local arr", a === undefined, typeof a, a ?? "fallback", a?.length);
  console.log("local foo", f === undefined, typeof f, f ?? "fallback", f?.size);
}
locals();

function params(m: Map<string, number>, s: Set<number>, a: number[], f: Foo): void {
  console.log("param map", m === undefined, typeof m, m ?? "fallback", m?.size);
  console.log("param set", s === undefined, typeof s, s ?? "fallback", s?.size);
  console.log("param arr", a === undefined, typeof a, a ?? "fallback", a?.length);
  console.log("param foo", f === undefined, typeof f, f ?? "fallback", f?.size);
}
params(u as Map<string, number>, u as Set<number>, u as number[], u as Foo);

function retMap(): Map<string, number> {
  return u as Map<string, number>;
}
function retSet(): Set<number> {
  return u as Set<number>;
}
function retArr(): number[] {
  return u as number[];
}
const rm = retMap();
const rs = retSet();
const ra = retArr();
console.log("ret map", rm === undefined, typeof rm, rm ?? "fallback", rm?.size);
console.log("ret set", rs === undefined, typeof rs, rs ?? "fallback", rs?.size);
console.log("ret arr", ra === undefined, typeof ra, ra ?? "fallback", ra?.length);
