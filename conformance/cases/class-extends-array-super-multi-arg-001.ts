// `super(a, b, ...)` in an Array subclass ctor: §23.1.1.1 step 6 —
// two or more arguments are the element list, in argument order, and
// each argument is evaluated before the array is built (§13.3.7.1).
const log: string[] = [];
function tap(name: string, v: any): any {
  log.push(name);
  return v;
}

class Sub extends Array {
  constructor(a: any, b: any) {
    super(a, b);
  }
}
const s = new Sub(42, "foo");
console.log(s.length, s[0], s[1], s instanceof Sub, Array.isArray(s));

class Nums extends Array {
  constructor() {
    super(tap("a", 1), tap("b", 2), tap("c", 3));
  }
  sum(): number {
    let t = 0;
    for (const v of this) t += v;
    return t;
  }
}
const n = new Nums();
console.log(log.join(","), n.length, n.sum(), JSON.stringify(n));

// two numbers are elements, not a length
class Two extends Array {
  constructor() {
    super(5, 6);
  }
}
const t = new Two();
console.log(t.length, t[0], t[1]);

class Ret extends Array {
  constructor() {
    return super(true, null, undefined);
  }
}
const r = new Ret();
console.log(r.length, r[0], r[1], r[2], r instanceof Ret);
