// Function called with a runtime string, in a program that never names
// EvalError, throws an EvalError object (§20.2.1.1.1 step 16 reaches
// §19.2.1.2). bun compiles the string, so the expected output is
// written from the spec plus that refusal.
const n = String(process.argv.length);
try {
  Function("return " + n);
  console.log("no throw");
} catch (e: any) {
  console.log(typeof e, e instanceof Error, e.name, e.message);
  console.log(String(e));
}
