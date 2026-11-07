// a .cts entry is sloppy code, so a CommonJS module it requires without a
// "use strict" directive compiles as sloppy code too: this in a plain call
// is the global object, arguments tracks a parameter, and an assignment to
// an undeclared name creates a global
const m = require("./cjs-sloppy-001-lib/m.cjs");
console.log(m.thisIsGlobal, m.mapped, m.implicit);
