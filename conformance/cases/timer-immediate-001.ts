// a turn of the loop runs the immediates queued before it began, then
// the timers due by then; what either sets waits for the next turn, and
// the microtasks run after each callback
function spin(ms: number) {
  const end = Date.now() + ms;
  while (Date.now() < end) {}
}
setTimeout(() => console.log("A timeout 0"), 0);
setImmediate(() => {
  console.log("A immediate");
  Promise.resolve().then(() => console.log("A microtask"));
  spin(3);
  setImmediate(() => console.log("C nested immediate"));
  setTimeout(() => console.log("C timeout from immediate"), 0);
  spin(3);
});
setImmediate((a: number, b: string) => console.log("A immediate 2", a, b), 7, "x");
queueMicrotask(() => console.log("sync microtask"));
spin(3);
setTimeout(() => {
  console.log("B timeout");
  setImmediate(() => console.log("D immediate from timeout"));
  setTimeout(() => console.log("D timeout from timeout"), 0);
  spin(3);
}, 1);
console.log(typeof setImmediate, typeof clearImmediate, setImmediate.name, setImmediate.length);
let n = 0;
function again() {
  n++;
  if (n < 5) setImmediate(again);
  else console.log("five turns", n);
}
setImmediate(again);
console.log("sync end");
