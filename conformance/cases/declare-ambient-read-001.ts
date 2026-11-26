// reading an erased name looks it up on the global object: a missing
// one throws a catchable ReferenceError, a present one is read as it
// is, whatever type the declaration claimed
declare const x: number;
console.log(typeof x);
try {
  console.log(x);
} catch (e: any) {
  console.log(e instanceof ReferenceError, e.message);
}
(globalThis as any).gx = "str";
declare const gx: number;
console.log(typeof gx, gx + 1);
declare const Math: { floor(x: number): string };
const r = Math.floor(1.5);
console.log(typeof r, r);
