// The process stays alive while a timer is armed, and a timer does not
// run before its delay has passed.

const start = performance.now();
setTimeout(() => {
  const waited = performance.now() - start;
  console.log("fired after the delay:", waited >= 49);
}, 50);
console.log("sync");
