// a throw out of the top level rejects the module's evaluation
// (§16.2.1.5.3); the jobs already queued, and those they queue, still
// run (§9.5) before the host reports the error and the process ends
//
// exit-code: 1
let n: number = 0;
Promise.resolve(1)
  .then((v: number): number => {
    n = n + v;
    console.log("job", n);
    return v + 1;
  })
  .then((v: number): void => {
    n = n + v;
    console.log("job", n);
  });
queueMicrotask((): void => {
  console.log("microtask", n);
});
console.log("body", n);
throw new Error("x");
