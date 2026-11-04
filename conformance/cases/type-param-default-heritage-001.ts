// two subclasses of one name in two bodies each extend their own
// parent, with that parent's default
class P<T = number> {
  v!: T;
}
class Q<T = string> {
  v!: T;
}
function a(): number {
  class D extends P {}
  const d = new D();
  d.v = 1;
  return d.v + 1;
}
function b(): number {
  class D extends Q {}
  const d = new D();
  d.v = "abc";
  return d.v.length;
}
console.log(a(), b());

function c(): string {
  class E extends P<string> {}
  const e = new E();
  e.v = "xy";
  return e.v + "!";
}
function d(): number {
  class E extends Q<number> {}
  const e = new E();
  e.v = 5;
  return e.v * 2;
}
console.log(c(), d());
