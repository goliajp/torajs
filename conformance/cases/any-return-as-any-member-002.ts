// A typed value bound through `as any`, or indexed through it, reads
// what it holds at run time, and the return hands that back as it is.
class H {
  s: string = "d";
}
const h = new H();
function g(x: H): string {
  const t = x as any;
  return t.q;
}
function k(x: H): string {
  return (x as any)["q"];
}
function m(x: H): string {
  return (x as any).getQ();
}
console.log(typeof g(h), typeof k(h), typeof m({ getQ() { return 5; } } as any));
console.log(typeof ((): string => { const t = h as any; return t.q; })(), typeof ((): string => (h as any)["q"])());
