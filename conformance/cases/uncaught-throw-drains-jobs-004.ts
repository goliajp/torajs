// a job that throws while the queue a throw out of the top level left
// is running (§9.5) does not add a second report: the host reports one
// error and ends with 1. Measured 2026-11-04 with the module as .mjs:
// node 26.2.0 reports only the job's error ("from microtask") and stops
// the queue there, so "mt2" is never printed; bun 1.4.4 reports the
// job's error, runs the rest of the queue, then reports "top". The
// expected output is node's
//
// exit-code: 1
Promise.resolve().then((): void => console.log("then1"));
queueMicrotask((): void => {
  console.log("mt1");
  throw new Error("from microtask");
});
queueMicrotask((): void => {
  console.log("mt2");
});
console.log("body");
throw new Error("top");
