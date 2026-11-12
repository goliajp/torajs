// A class that extends a class through a value (`const P = A`) builds
// instances of no declared class, and its methods read `this` as
// `any`. A call of a method subclasses override, made on such a
// receiver, finds the method on the object itself (§13.3.6.1 over the
// [[Get]] of the name), with written, rest and spread arguments alike;
// so does the same call inside an inherited body entered with one.

class A {
  base = 100;
  m(): number {
    return 1;
  }
  helper(): number {
    return this.m() + this.base;
  }
  sum(...xs: number[]): number {
    let s = 0;
    for (const x of xs) s += x;
    return s;
  }
  twice(...xs: number[]): number {
    return this.sum(...xs) * 2;
  }
}
class B extends A {
  m(): number {
    return 2;
  }
  sum(...xs: number[]): number {
    return xs.length;
  }
}
const P = A;
class C extends P {
  k(xs: number[]): number {
    return this.m() * 1000 + this.helper() + this.sum(...xs) + this.sum(1, 2) + this.sum();
  }
}
function viaAny(o: any): number {
  return o.m();
}
const extra = [4, 5, 6];
console.log(new C().k(extra), new B().helper(), new A().helper());
console.log(new C().twice(1, 2), new B().twice(1, 2, 3));
console.log(viaAny(new B()), viaAny(new C()), viaAny({ m: () => 7 }));
const d: any = new C();
console.log(d.sum(...extra), d.twice(...extra));
