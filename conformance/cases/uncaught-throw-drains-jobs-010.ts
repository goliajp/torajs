// a module that awaits at its top level: a queueMicrotask callback that
// throws while the body waits is uncaught, reported from its job, and
// the process ends with 1 before the body goes on. Measured 2026-11-04
// with the module as .mts: node 26.2.0 prints "q1", reports "a" and ends
// with 1; bun 1.4.4 also runs the jobs behind it and the rest of the
// body. The expected output is node's
//
// exit-code: 1
queueMicrotask((): void => {
  console.log("q1");
  throw new Error("a");
});
Promise.resolve()
  .then((): void => console.log("r1"))
  .then((): void => console.log("r2"));
await null;
console.log("after await");
