// An eval text refused for a redeclaration, holding a generator function
// expression: the call throws a SyntaxError (§19.2.1.1 step 12).

try {
  eval("let z = [function*(){}]; let z;");
} catch (e) {
  console.log(e instanceof SyntaxError);
}
