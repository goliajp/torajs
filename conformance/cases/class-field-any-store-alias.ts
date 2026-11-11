// An any-lane value stored into a field whose type is spelled through
// an alias, a literal type or a union of literals keeps the value it is
// (§10.1.9.2 [[Set]] stores V); the typed reads answer it as stored.
type Name = string;
class C {
  n: Name;
  o?: Later;
  constructor(v: any) {
    this.n = v;
    this.o = v;
  }
  get(): Name {
    return this.n;
  }
}
type Later = string;
const c = new C(5);
const k: Name = c.n;
console.log(k, typeof k, typeof c.get(), c.n + 1, typeof c.o);

class M {
  mode: "r" | "w";
  flag: true;
  constructor(v: any, f: any) {
    this.mode = v;
    this.flag = f;
  }
  show(): string {
    return typeof this.mode + " " + typeof this.flag;
  }
}
const m = new M(5, 0);
const mm: "r" | "w" = m.mode;
const ff: true = m.flag;
console.log(mm, typeof mm, ff, typeof ff, m.show());

interface I {
  k: "a" | "b";
  t: true;
  s: Later;
}
const z: any = 7;
const i: I = { k: "a", t: true, s: "x" };
i.k = z;
i.t = z;
i.s = z;
console.log(typeof i.k, typeof i.t, typeof i.s);

// a value the slot holds lands in the slot
class R {
  method: string;
  ok: boolean;
  constructor(m: "GET" | "POST", v: any) {
    this.method = m;
    this.ok = !v;
  }
}
const r = new R(process.argv.length > 9 ? "POST" : "GET", 0);
console.log(r.method, r.ok, typeof r.method, typeof r.ok);
