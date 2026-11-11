// a timer that throws ends the process with 1, but the timers already
// due in the same turn still run first; a later one does not
//
// exit-code: 1
function spin(ms: number) {
  const end = Date.now() + ms;
  while (Date.now() < end) {}
}
setTimeout(() => {
  console.log("first throws");
  throw new Error("boom");
}, 1);
setTimeout(() => console.log("second, due in the same turn"), 1);
setTimeout(() => console.log("never: not due"), 500);
spin(5);
