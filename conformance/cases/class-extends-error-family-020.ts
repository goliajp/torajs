const hdr = (x: any): string =>
  typeof x.stack === "string" ? x.stack.split("\n")[0] : "stack is " + typeof x.stack;
class F {}
(F.prototype as any).name = "FN";
const a: any = Reflect.construct(Error, ["m"], F);
const b: any = Reflect.construct(TypeError, ["m"], F);
console.log(String(a), a instanceof F, (Error as any).isError(a));
console.log(hdr(b), String(b), Object.getPrototypeOf(b) === F.prototype);
class G extends Error {}
(G.prototype as any).name = "GN";
console.log(hdr(new G("m")));
function mk(k: number): any {
  class H extends RangeError { get k(): number { return k; } }
  (H.prototype as any).name = "HN" + k;
  return new H("m");
}
console.log(hdr(mk(2)));
const P: any = new Proxy(Error, {});
class Q extends P {}
(Q.prototype as any).name = "QN";
console.log(hdr(new Q("m")));
