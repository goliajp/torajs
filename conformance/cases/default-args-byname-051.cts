// sloppy script: a labelled top-level function declaration whose
// default reads an outer name, called through `.call` and through the
// global object. The expected output is the script goal's (node
// `vm.runInThisContext`): bun and node load a `.cts` file as a
// CommonJS module, where the global object carries no `f`.
var tag = "t";
l: function f(g = () => tag) {
  return g();
}
console.log(f.call(null), (globalThis as any).f());
