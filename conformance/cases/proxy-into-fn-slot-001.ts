// A callable Proxy held in `any` is a function object (§7.2.3 IsCallable:
// a Proxy is callable iff its target is), so a slot the program typed as
// a function takes it as it is, and a call through the slot is the
// Proxy's [[Call]] (§10.5.12): the `apply` trap when the handler has one,
// the target otherwise, a TypeError once the proxy is revoked.
function attempt(tag: string, f: () => unknown): void {
  try {
    console.log(tag, f());
  } catch (e) {
    console.log(tag, "threw", e instanceof TypeError);
  }
}
const fns: ((x: number) => number)[] = [];
const plain: any = new Proxy((x: number) => x * 3, {});
const trapped: any = new Proxy((x: number) => x, {
  apply(t: any, th: any, args: any) {
    return 99 + args[0];
  },
});
attempt("push plain", () => fns.push(plain));
attempt("call plain", () => fns[0](4));
attempt("push trapped", () => fns.push(trapped));
attempt("call trapped", () => fns[1](4));
attempt("index store", () => {
  fns[2] = plain;
  return fns[2](10);
});
for (const f of fns) console.log("for-of", f(5));
const g: (x: number) => number = plain;
console.log("let", g(7));
const run = (cb: (x: number) => number) => cb(2);
console.log("param", run(plain), run(trapped));
const o: { cb: (x: number) => number } = { cb: (x: number) => x };
attempt("field", () => {
  o.cb = trapped;
  return o.cb(1);
});
const lit: ((x: number) => number)[] = [plain, trapped];
console.log("literal", lit[0](1), lit[1](1));
const r: any = Proxy.revocable((x: number) => x + 1, {});
attempt("push revocable", () => fns.push(r.proxy));
attempt("call revocable", () => fns[3](1));
r.revoke();
attempt("call revoked", () => fns[3](1));
