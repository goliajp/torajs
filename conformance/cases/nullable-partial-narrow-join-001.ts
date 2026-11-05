// A binding narrowed to one of its nullish members holds the other
// again where a `break` out of a labeled block or a loop joins the
// exit, and a closure reads it as it is when the closure runs.
type Nd = { n: number };
function k(v: number): Nd | null { return v > 0 ? { n: v } : null; }
function u(): Nd | undefined { return undefined; }
function show(x: Nd | null | undefined): string {
  if (x !== null) return x === undefined ? "undef" : "n" + x.n;
  return "null";
}
function lab(d: boolean, v: number): string {
  let x: Nd | null | undefined = undefined;
  out: { if (d) break out; x = k(v); }
  if (x !== null) return x === undefined ? "undef" : "n" + x.n;
  return "null";
}
console.log(lab(true, 1), lab(false, 2), lab(false, 0));
function loop(v: number, stop: number): string {
  let x: Nd | null | undefined = k(v);
  let i = 0;
  while (i < 3) {
    i++;
    if (x === undefined) break;
    x = i === stop ? undefined : k(v);
  }
  if (x !== null) return x === undefined ? "undef" : "n" + x.n;
  return "null " + i;
}
console.log(loop(3, 1), loop(3, 9), loop(0, 9));
function clo(v: number): string {
  let x: Nd | null | undefined = undefined;
  x = k(v);
  const f = (): string => (x !== null ? (x === undefined ? "undef" : "n" + x.n) : "null");
  const a = f();
  x = u();
  return a + " " + f() + " " + show(x);
}
console.log(clo(4), clo(0));
