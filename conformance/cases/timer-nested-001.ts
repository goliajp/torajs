// A timer set inside a callback runs after the timers already due: it
// is armed later, so it comes due later or in the same millisecond
// behind them.

setTimeout(() => {
  console.log("outer");
  setTimeout(() => {
    console.log("inner");
    setTimeout(() => console.log("innermost"), 0);
  }, 0);
}, 0);
setTimeout(() => console.log("second"), 0);
console.log("sync");
