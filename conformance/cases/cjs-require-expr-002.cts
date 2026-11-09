// a .cts entry is a CommonJS module, and its require of a non-literal
// argument finds, when it runs, the module a literal names; a symbol or
// a function argument throws Node's ERR_INVALID_ARG_TYPE
const which = process.argv.length > 100 ? "./none.cjs" : "./cjs-require-expr-002-lib/m.cjs";
const m = require(which);
console.log(m.name, m === require("./cjs-require-expr-002-lib/m.cjs"));
function named() {}
for (const v of [Symbol("s"), named] as any[]) {
  try {
    require(v);
  } catch (e: any) {
    console.log(e.name, e.code, e.message);
  }
}
