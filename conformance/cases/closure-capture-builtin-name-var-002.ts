// A top-level `var` named `NaN`, `Infinity` or `undefined` is the
// program's own binding (a source file is a module, or CommonJS code run
// inside a function): the top level, an arrow, a function declaration
// and a class method all read the number it holds, and do arithmetic
// with it.
var NaN = 5;
var Infinity = 1;
var undefined = 2;
const arrow = () => NaN + Infinity * 10 + undefined * 100;
function decl(): number {
  return NaN * 2 + Infinity + undefined;
}
class K {
  m(): number {
    return NaN - Infinity - undefined;
  }
}
console.log("top", NaN + 1, Infinity + 1, undefined + 1, NaN * Infinity);
console.log("arrow", arrow());
console.log("decl", decl());
console.log("method", new K().m());
console.log("cmp", NaN === 5, Infinity > 0, undefined === 2);
NaN = 7;
Infinity = 3;
console.log("after write", NaN + 1, arrow(), decl(), new K().m());
