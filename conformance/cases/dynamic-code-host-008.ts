// A function's `constructor` (§20.2.3.4) is the Function constructor;
// called with a runtime string, in a program that never names EvalError,
// it throws an EvalError object (§19.2.1.2). bun compiles the string, so
// the expected output is written from the spec plus that refusal.
const n = String(process.argv.length);
try {
  const C: any = (function () {}).constructor;
  new C("return " + n);
  console.log("no throw");
} catch (e: any) {
  console.log(e.constructor.name, e instanceof Error, e.name, e.message);
}
