// a require of an ES module evaluates it, and the modules it imports,
// when the require runs (Node's "Loading ECMAScript modules using
// require()"), and answers its namespace object; a second require
// answers the same object without evaluating it again. A CommonJS
// module's require of an ES module does the same. The namespace's keys
// are the module's exports, as Bun 1.4 has them; Node 22.12+ adds an
// `__esModule` key to the namespace of a module with a default export
// (its interop for transpiled code), which tr does not
console.log("main start");
const m = require("./esm.mjs");
console.log("after require", m.x, m.default, m.g());
const again = require("./esm.mjs");
console.log(m === again, Object.keys(m).join(","));
const c = require("./c.cjs");
console.log("c answers", c.v, c.dep);
