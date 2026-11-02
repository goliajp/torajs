// §10.2.11 — a function body's typed `var`: one that re-declares a
// parameter is the parameter's binding; a pointer-shaped one a nested
// function reads early reads undefined; a write ahead of the
// declaration lands in the binding
function p1(x: number): number {
  var x: number = x + 1;
  return x;
}
function p2(s: string): string { const r = s; var s: string = "z"; return r + s; }
function p3(b: boolean): string {
  function pk(): string { return String(b); }
  const r = pk();
  var b: boolean = !b;
  return r + pk();
}
console.log(p1(4), p2("a"), p3(true));
function arrs(): string {
  function g(): string { return "" + a; }
  const r = g();
  var a = [1];
  return r + "|" + g();
}
function objs(): string {
  function g(): string { return typeof o; }
  const r = g();
  var o = { k: 1 };
  return r + "|" + g() + o.k;
}
console.log(arrs(), objs());
function wn(): string {
  set();
  const r = typeof x + ":" + x;
  var x: number = 1;
  return r + " " + x;
  function set(): void { x = 5; }
}
function wa(): string {
  function set(): void { a = [5]; }
  function rd(): string { return typeof a + ":" + String(a); }
  const r = rd();
  set();
  const r2 = rd();
  var a = [1];
  return r + " " + r2 + " " + rd();
}
console.log(wn(), wa());
// an arrow body is a function scope of its own
const ar = (): string => {
  set();
  const r = String(x);
  var x: number = 2;
  function set(): void { x = 7; }
  function peek(): string { return typeof y + ":" + y; }
  const p = peek();
  var y: string = "y";
  return r + x + p + peek();
};
console.log(ar());
