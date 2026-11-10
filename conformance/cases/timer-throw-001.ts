// A timer callback that throws is an uncaught exception: the error is
// reported and the process ends with 1 before any later timer runs.
//
// exit-code: 1

setTimeout(() => console.log("before"), 0);
setTimeout(() => {
  throw new Error("boom");
}, 0);
setTimeout(() => console.log("after"), 20);
setInterval(() => console.log("interval"), 20);
console.log("sync");
