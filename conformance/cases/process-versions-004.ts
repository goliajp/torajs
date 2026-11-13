// the versions reached through process read as a value: a
// destructuring, a string key, globalThis; and a member of another
// object spelled the same
const { versions, version } = process;
console.log(typeof versions.node, version === "v" + versions.node);
console.log(process["versions"] === versions, process["version"] === version);
console.log(globalThis.process.versions === versions);
// globalThis.process is the global one under a parameter of the name
function f(process: number) { return typeof globalThis.process.versions.node + process; }
console.log(f(1));
const pkg = { version: "1.2.3" };
console.log(pkg.version);
