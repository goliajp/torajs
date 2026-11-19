// A member read through `as any` off a value the checker types holds
// whatever the value holds at run time, and a function that returns it
// hands that back as it is, whatever its written return type.
type H = { e: { s: string } };
const src: any = JSON.parse(`{"e":{"q":0,"x":5}}`);

const h1: H = { e: { s: "d" } };
Reflect.set(h1, "e", src.e);
function g1(): string {
  return (h1.e as any).s;
}
const f1 = (): string => (h1.e as any).s;
console.log(typeof g1(), typeof f1(), typeof ((): string => (h1.e as any).s)(), typeof (h1.e as any).s);

const h2: H = { e: { s: "d" } };
Object.assign(h2, src);
function g2(): string {
  return (h2.e as any).s;
}
console.log(typeof g2(), typeof ((): string => (h2.e as any).s)());

const h3: H = JSON.parse(`{"e":{"q":0,"x":5}}`);
const f3 = (): string => (h3.e as any).s;
console.log(typeof f3(), typeof ((): string => (h3.e as any).s)());

function main() {
  const h: H = { e: { s: "d" } };
  Reflect.set(h, "e", src.e);
  const x: string = (h.e as any).s;
  console.log(typeof ((): string => (h.e as any).s)(), typeof x);
}
main();
