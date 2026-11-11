// a timer armed by a microtask after the module body ended still runs:
// the exit checkpoint drains the microtasks, then the timers they armed
Promise.resolve().then(() => {
  setTimeout(() => console.log("fired"), 1);
});
queueMicrotask(() => queueMicrotask(() => setTimeout(() => console.log("nested"), 20)));
console.log("main");
