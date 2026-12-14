// two functions each declare a local class named A, and each names its
// own A in an arrow's return type
function f1(n: number): string {
  class A { v: number; constructor(v: number) { this.v = v; } }
  const mk = (x: number): A => new A(x * 2);
  return "ret1 " + mk(n).v;
}
function f2(n: number): string {
  class A { w: number; constructor(w: number) { this.w = w; } }
  const mk = (x: number): A => new A(x * 4 + 1);
  return "ret2 " + mk(n).w;
}
console.log(f1(3), f2(3));
