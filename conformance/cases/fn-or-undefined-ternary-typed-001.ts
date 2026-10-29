// A choice between a function and undefined keeps the function's type.
type F = (x: number) => number;
const dbl: F = (x) => x * 2;
function pick(b: boolean): F | undefined {
  return b ? dbl : undefined;
}
function k(o?: F): number {
  return o ? o(5) : -1;
}
console.log(k(pick(true)), k(pick(false)), k());
function triple(x: number) {
  return x * 3;
}
function pickDecl(b: boolean) {
  return b ? triple : undefined;
}
const pd = pickDecl(true);
console.log(pd ? pd(2) : "none", pickDecl(false));
function makeAdder(n: number) {
  return n > 0 ? (x: number) => x + n : undefined;
}
const add3 = makeAdder(3);
console.log(add3?.(4), makeAdder(0)?.(4), typeof makeAdder(-1));
let held: F | undefined = Math.random() < 2 ? dbl : undefined;
console.log(held === undefined, held === dbl, held?.(21));
const flip = (b: boolean) => (b ? undefined : dbl);
const fl = flip(false);
console.log(flip(true), fl === dbl, fl?.(1.5));
const table: (F | undefined)[] = [true, false].map((b) => (b ? dbl : undefined));
console.log(table.length, table[0]?.(8), table[1]);
