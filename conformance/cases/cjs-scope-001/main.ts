// a require or module that a scope of the code binds (a bundle's module
// wrapper's parameters, a catch binding, a block's let) is that binding;
// only the free ones name the CommonJS module system
function viaParam(require: (s: string) => string): string {
  return require("./b.cjs");
}
const a = require("./a.cjs");
console.log(a.v, a.inner, a.caught, a.arrow, a.shadow);
console.log(viaParam((s) => "param:" + s), require("./b.cjs"));
const c = require("./c.cjs");
console.log(c.inner, c.real);
