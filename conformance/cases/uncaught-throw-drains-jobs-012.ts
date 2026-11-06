// a module that awaits at its top level and then throws out of it: a
// queued queueMicrotask callback that throws is the one error the host
// reports, ahead of the module's, and the jobs behind it never run.
// Measured 2026-11-04 with the module as .mts: node 26.2.0 prints
// "body", "q1", reports "a" and ends with 1; bun 1.4.4 also runs "q2".
// The expected output is node's
//
// exit-code: 1
await null;
queueMicrotask((): void => {
  console.log("q1");
  throw new Error("a");
});
queueMicrotask((): void => console.log("q2"));
console.log("body");
throw new Error("top");
