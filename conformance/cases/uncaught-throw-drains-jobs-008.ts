// a promise reaction that throws rejects its derived promise (§27.2.2.1
// NewPromiseReactionJob step 1.h): it is not an uncaught exception, so
// the queue goes on; a rejection nothing handles is reported once the
// queue is empty, and the process ends with 1. Measured 2026-11-04 with
// the module as .mts: node 26.2.0 prints the lines below, then reports
// "u"; bun 1.4.4 prints the same
//
// exit-code: 1
Promise.resolve()
  .then((): void => {
    throw new Error("r");
  })
  .catch((e: Error): void => console.log("caught", e.message));
Promise.resolve().then((): void => {
  throw new Error("u");
});
queueMicrotask((): void => console.log("q1"));
Promise.resolve()
  .then((): void => console.log("r1"))
  .then((): void => console.log("r2"))
  .then((): void => console.log("r3"));
console.log("end");
