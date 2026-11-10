// a cycle crossed with an override: b reads a's first exports object
// while a runs, and a's final exports are the function it assigns after
const a = require("./a.cjs");
const b = require("./b.cjs");
console.log(typeof a, a(), b.early, b.seen === a, typeof b.seen, b.seen.early);
