// a namespace static the checker types as answering a Number lowers to a
// double kernel: the slot that receives it is a double slot
const a: number = Number.parseFloat("1.5");
console.log(a + 1, a * 2, a);
const b: number = Number.parseInt("7");
console.log(b + 1, b / 2);
const c: number = Number.parseInt("x");
const d: number = Number["parseInt"]("x");
console.log(c, d, Number.isNaN(c));
function inFn(s: string): number {
  const n: number = Number.parseFloat(s);
  return n + 1;
}
console.log(inFn("1.5"));
let acc = 0;
for (let i = 0; i < 3; i++) {
  const n: number = Number.parseFloat("0.5");
  acc += n;
}
console.log(acc);
function ret(): number {
  return Number.parseFloat("1.5");
}
function arg(x: number): number {
  return x + 1;
}
console.log(ret() + 1, arg(Number.parseFloat("1.5")));
const u = Number.parseFloat("1.5");
const v: number = u;
console.log(v + 1);
let w: number = 0;
w = Number.parseFloat("1.5");
console.log(w + 1);
const e: number = Number["parseFloat"]("1.5");
console.log(e + 1);
const iso = "2020-01-01T00:00:00.500Z";
const f: number = Date.parse(iso);
const g: number = Date["parse"](iso);
console.log(f + 1, g + 1);
const h: number = Date.UTC(2020, 0, 1, 0, 0, 0, 1);
console.log(h + 0.5);
const bad: number = Date.parse("not a date");
console.log(bad, Number.isNaN(bad));
const o1: number = Number?.parseFloat("2.5");
const o2: number = Date?.parse(iso);
console.log(o1 + 1, o2 + 1);
const t0: number = Date.now();
const t1: number = performance.now();
console.log(t0 > 1577836800000, t1 >= 0, Number.isInteger(t0));
