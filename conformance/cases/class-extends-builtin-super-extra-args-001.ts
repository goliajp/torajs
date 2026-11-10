// `super(...)` with more arguments than the builtin parent reads:
// §13.3.7.1 still evaluates every argument, left to right, before the
// parent's [[Construct]]; the parent then reads only its own slots.
const log: string[] = [];
function tap(name: string, v: any): any {
  log.push(name);
  return v;
}

class M extends Map {
  constructor() {
    super(tap("m0", [["k", 1]]), tap("m1", 0));
  }
}
const m = new M();
console.log(m.get("k"), m.size, log.join(","));

log.length = 0;
class S extends Set {
  constructor() {
    super(tap("s0", [1, 2, 2]), tap("s1", 0), tap("s2", 0));
  }
}
console.log(new S().size, log.join(","));

log.length = 0;
class N extends Number {
  constructor() {
    super(tap("n0", "12"), tap("n1", 5));
  }
}
console.log(new N().valueOf() + 1, log.join(","));

log.length = 0;
class Str extends String {
  constructor() {
    super(tap("t0", 34), tap("t1", 5));
  }
}
const st = new Str();
console.log(st.length, st.toString(), log.join(","));

log.length = 0;
class B extends Boolean {
  constructor() {
    super(tap("b0", 0), tap("b1", true));
  }
}
console.log(new B().valueOf(), log.join(","));

log.length = 0;
class R extends RegExp {
  constructor() {
    super(tap("r0", "a+"), tap("r1", "g"), tap("r2", "ignored"));
  }
}
const re = new R();
console.log(re.source, re.flags, log.join(","));

log.length = 0;
class D extends Date {
  constructor() {
    super(tap("d0", 2020), tap("d1", 1), tap("d2", 3));
  }
}
const d = new D();
console.log(d.getFullYear(), d.getMonth(), d.getDate(), log.join(","));

log.length = 0;
const target = {};
class W extends WeakRef<object> {
  constructor() {
    super(tap("w0", target), tap("w1", 0));
  }
}
console.log(new W().deref() === target, log.join(","));

log.length = 0;
class WM extends WeakMap {
  constructor() {
    super(tap("wm0", [[target, 3]]), tap("wm1", 0));
  }
}
console.log(new WM().get(target), log.join(","));

log.length = 0;
class U8 extends Uint8Array {
  constructor() {
    super(tap("u0", [1, 2, 3]), tap("u1", 0), tap("u2", 0), tap("u3", 0));
  }
}
const u = new U8();
console.log(u.length, u[2], log.join(","));
