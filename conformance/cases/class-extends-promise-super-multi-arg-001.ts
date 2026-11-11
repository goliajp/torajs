// `super(a, b, ...)` in a Promise subclass ctor: §13.3.7.1 evaluates
// every argument left to right before §27.2.3.1 runs, which reads only
// the executor. The extra arguments still run their side effects, in
// order and before the executor is called; `return super(...)` answers
// the instance.
const log: string[] = [];
function tap(name: string, v: any): any {
  log.push(name);
  return v;
}

let count = 0;
class FooPromise extends Promise {
  constructor(resolve: any, reject: any) {
    count++;
    return super(resolve, reject);
  }
}
const p = new FooPromise((res: any) => {
  log.push("executor");
  res(7);
}, undefined);
console.log(count, p instanceof FooPromise, p instanceof Promise);

class Three extends Promise {
  constructor(ex: any) {
    super(
      tap("a0", ex),
      tap("a1", 1),
      tap("a2", "x"),
    );
  }
}
const q = new Three((res: any) => {
  log.push("executor3");
  res(9);
});
console.log(log.join(","));

// a non-callable first argument still throws after the extras ran
log.length = 0;
class Bad extends Promise {
  constructor(ex: any) {
    super(ex, tap("extra", 0));
  }
}
try {
  new Bad(42);
} catch (e) {
  console.log(e instanceof TypeError, log.join(","));
}

p.then((v: any) => console.log("p", v));
q.then((v: any) => console.log("q", v));
