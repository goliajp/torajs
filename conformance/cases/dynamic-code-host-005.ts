// HostEnsureCanCompileStrings (§19.2.1.2) refuses a runtime source
// string with an EvalError object on each of the three roads: eval of a
// string, the Function constructor read as a function's `constructor`,
// and Function called with a string. The program names EvalError only
// in the checks. bun compiles the strings, so the expected output is
// written from the spec plus that refusal.
const n = String(process.argv.length);

function show(e: any): void {
  console.log(e instanceof EvalError, e instanceof Error, e.name, e.message);
  console.log(Object.getPrototypeOf(e) === EvalError.prototype);
}

try {
  eval(n);
  console.log("no throw");
} catch (e) {
  show(e);
}
try {
  const C: any = (function () {}).constructor;
  C("return " + n);
  console.log("no throw");
} catch (e) {
  show(e);
}
try {
  Function("return " + n);
  console.log("no throw");
} catch (e) {
  show(e);
}
