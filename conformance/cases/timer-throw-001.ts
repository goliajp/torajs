// A timer callback that throws is an uncaught exception: the error is
// reported and the process ends with 1 before the later timers come due.
// Jobs already due when a timer throws still run, as in bun, so the later
// timers sit far enough out that a loaded machine does not find them due
// in the same turn as the throw.
//
// exit-code: 1

setTimeout(() => console.log("before"), 0);
setTimeout(() => {
  throw new Error("boom");
}, 0);
setTimeout(() => console.log("after"), 1000);
setInterval(() => console.log("interval"), 1000);
console.log("sync");
