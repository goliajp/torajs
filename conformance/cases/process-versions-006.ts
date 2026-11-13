// with a member of the object alone (pid), every process reads the
// object: its versions through a destructuring and globalThis
const { versions } = process;
console.log(globalThis.process.pid > 0, globalThis.process.versions === versions);
console.log(versions.node === process.versions.node, process.version === "v" + versions.node);
