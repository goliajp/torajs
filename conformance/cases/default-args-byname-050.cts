// sloppy script: a function declared in a top-level block and called
// only through the global object. The expected output is the script
// goal's (node `vm.runInThisContext`): the block function's var
// binding is a property of the global object there, while bun and
// node load a `.cts` file as a CommonJS module, where it is not.
var tag = "t";
{
  function f(g = () => tag) {
    return g();
  }
}
const gf = (globalThis as any).f;
console.log(typeof gf);
console.log(gf());
