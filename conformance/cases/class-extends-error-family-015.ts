class UE extends Error { constructor(...a: any[]) { super(a.length + ":" + a.join("|")); } }
const B: any = UE;
class V extends B {}
class W extends B { constructor(a: any, b: any) { super(a, b, 3); } }
const EB: any = Error;
class X extends EB {}
function mk(k: number): any {
  class C extends UE { get k(): number { return k; } }
  class D extends UE { constructor(...xs: any[]) { super(...xs, k); } }
  class Y extends Error { get k(): number { return k; } }
  return [new C(), new C("x"), new C("x", "y", "z"), new D("p"), new D()];
}
console.log(new V().message, new V("a").message, new V("a", "b").message, new W("p", "q").message);
for (const e of mk(9)) console.log(e.message, e instanceof UE, (Error as any).isError(e));
const x0: any = new X(), x1: any = new X(undefined, { cause: 1 });
console.log(Object.prototype.hasOwnProperty.call(x0, "message"), x1.cause, "cause" in x0);
