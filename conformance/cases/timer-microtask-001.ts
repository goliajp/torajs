// The microtask checkpoint runs after the script and after every timer
// callback: the jobs a callback queues run before the next timer.

console.log("sync");
queueMicrotask(() => console.log("m0"));
setTimeout(() => {
  console.log("t1");
  queueMicrotask(() => console.log("m1"));
  Promise.resolve().then(() => console.log("p1"));
}, 0);
setTimeout(() => console.log("t2"), 0);
Promise.resolve().then(() => console.log("p0"));
