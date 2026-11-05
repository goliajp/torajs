// A class constructor held in `any` is callable (§10.2.1: it has
// [[Call]], whose step 2 throws), so a slot the program typed as a
// function stores it, and the TypeError comes from the call through the
// slot, not from the store.
function attempt(tag: string, f: () => unknown): void {
  try {
    console.log(tag, f());
  } catch (e) {
    console.log(tag, "threw", e instanceof TypeError);
  }
}
const fns: ((x: number) => number)[] = [];
const K: any = class {};
attempt("push", () => fns.push(K));
attempt("same", () => fns[0] === K);
attempt("call", () => fns[0](1));
for (const f of fns) attempt("for-of", () => f(2));
const o: { cb: (x: number) => number } = { cb: (x: number) => x };
attempt("field", () => {
  o.cb = K;
  return typeof o.cb;
});
attempt("field call", () => o.cb(3));
const run = (cb: (x: number) => number) => cb(2);
attempt("param", () => run(K));
