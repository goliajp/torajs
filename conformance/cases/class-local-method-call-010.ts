// a method value called with a foreign object: a nested function with a
// class-typed parameter receives the object as is
class P {
  v = 3;
  get(): number {
    return this.v;
  }
}
class Q {
  sum(a: P, n: number): number {
    function h(x: P): number {
      return x.get();
    }
    return h(a) + n;
  }
}
const s: any = new Q().sum;
console.log(s.call(null, { get: () => 9 }, 1));
console.log(new Q().sum(new P(), 1));
