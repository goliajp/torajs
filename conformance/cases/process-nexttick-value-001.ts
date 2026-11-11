// process.nextTick read as a value, and a tick queued by a
// beforeExit listener (the loop turns again for it)
const nt = process.nextTick;
console.log(typeof nt, typeof process.nextTick);
nt((s: string) => console.log("through the value", s), "ok");
let rounds = 0;
process.on("beforeExit", () => {
  rounds++;
  console.log("beforeExit", rounds);
  if (rounds < 3) process.nextTick(() => console.log("tick from beforeExit", rounds));
});
process.on("exit", (code: number) => console.log("exit", code, rounds));
console.log("sync");
