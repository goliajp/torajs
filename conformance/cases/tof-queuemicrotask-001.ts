// `queueMicrotask` is a function on the global object (HTML, microtask
// queuing), so `typeof` answers "function" by either name; a program
// binding of either name answers for itself.

console.log(typeof queueMicrotask, typeof globalThis.queueMicrotask);
{
  let queueMicrotask = 1;
  console.log(typeof queueMicrotask);
}

function viaParam(globalThis: any) {
  return typeof globalThis.queueMicrotask;
}
function timerViaParam(globalThis: any) {
  return typeof globalThis.setTimeout;
}
console.log(viaParam({ queueMicrotask: 1 }), timerViaParam({ setTimeout: "s" }));

console.log("sync");
queueMicrotask(() => console.log("micro"));
Promise.resolve().then(() => console.log("then"));
