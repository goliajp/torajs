// A class's static field reached through its class object: a redefine
// that changes writability or installs an accessor (§10.1.6.3), a value
// redefine, a delete, a freeze, and heap-typed fields written by name
// and read through the object.

class D {
  static v = 1;
  static w = 2;
  static g = 3;
  static m: Map<string, number> = new Map();
  static fn = () => 5;
  static arr: number[] = [1];
}
const dd: any = D;
Object.defineProperty(D, "v", { writable: false });
console.log(dd.v, Object.getOwnPropertyDescriptor(D, "v")!.writable);
try {
  dd.v = 9;
} catch (e) {
  console.log("ro", e instanceof TypeError);
}
console.log(dd.v);
Object.defineProperty(D, "g", { get() { return 77; } });
console.log(dd.g);
Object.defineProperty(D, "w", { value: 20 });
console.log(D.w, dd.w);
D.m.set("a", 1);
console.log(dd.m.get("a"), D.m.size);
console.log(D.fn(), dd.fn());
D.arr = [4, 5, 6];
console.log(dd.arr.length);
delete dd.w;
console.log("w" in D);

class F { static x = 1 }
const ff: any = F;
Object.freeze(F);
console.log(Object.isFrozen(F), ff.x);
