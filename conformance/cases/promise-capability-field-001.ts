// Promise capabilities from Promise.withResolvers() stored in private
// fields and in an array, then settled from other methods and from a
// microtask: resolve before then, then before resolve, and reject.
class Gate {
  #resolve: any = null;
  #reject: any = null;
  #waiters: any[] = [];
  promise: Promise<any>;
  constructor() {
    const cap: any = Promise.withResolvers();
    this.promise = cap.promise;
    this.#resolve = cap.resolve;
    this.#reject = cap.reject;
  }
  open(v: any): void {
    const f: any = this.#resolve;
    f(v);
  }
  fail(e: any): void {
    const f: any = this.#reject;
    f(e);
  }
  wait(): Promise<any> {
    const cap: any = Promise.withResolvers();
    this.#waiters.push(cap.resolve);
    return cap.promise;
  }
  wake(v: any): void {
    const f: any = this.#waiters.shift();
    f(v);
  }
}
const a = new Gate();
a.promise.then((v: any) => console.log("a", v));
a.wait().then((v: any) => console.log("w1", v));
a.wait().then((v: any) => console.log("w2", v));
queueMicrotask(() => {
  a.wake("x");
  a.open(1);
  a.wake("y");
});
const b = new Gate();
b.fail(new Error("no"));
b.promise.then(
  () => console.log("b ok"),
  (e: any) => console.log("b", e.message),
);
