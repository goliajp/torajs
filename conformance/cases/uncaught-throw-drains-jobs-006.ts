// a job that throws while the queue a throw out of the top level left
// is running (§9.5) is the one error the host reports, and the queue
// stops there: the reaction queued behind it never runs, so its
// JSON.parse, a call followed by a throw check, cannot take that
// pending throw for its own. Measured 2026-11-04 with the module as
// .mts: node 26.2.0 prints "body", "mt1", reports "from microtask" and
// ends with 1; bun 1.4.4 also runs the jobs behind it and then reports
// "top". The expected output is node's
//
// exit-code: 1
console.log("body");
queueMicrotask((): void => {
  console.log("mt1");
  throw new Error("from microtask");
});
Promise.resolve().then((): void => {
  const v: number = JSON.parse("1");
  console.log("after", v);
});
queueMicrotask((): void => {
  const v: number = JSON.parse("2");
  console.log("mt2", v);
});
throw new Error("top");
