// A class's methods are found by name only for a receiver that reached
// the any world. Each class below has an instance read back through an
// `any` value and a method called on it: a plain class with fields, a
// subclass of a built-in that carries a field of its own and reads it,
// a generic class, and a class whose only instance escapes from inside
// another class's method.
class P {
  x: number;
  constructor(x: number) {
    this.x = x;
  }
  twice(): number {
    return this.x * 2;
  }
}
class M extends Map<string, number> {
  tag(): number {
    return this.size + 3;
  }
}
class G<T> {
  v: T;
  constructor(v: T) {
    this.v = v;
  }
  get(): T {
    return this.v;
  }
}
class Inner {
  k: number;
  constructor(k: number) {
    this.k = k;
  }
  show(): string {
    return "inner " + this.k;
  }
}
class Outer {
  i: Inner;
  constructor(k: number) {
    this.i = new Inner(k);
  }
  leak(): any {
    return this.i;
  }
}
const m = new M([["a", 1]]);
const xs: any = [new P(4), m, new G<string>("g")];
console.log(xs[0].twice(), xs[1].tag(), xs[2].get());
const o = new Outer(7);
const leaked: any = o.leak();
console.log(leaked.show());
const viaAny: any = new Outer(9);
console.log(viaAny.leak().show());
