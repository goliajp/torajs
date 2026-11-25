let runs = 0;
class A extends Error {
  a = ++runs;
  constructor(m: string) {
    super(m);
    (this as any).b = runs;
    Object.defineProperty(this, "c", { value: runs, enumerable: true, writable: true, configurable: true });
  }
}
const AV: any = A;
class B1 extends AV { y = 2; }
const e1: any = new B1("m");
console.log(runs, e1.a, e1.b, e1.c, e1.y, Object.keys(e1).join(","), e1 instanceof A, (Error as any).isError(e1), String(e1));
function mk(k: number): any {
  class B2 extends A { z = k; }
  class B3 extends Error { w = k; }
  class B4 extends B3 { v = k + 1; }
  return [new B2("m"), new B4("n"), B3];
}
const [e2, e4, B3]: any[] = mk(5);
console.log(runs, e2.a, e2.z, Object.keys(e2).join(","), e2 instanceof A, String(e2));
console.log(e4.w, e4.v, Object.keys(e4).join(","), e4 instanceof B3, (Error as any).isError(e4), String(e4));
