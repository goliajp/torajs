// a queueMicrotask callback queued by a reaction, several jobs deep,
// that throws ends the process from its job with that one report: the
// rest of the chain never runs. Measured 2026-11-04 with the module as
// .mts: node 26.2.0 prints "end", "r1", "q-inner", reports "inner" and
// ends with 1; bun 1.4.4 also runs the jobs behind it. The expected
// output is node's
//
// exit-code: 1
Promise.resolve()
  .then((): void => {
    console.log("r1");
    queueMicrotask((): void => {
      console.log("q-inner");
      throw new Error("inner");
    });
  })
  .then((): void => console.log("r2"))
  .then((): void => console.log("r3"));
queueMicrotask((): void => queueMicrotask((): void => console.log("qq")));
console.log("end");
