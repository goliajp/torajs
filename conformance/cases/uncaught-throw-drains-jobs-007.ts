// a queueMicrotask callback that throws is an uncaught exception (HTML
// "report an exception"; node's uncaughtException), with no top-level
// throw: the host reports it and the process ends with 1, so the
// reaction queued behind it never runs, and its JSON.parse, a call
// followed by a throw check, cannot take that pending throw for its
// own. Measured 2026-11-04 with the module as .mts: node 26.2.0 prints
// "end", "q1", reports "a" and ends with 1; bun 1.4.4 also runs the jobs
// behind it. The expected output is node's
//
// exit-code: 1
queueMicrotask((): void => {
  console.log("q1");
  throw new Error("a");
});
Promise.resolve().then((): void => {
  const v: number = JSON.parse("1");
  console.log("x", v);
});
queueMicrotask((): void => console.log("q2"));
console.log("end");
