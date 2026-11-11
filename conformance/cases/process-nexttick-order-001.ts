// process.nextTick runs ahead of every microtask pending when it was
// queued; a tick queued by a tick runs in the same turn, and a tick
// queued by a microtask waits until the microtasks run dry.
Promise.resolve().then(() => {
  console.log("p1");
  process.nextTick(() => console.log("t-from-p1"));
  Promise.resolve().then(() => console.log("p1-inner"));
});
queueMicrotask(() => console.log("q1"));
process.nextTick(() => {
  console.log("t1");
  process.nextTick(() => console.log("t1-inner"));
  Promise.resolve().then(() => console.log("p-from-t1"));
});
process.nextTick(() => console.log("t2"));
console.log("sync");
