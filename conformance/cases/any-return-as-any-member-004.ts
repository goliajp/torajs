// A member read through `as any` off a value whose layout nothing
// changed answers what the layout holds.
type H = { e: { s: string } };
const h: H = { e: { s: "d" } };
function g(): string {
  return (h.e as any).s;
}
const f = (): string => (h.e as any).s;
console.log(typeof g(), typeof f(), typeof ((): string => (h.e as any).s)(), g() + f());
