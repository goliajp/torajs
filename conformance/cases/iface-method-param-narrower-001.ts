// A class method whose parameter admits fewer nullish members than the
// interface's fills the interface's row, as TypeScript compares method
// parameters both ways. An `undefined` the interface passes reaches the
// body as it is: it is not `null`, and reading through it throws.
type Nd = { n: number };
interface I {
  f(x: Nd | null | undefined): number;
  g(x: number | null | undefined): number;
}
class C implements I {
  k = 10;
  f(x: Nd | null): number {
    if (x === null) return -1;
    return x.n + this.k;
  }
  g(x: number | null): number {
    return x === null ? -1 : x * 2;
  }
}
const i: I = new C();
console.log(i.f({ n: 1 }), i.f(null), i.g(4), i.g(null), i.g(undefined));
try {
  console.log(i.f(undefined));
} catch (e) {
  console.log(e instanceof TypeError);
}
const f = i.f;
console.log(typeof f);

interface J {
  s(x: string | null | undefined, k: number): string;
}
class A implements J {
  s(x: string | null, k: number): string {
    return x === null ? "nil" + k : x + k;
  }
}
class B implements J {
  s(x: string | null | undefined, k: number): string {
    return x ?? "dflt" + k;
  }
}
function run(j: J): string {
  return j.s("a", 1) + "," + j.s(null, 2) + "," + j.s(undefined, 3);
}
console.log(run(new A()), run(new B()));
