// Under the module goal a top-level `var` is not a property of the global
// object, so a dynamic function's text that assigns the same name writes
// the global (§20.2.1.1 builds the function in the global scope) and the
// named constant still reaches `Function(src)` as its one value.
var src = "return 1";
Function("src = 'return 2'")();
console.log(Function(src)());
console.log("done");
