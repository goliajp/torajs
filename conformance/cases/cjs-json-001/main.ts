// require of a .json file answers the parsed document, the same object
// at every require (a CommonJS module that requires it included)
const a = require("./x.json");
const b = require("./x.json");
console.log(JSON.stringify(a), a === b, a[1].k);
a.push(9);
console.log(require("./x.json").length, require("./lib/a.cjs") === a);
const o = require("./o.json");
console.log(o.name, o.nested.list.length, typeof o.n, Object.keys(o).join(","));
