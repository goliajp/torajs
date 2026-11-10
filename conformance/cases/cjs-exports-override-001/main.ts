// writing module.exports points the module at another value: what was
// written through exports stays with the first object, and so does what
// is written through exports afterwards
const m = require("./m.cjs");
console.log(typeof m, m(), m.a, m.b);
const n = require("./n.cjs");
console.log(n.via, n.first);
