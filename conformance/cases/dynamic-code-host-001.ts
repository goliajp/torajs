// §19.2.1.1 PerformEval through a value (indirect eval): no argument
// answers undefined and a non-String argument answers itself (step 2),
// before the host is asked anything; a String goes to
// HostEnsureCanCompileStrings (§19.2.1.2), where a program that carries
// no compiler refuses it with an EvalError. bun compiles the string, so
// the expected output is written from the spec plus that refusal.
const e = eval;
console.log(e(42));
console.log(e());
const o = { k: 1 };
console.log(e(o) === o);
console.log(e(true), e(null));
try {
  e("1");
  console.log("no throw");
} catch (err) {
  console.log(err instanceof EvalError, (err as Error).name);
  console.log((err as Error).message);
  console.log(String(err));
}
