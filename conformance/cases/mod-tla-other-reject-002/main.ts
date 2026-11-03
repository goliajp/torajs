// a rejects while b is still running: main's evaluation rejects with
// a's error at once (§16.2.1.5.3.5), not when b settles. b's later
// reactions still run (§9.5 HostEnqueuePromiseJob) and print
//
// exit-code: 1
import "./a.ts";
import "./b.ts";
console.log("main body");
