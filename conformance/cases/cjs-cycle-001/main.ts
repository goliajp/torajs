// a require cycle: b requires a while a's body is still running, and
// reads a's exports as they stand at that point
const a = require("./a.cjs");
console.log("main sees a", Object.keys(a).join(","));
const b = require("./b.cjs");
console.log("main sees b", Object.keys(b).join(","));
