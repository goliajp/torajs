// HTML §8.6 timer initialization, with node's delay coercion: a delay
// outside [1, 2^31 - 1] (0, negative, NaN, missing) is 1 ms, so these
// timers all come due in the same millisecond and run in the order
// they were set. A longer delay runs after them.

setTimeout(() => console.log("late"), 20);
setTimeout(() => console.log("a"), 1);
setTimeout(() => console.log("b"), 0);
setTimeout(() => console.log("negative"), -5);
setTimeout(() => console.log("nan"), NaN);
setTimeout(() => console.log("undefined"), undefined);
console.log("sync");
