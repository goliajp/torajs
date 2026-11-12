// eval of a runtime string in a program that never names EvalError still
// throws an EvalError object (§19.2.1.2): its own name and message, an
// Error by its prototype chain. bun compiles the string, so the expected
// output is written from the spec plus that refusal.
const n = String(process.argv.length);
try {
  eval(n);
  console.log("no throw");
} catch (e: any) {
  console.log(typeof e, e instanceof Error, e.name, e.message);
  console.log(String(e));
}
