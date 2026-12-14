// two functions each declare a local class named A, and each names its
// own A as an array element type
function f1(n: number): string {
  class A { v: number; constructor(v: number) { this.v = v; } }
  const xs: A[] = [new A(n), new A(n + 1)];
  return "arr1 " + (xs[0].v + xs[1].v);
}
function f2(n: number): string {
  class A { w: number; constructor(w: number) { this.w = w * 10; } }
  const xs: A[] = [new A(n), new A(n + 1)];
  return "arr2 " + (xs[0].w + xs[1].w);
}
console.log(f1(3), f2(3));
