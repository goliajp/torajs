// §14.3.2 — a typed `var` without an initializer that something may write
// early: the declaration stores nothing, so the binding reads undefined
// until a write runs, wherever the read is
function k(c: boolean): string {
  if (c) { b = true; }
  var b: boolean;
  const r = String(b);
  b = false;
  return r + ":" + String(b);
}
console.log(k(false), k(true));

function w(): void { s = "w"; }
function r(): string { return typeof s + ":" + String(s); }
console.log(r());
var s: string;
console.log(r());
w();
console.log(r());

function k2(c: boolean): string {
  const f = (): void => { a = [1, 2]; };
  if (c) f();
  var a: number[];
  const r = String(a);
  a = [3];
  return r + ":" + String(a);
}
console.log(k2(false), k2(true));
