// a module that awaits at its top level and then throws out of it
// rejects its evaluation (§16.2.1.5.3); the jobs already queued still
// run (§9.5), then the host reports the throw and the process ends
// with 1. Measured 2026-11-04 with the module as .mts: node 26.2.0
// prints the lines below and reports "top"; bun 1.4.4 prints the same
//
// exit-code: 1
await null;
queueMicrotask((): void => console.log("q1"));
Promise.resolve()
  .then((): void => console.log("r1"))
  .then((): void => console.log("r2"));
console.log("body");
throw new Error("top");
