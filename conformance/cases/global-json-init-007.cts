// A script's top-level `var label: any = JSON.parse(..)` is an own
// property of the global object over the binding's storage, and a write
// from a function body reaches that property too.
//
// Oracle is node's real script goal (vm.runInThisContext), pinned in
// `.expected` — bun runs a `.cts` entry as CommonJS, where a top-level
// `var` is module-local.
var label: any = JSON.parse('"first"');
console.log(globalThis.label, label);

function rename() {
  label = "second";
}
rename();
console.log(label, globalThis.label);
var cfg: any = JSON.parse('{"k":1}');
function bump() {
  cfg.k = cfg.k + 1;
  return globalThis.cfg.k;
}
console.log(bump(), cfg.k);
