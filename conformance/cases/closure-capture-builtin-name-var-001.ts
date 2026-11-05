// A top-level `var` spelled like a built-in global (`fs`, `Math`) is the
// program's own binding: an arrow, a function expression, a function
// declaration and a class method read it, not the built-in, and see a
// later write to it.
var fs = [1, 2, 3];
var Math = { max: (a: number, b: number) => a + b };
const count = () => fs.length;
const pick = function (): number {
  return Math.max(2, 3);
};
function decl(): number {
  return Math.max(6, 7);
}
class K {
  m(): number {
    return Math.max(8, 9) + fs.length;
  }
}
console.log("var", count(), pick(), Math.max(4, 5), decl(), new K().m());
fs = [9];
console.log("after write", count(), new K().m());
