// A static field is an own data property of its class object (§15.7.14,
// DefineField on F). Once the class object is a value of the program —
// bound by name, returned from a static method, read off `constructor`
// or `new.target` — a write through that value and a write through the
// class name meet the same property, at top level and inside functions.

class Z { static s = 1 }
const z: any = Z;
z.s = 5;
console.log(Z.s);
Z.s = 7;
console.log(z.s);
console.log(Object.keys(Z).join(","));
const d: any = Object.getOwnPropertyDescriptor(Z, "s");
console.log(d.value, d.writable, d.enumerable, d.configurable);

class A {
  static count = 0;
  static label: string = "a";
  static copy: string = A.label;
  static items: number[] = [1, 2];
  static flag = false;
  static h = A.count + 1;
  static bump() {
    this.count++;
    return this.count;
  }
  static self() {
    return this;
  }
  hit() {
    const c: any = this.constructor;
    c.count = c.count + 100;
  }
}
const ctor: any = A.self();
ctor.count = 10;
console.log(A.count, A.bump(), ctor.count, A.h);
ctor.flag = true;
console.log(A.flag);
ctor.items.push(3);
console.log(ctor.items.length, A.items.length);
A.label = "z";
console.log(ctor.label, ctor.copy);
ctor.label = "y";
console.log(A.label, A.label.length);
new A().hit();
console.log(A.count);
const pc: any = A.prototype.constructor;
pc.count = 1;
console.log(A.count);

class N {
  static k = 3;
  constructor() {
    const t: any = new.target;
    t.k = t.k * 2;
  }
}
new N();
console.log(N.k);

function f() {
  const q: any = Z;
  q.s = 42;
  return Z.s;
}
console.log(f(), z.s);
function g() {
  Z.s = 43;
  return z.s;
}
console.log(g());

class U {
  static n: number;
  static a: number[];
  static s: string;
  static x;
}
const u: any = U;
console.log(typeof u.n, typeof u.a, typeof u.s, typeof u.x);
u.x = "hi";
u.s = "str";
u.n = 2.5;
console.log(U.x, U.s, U.n + 1);
