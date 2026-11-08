// exit-code: 2
// process events of any name, beforeExit, exitCode validation, and the
// listener's `this`. The expected output is Node's: bun keeps exitCode
// when it is set to undefined, where Node clears it (the second line
// after "this is process").
const events: string[] = [];
const tick = (n: number, s: string) => events.push("tick " + n + " " + s);
console.log(process.on("tick", tick) === process);
process.once("tick", (n: number) => events.push("once " + n));
process.prependListener("tick", () => events.push("first"));
console.log(process.listenerCount("tick"), process.listeners("tick").length);
console.log(process.emit("tick", 1, "a"), process.emit("tick", 2, "b"));
console.log(process.emit("nobody"), process.listenerCount("nobody"));
console.log(events.join(", "));
process.off("tick", tick);
console.log(process.listenerCount("tick"));
process.removeAllListeners("tick");
console.log(process.listenerCount("tick"));

// tr emits no warning itself: the listener is kept beside the default
// one, which writes to stderr, and only emit runs them
const warn = (w: any) => console.log("warning", w.message);
process.on("warning", warn);
console.log(process.listenerCount("warning"));
process.emit("warning", new Error("careful"));
process.removeListener("warning", warn);
console.log(process.listenerCount("warning"));

function self(this: any, n: number) {
  console.log("this is process", this === process, n);
}
process.on("custom", self);
process.emit("custom", 7);

// a string that reads as an integer is that integer
process.exitCode = "2";
console.log(process.exitCode);
process.exitCode = undefined;
console.log(process.exitCode);
for (const code of [1.5, NaN, "abc", "", "1.5", 2 ** 53]) {
  try {
    process.exitCode = code;
    console.log("kept", code);
  } catch (e: any) {
    console.log(e.name, e.code, e.message);
  }
}
try {
  process.exit(1.5);
} catch (e: any) {
  console.log("exit", e.name, e.code);
}
const long = "abcdefghijklmnopqrstuvwxyz0123";
try {
  process.exitCode = long;
} catch (e: any) {
  console.log(e.message);
}
process.exitCode = 2;

let rounds = 0;
process.on("beforeExit", (code: number) => {
  rounds++;
  console.log("beforeExit", code, rounds);
  if (rounds < 3) Promise.resolve().then(() => console.log("queued in round", rounds));
});
function onExit(this: any, code: number) {
  console.log("exit", code, rounds, this === process);
}
process.on("exit", onExit);
Promise.resolve().then(() => console.log("microtask"));
console.log("end of body");
