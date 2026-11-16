// exit-code: 4
// process.pid / execPath / execArgv / exitCode / kill and the exit event
import { existsSync } from "fs";

console.log(typeof process.pid, process.pid > 0);
const exe = process.execPath;
console.log(exe.startsWith("/") || exe.substring(1, 2) === ":", existsSync(exe));
console.log(process.execArgv.length);
console.log(process.exitCode);

const twice = (code: number) => console.log("twice", code);
process.on("exit", (code: number) => {
  console.log("first", code, process.exitCode);
  process.exitCode = 4;
});
process.on("exit", twice);
process.on("exit", twice);
process.off("exit", twice);
process.once("exit", (code: number) => console.log("once", code, process.exitCode));
console.log(process.listenerCount("exit"));

console.log(process.kill(process.pid, 0));
try {
  process.kill(99999999, 0);
} catch (e: any) {
  console.log(e.code, e.syscall, e instanceof Error);
}
try {
  process.kill(process.pid, "SIGNOPE");
} catch (e: any) {
  console.log(e.code, e.name);
}
try {
  process.kill(1.5, 0);
} catch (e: any) {
  console.log(e.code, e.name);
}

Promise.resolve().then(() => console.log("microtask"));
process.exitCode = 3;
console.log(process.exitCode);
