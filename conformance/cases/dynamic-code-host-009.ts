// An EvalError nobody catches (§19.2.1.2) is reported like the other
// native errors, "EvalError: code generation from strings is not
// available" on stderr, and the process ends with 1. The program catches
// another error first, so the refusal is an EvalError object, not the
// bare text. bun compiles the string, so the expected output is written
// from the spec plus that refusal.
//
// exit-code: 1
const n = String(process.argv.length);
try {
  JSON.parse("{");
} catch (e) {
  console.log((e as Error).name);
}
console.log("before");
Function("return " + n);
console.log("after");
