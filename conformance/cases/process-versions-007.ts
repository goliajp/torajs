// the listener methods answer the process object itself, so a member
// read off their call is a read off the object: `versions` there is
// the same object `process.versions` reads
const v = process.on("exit", () => {}).versions;
console.log(typeof v, typeof v.node, v === process.on("beforeExit", () => {}).versions);
console.log(typeof process.once("exit", () => {}).version);
