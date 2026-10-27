// The override's default reads earlier parameters and the receiver,
// in the callee's own scope.
class P {
  k(): number {
    return 1;
  }
  f(x: number, y: number = x + this.k()): number {
    return x * 100 + y;
  }
}
class Q extends P {
  k(): number {
    return 5;
  }
  f(x: number, y: number = x * 2 + this.k()): number {
    return x * 1000 + y;
  }
}
const ps: P[] = [new P(), new Q()];
for (const p of ps) console.log(p.f(3), p.f(3, 4));

// three levels, the middle one overrides
class A {
  g(s: string = "a"): string {
    return "A" + s;
  }
}
class B extends A {
  g(s: string = "b"): string {
    return "B" + s;
  }
}
class B2 extends B {}
const as: A[] = [new A(), new B(), new B2()];
for (const v of as) console.log(v.g(), v.g("z"));

// a default with a side effect runs once per call that needs it, in
// parameter order, and never when the argument is given
const log: string[] = [];
function tick(tag: string, v: number): number {
  log.push(tag);
  return v;
}
class R {
  h(x: number = tick("rx", 1), y: number = tick("ry", 2)): number {
    return x + y;
  }
}
class S extends R {
  h(x: number = tick("sx", 10), y: number = tick("sy", 20)): number {
    return x * y;
  }
}
const rs: R[] = [new R(), new S()];
for (const r of rs) {
  console.log(r.h(), r.h(3), r.h(3, 4));
}
console.log(log.join(","));

// booleans
class T {
  on(v: boolean = false): string {
    return "T" + v;
  }
}
class U extends T {
  on(v: boolean = true): string {
    return "U" + v;
  }
}
const ts: T[] = [new T(), new U()];
for (const t of ts) console.log(t.on(), t.on(false));
