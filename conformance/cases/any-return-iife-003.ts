// A field a value of any kind was stored to, read through `as any` in an
// immediately called closure, comes back as it is.
type H = { e: { s: string } };
const src: any = JSON.parse(`{"e":{"q":0,"x":5}}`);
function put(t: H, v: any) {
  t.e = v;
}
const h: H = { e: { s: "d" } };
put(h, src.e);
function g(): string {
  return (h.e as any).s;
}
const f = (): string => (h.e as any).s;
console.log(typeof g(), typeof f(), typeof ((): string => (h.e as any).s)(), typeof (h.e as any).s);
