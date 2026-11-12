// §7.3.32 DefineField step 6 — a static field with no initializer is
// defined with the value undefined, and that is what its own property
// on the class object holds, whatever the declared type's slot is.

class A {
  static n: number;
  static s: string;
  static f: () => number;
  static a: number[];
  static o: { x: number };
}
console.log("n" in A, "f" in A);
const a: any = A;
console.log(typeof a.n, typeof a.s, typeof a.f, typeof a.a, typeof a.o);
console.log(typeof A.f, A.a === undefined);
A.a = [1];
console.log(a.a.length);
