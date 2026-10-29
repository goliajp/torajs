// A required boolean override over a defaulted base parameter, called
// through the base with the argument left out, sees `undefined` itself:
// `typeof`, `=== undefined`, `String` and the `any` it is handed on as
// all read undefined, while false / true passed stay booleans.
function on(): boolean {
  return true;
}
function show(v: any): string {
  return typeof v + ":" + String(v);
}

class A {
  m(flag: boolean = true): string {
    return "A " + String(flag);
  }
  k(flag: boolean = false, n: number = 6): string {
    return "A " + String(flag) + " " + n;
  }
  g(flag: boolean = on()): string {
    return "A " + String(flag);
  }
}
class B extends A {
  m(flag: boolean): string {
    const f: any = flag;
    let r = "B " + typeof flag + " " + (flag === undefined) + " " + String(flag);
    r += " " + show(f) + " " + (flag ? "t" : "f") + " " + !flag + " " + (flag ?? "dflt");
    return r;
  }
  k(flag: boolean, n: number): string {
    return "B " + String(flag) + " " + (flag === undefined) + " " + String(n);
  }
  g(flag: boolean): string {
    if (flag === undefined) return "B none";
    return "B " + (flag ? "yes" : "no");
  }
}
class C extends B {
  m(flag: boolean = false): string {
    return "C " + typeof flag + " " + String(flag);
  }
}
class D extends C {
  m(flag: boolean): string {
    return "D " + typeof flag + " " + String(flag) + " " + super.m(flag);
  }
}

const a: A = new B();
console.log(a.m());
console.log(a.m(false));
console.log(a.m(true));
console.log(a.m(undefined));
const b = new B();
console.log(b.m(false), "|", b.m(true));
console.log(a.k(), "|", a.k(true), "|", a.k(false, 1.5));
console.log(a.g(), "|", a.g(false), "|", a.g(true));
const xs: A[] = [new A(), new B(), new C(), new D()];
for (const x of xs) console.log(x.m(), "|", x.m(true));
const anyB: any = new B();
console.log(anyB.m(), "|", anyB.m(false));
const mv = a.m.bind(a);
console.log(mv());
let count = 0;
for (let i = 0; i < 4; i++) {
  if (a.m(i % 2 === 0).startsWith("B boolean")) count++;
}
console.log(count, B.prototype.m.length, D.prototype.m.length);

// The override's own body, reached directly, through its own type, and
// handing on its `this` and an inner closure.
class E {
  tag = "E";
  p(flag: boolean = true): string {
    return this.tag + " " + String(flag);
  }
  q(flag: boolean = false): void {
    console.log("E.q", flag);
  }
}
class F extends E {
  hits = 0;
  constructor() {
    super();
    this.tag = "F";
  }
  p(flag: boolean): string {
    this.hits++;
    const say = (): string => this.tag + " " + typeof flag + " " + String(flag);
    return say() + " " + this.hits;
  }
  q(flag: boolean): void {
    console.log("F.q", typeof flag, flag);
  }
}
const f = new F();
console.log(f.p(true), "|", f.p(false));
const fe: E = f;
console.log(fe.p(), "|", fe.p(false), "|", fe.p(true));
f.q(true);
fe.q();
let flips = 0;
for (let i = 0; i < 6; i++) if (f.p(i % 3 === 0).startsWith("F boolean true")) flips++;
console.log(flips, f.hits);
const fp = fe.p.bind(fe);
console.log(fp(), "|", fp(true));

// An override whose parameter is the literal type `true`.
class G {
  m(flag: boolean = false): string {
    return "G " + String(flag);
  }
}
class H extends G {
  m(flag: true): string {
    return "H " + typeof flag + " " + String(flag);
  }
}
const g: G = new H();
console.log(g.m(), "|", g.m(true), "|", new H().m(true));
const gAny: any = g;
console.log(gAny.m(), "|", gAny.m(true));

