// two functions each declare a local class named A, and each names its
// own A through InstanceType<typeof A>
function f1(n: number): string {
  class A { v: number; constructor(v: number) { this.v = v; } }
  const a: InstanceType<typeof A> = new A(n);
  return "it1 " + a.v * 2;
}
function f2(n: number): string {
  class A { w: number; constructor(w: number) { this.w = w * 10 + 1; } }
  const a: InstanceType<typeof A> = new A(n);
  return "it2 " + a.w;
}
console.log(f1(3), f2(3));
